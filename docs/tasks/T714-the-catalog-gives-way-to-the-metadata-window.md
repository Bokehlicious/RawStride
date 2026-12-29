# T714. The catalog gives way on the disk while the metadata window waits — Blocked

- **Why:** the owner, 2026-12-29. The catalog's reading gives way on the window's disk (ADR 0030 K-Q43): for 5 seconds after a key, a click or the wheel, and while a preview or a visible thumbnail is waited for. It does not while the metadata window waits for its values. So on a slow disk it begins to read again 5 seconds after M, up to 20 images at a time, and competes with the window.
  Found while a user's slow M was looked into; that user did not use the catalog, so this does not explain their case.
- **The user notices:** with a catalog reading the same hard disk, the metadata window gets its values sooner. The catalog is ready a little later.
- **What must never happen:** the catalog's reading stops for good, or gives way on a disk the window does not read.
- **Crate:** `rawstride`. **Files:** `src/main.rs`, `src/metadata.rs`, `docs/test-inventory.md`.
- **What:**
  1. **While `MetadataCache::window_waiting()` is true,** the disk of the window's image is noted in `disk_use` in every frame, as `note_writes` does for the images being written: in a folder tab and in a catalog tab. The cache gives the path (a new function beside `window_waiting`), the call stands beside `note_writes` where the frame is prepared.
  2. **The read of the frame that sends it counts too:** M is a key, but the window is also opened by the menu and moved by Previous and Next. The note is made before `give_way` is called.
  3. The catalog goes on by itself 5 seconds after the values have come or the window has closed (`GIVE_WAY_QUIET`, not changed).
- **Not changed:** a chunk already sent is finished first; Pause, Resume, the counts and the status line; the info panel's reads (they come after a key or a click, which counts already).
- **Accepted:** if the disk never answers, the catalog waits on that disk as long as the window does.
- **Edge cases:** an image on another disk than the tab's folder (a catalog tab, a collection); a network path without a drive letter; the window closed or moved on while its read is under way; a read that fails; the catalog paused; no catalog.
- **Tests to add:** each point and edge case, with times given to the function and not waited for, as the tests of `DiskUse` do; one through the shell's own frame, as the test near `main.rs` "the batch's own answer" does for the writes.
- **Rules:** `AGENTS.md` §3, §5, §7. No new dependency. The branch is `fix/catalog-waits-for-window`, after T713.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the code. Waits for its cold read |
