# T684. L7: the write of a matched position to one image — Open

- **Why:** ADR 0028 L7 (§4.17: L7-Q7, L7-Q37, L7-Q39), task 4a-1 of [`plans/l7-chain.md`](plans/l7-chain.md): an image gets
  its position from a track only if it is still the image that was matched, and a position the user asked to keep is never written
  over. The user notices nothing yet: the run (4a-2) and its button (4b) come later.
- **Crates:** `rawstride-metadata`; `rawstride` only where the compiler asks for a new variant to be named.
  **Files:** `rawstride-metadata/src/edit.rs`, `src/read.rs`, `src/time_and_position.rs`, `src/lib.rs`, `src/worker.rs` (only the
  error's way out, if needed), `tests/edits.rs`, `tests/read.rs`; `rawstride/src/editor.rs`, `src/metadata.rs`; `docs/test-inventory.md`.
- **Looks like:** `Edit::Position` and `apply_position` in `edit.rs` for the write; `CaptureTimeChange::expected` in
  `capture_time.rs` for the check of the time; `read_times_and_positions` in `read.rs` for the read.
- **What:**
  1. **A new edit** beside `Edit::Position`, with the position (`PositionEdit`), the `ImageTime` that the window read, and whether an
     image that has a position is left alone. `Edit::Position` and its `keep_other` keep their meaning and behaviour.
  2. **The same image** (L7-Q37): if the write's own read gives another `ImageTime` (date, time, fraction or zone), or none, nothing is
     written and the answer is an error of a kind of its own, not `Unchanged`. This is checked first, with the box ticked and unticked.
     Its text in `rawstride`: "its capture time has changed since it was matched".
  3. **Any position is kept** when asked: written only when `ImagePosition` is `Missing`. `Found` and `Unusable` give
     `WriteReport::Unchanged`: the camera's, Location Created's, XMP's, one closer than 0.0001°, one that cannot be used. The rule is
     `time_and_position`'s, made from the same JSON as the window's; `Metadata` alone cannot tell a blank tag from an unusable one.
     Not asked, the position is replaced as `keep_other: false` does, an unusable one too.
  4. **Damage:** an image or sidecar that `check_readable` or `check_undamaged` refuses is an error, never "no position". Today's write
     read asks for neither `-Error` nor `-Warning`; for this edit it asks for what `read_times_and_positions` asks, for the image **and** the
     sidecar. The read of every other edit stays as it is.
  5. **The altitude:** none given removes one that belonged to the replaced position (L5-Q7).
- **Protects the files:** `write_safely` and its journal only, no new way to write. A manufacturer RAW is never changed. A RAW gone when its
  turn comes is an error and no sidecar is made. The short time between the write's own read and the replacement is as for every write.
- **Tests to add,** on real files with ExifTool; "kept" means every file in the folder byte for byte as before and none new:
  - another file with the same name, and a changed fraction and zone alone: ticked and unticked, kept, with the error of point 2;
  - ticked: a position closer than 0.0001°, the camera's, Location Created's, an unusable XMP one also beside a usable camera one, and a
    RAW with only the camera's position and no sidecar (image bytes named `.ARW`, as in `tests/read.rs`): all kept;
  - an image without a position, and one with only blank tags: written and read back, JPEG and RAW with and without a sidecar;
  - unticked: replaced, the old altitude gone; a cut-off sidecar and an empty RAW: an error, kept; a deleted RAW: an error, no sidecar;
  - the table of `a_position_is_found_missing_or_unusable` run through the write's decision too.
- **Not in this task:** the run, Stop, `match_gpx.rs` (4a-2); any button (4b); the change log.
- **Rules:** no new dependency. Tests keep to `docs/TESTING.md` §4.8, in temporary folders of their own. What nothing calls yet gives no
  warning. `tests/edits.rs` runs on Windows only: the log says which tests were not run before GitHub.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and
  `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from the chain, 4a, and the code of the two batches; waits for its cold read |
| 2026-12-24 | Blocked | Cold read (a fresh agent, read only): ready after corrections, and too much for one run. **For the owner:** (1) an image replaced by another file, or with another capture time, since the window read it: not written, and in the error list; (2) two RAW files of one name and different types share one sidecar: left out and counted as skipped, as Adjust Capture Time does (ADR 0020 C3-Q16); (3) two tasks: **4a-1** the write in `rawstride-metadata`, with real files, **4a-2** the run in `rawstride`, with the fake worker. **To write in, 4a-1:** the edit carries the capture time with fraction and zone that the window read; an image or sidecar that the window's read refuses as unreadable or damaged is failed, never "no position" (`check_readable`, `check_undamaged` in `read.rs`; the write's read asks for neither `-Error` nor `-Warning`); the rule is `ImagePosition` made from the same JSON, since `Metadata` alone cannot tell blank from unusable; no minus sign on any value that rounds to zero; a RAW gone at its turn fails and no sidecar is made, and the short time between the write's own read and the replacement is as for every write; tests in `tests/edits.rs` and `tests/read.rs` (Windows only: the log says what was not run), with a kept position closer than 0.0001°, an unusable XMP position beside a usable camera one, a RAW with only the camera's position and no sidecar, and image bytes named `.ARW`. **4a-2:** a slot of its own as the capture batch, not `editor.batch`, where `save_edits` would drop a save silently; an image whose position the editor's save sets or removes before its turn is left as it was; `is_pending`, `write_pending` and `for_each_pending_write` know its images until they are answered or not reached, so that moves, deletes and folder changes wait; *failed* says whether the file is certainly unchanged, replaced, under its backup's name or not known; answers in another order than sent; a run done but not taken is counted at exit; `cfg_attr(not(test), allow(dead_code))` until 4b. **4b:** repaint while it runs; "Apply to {n} Marked" greyed; pins of its own (`start_batch_with_pins` clears the others'); reads that wait for the run (`main.rs:9539`); the exit box also for only *not reached* |
| 2026-12-24 | Open | The owner's answers: L7-Q37–L7-Q39. The task is now 4a-1 alone; what the first version and the cold read say of the run stands in the chain, 4a-2. The reviewer checked the findings used here in the code: the write's read asks for no errors or warnings (`read_metadata_objects`), `sidecar_args` takes no extra tags, `has_xmp_gps` is true for blank tags, and two RAW files of one name give one `sidecar_path` |
