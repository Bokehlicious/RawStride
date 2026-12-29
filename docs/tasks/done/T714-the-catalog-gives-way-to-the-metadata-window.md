# T714. The catalog gives way on the disk while the metadata window waits — Done

- **Why:** the owner, 2026-12-29. The catalog's reading gives way on the window's disk (ADR 0030 K-Q43): for 5 seconds after a key, a click or the wheel, and while a preview or a visible thumbnail is waited for. It does not while the metadata window waits for its values. So in a folder tab it begins to read again 5 seconds after M, up to 20 images at a time, and competes with the window. In a catalog tab it does not give way for M at all, since that rule takes its disk from the tab's folder.
  Found while a user's slow M was looked into; that user did not use the catalog, so this does not explain their case.
- **The user notices:** with a catalog reading the same hard disk, the metadata window gets its values sooner. The catalog is ready a little later.
- **What must never happen:** the catalog's reading stops for good, or gives way on another disk than that of the window's image.
- **Crate:** `rawstride`. **Files:** `src/main.rs`, `src/metadata.rs`, `docs/test-inventory.md`.
- **What:**
  1. **While `MetadataCache::window_waiting()` is true,** the disk of the window's own image is noted wherever `DiskUse::note_writes` notes the images being written, inside that function, so that the two calls in `main.rs` and the copies in the tests follow. It returns true when a write **or** the window's read waits. A new function beside `window_waiting` gives the path.
     The window's image counts also while an earlier image's read is still in flight; a closed window counts for nothing.
  2. **In the frame that opens or moves the window** its read is sent after the first note of the frame. The call at the frame's end (`give_way_to_new_writes`) therefore covers it, and passes it on also when no write waits. The function gets a name that says both.
  3. The catalog goes on by itself 5 seconds after the values have come or the window has closed (`GIVE_WAY_QUIET`, not changed).
- **Not changed:** a chunk already sent is finished first; Pause, Resume, the counts and the status line. The info panel's reads: in a folder tab the click or key before them counts for 5 seconds; after that, and in a catalog tab, they do not count, or the catalog would stand still while the user steps. The positions read for Apply to N Marked.
  The window's read after OK, a rating or an apply does count. The comment on `for_each_pending_write` stays true for the writes.
- **Accepted:** if the read never answers, the catalog waits on that disk until the window is closed, and 5 seconds more. While RawStride is minimised no frame is drawn, and the catalog goes on after 5 seconds.
- **Edge cases:** an image on another disk than the tab's folder (a catalog tab, a collection); a network path without a drive letter; the window closed or moved on while its read is under way; a read that fails; the catalog paused; no catalog.
- **Tests to add:** with given times, each point and edge case: `only_disks_with_unanswered_writes_give_way` and `disk_use_expires_each_drives_deadline_exactly` are the models, and `FakeSubmit` gives a failure, a close, an earlier image in flight and a full queue. Through the shell: in a catalog tab the window is opened by its command, the call at the frame's end is made, and `disk_use.until(now)` holds the image's drive. No test waits.
- **Rules:** `AGENTS.md` §3, §5, §7. No new dependency. The branch is `fix/catalog-waits-for-window`, after T713.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the code. Waits for its cold read |
| 2026-12-29 | Open | Cold read: it can be built. Corrected in the text: the call at the frame's end did nothing for a read without a write, catalog tabs, what the info panel's reads do, whose disk counts, minimised, the tests' models. Nothing needs the owner. `known-limits.md` is changed by the reviewer when the task is done |
| 2026-12-29 | Ready for review | Points 1–3 built: `MetadataCache::window_waiting_image`, noted in `DiskUse::note_writes`; the call at the frame's end is now `give_way_to_writes_and_window_read`. Ten tests added, none changed but for that name in two helpers. Run on Linux: `cargo fmt`, clippy and the documentation for the Windows target, and the crate's tests (only the failures known there). The nine tests with drive letters ran in a copy that understands them, and each of 15 faults put in failed a test. `.\tools\check.ps1` is not run: it needs Windows |
| 2026-12-29 | Done | Review: approved. The reviewer read the program code and the tests against points 1 to 3 and found no fault. `check.ps1` on GitHub (Windows, ExifTool 13.68, run 52574495445) all OK: 6028 passed, 0 failed, 176 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 4ddd0b8bb3e90c97b9e1a2dac0fbe7fa1dd80950<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Leftovers: none; the gain on a real hard disk is not measured. No hand check: the owner cannot do one (2026-12-29) |
