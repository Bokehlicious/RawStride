# T712. The metadata window does not wait for the whole folder's read — Blocked

- **Why:** the owner, 2026-12-29, after a user's report: after a folder was opened, M took about 15 seconds for a CR3 on an internal hard disk and almost a minute for an ORF on an external one; the next image was faster. Not reproduced, and the cause in
  that user's case is not proven. In the code: the shell reads a folder's stars, labels, turns and times in one request (`MetadataCache::begin`, `Request::Read`), and the worker runs its requests one at a time in order. Every JPEG, TIFF and DNG of the folder is
  opened for it. The window's read (`Request::ReadMetadata`) waits until all of it is done.
- **The user notices:** M right after a large folder is opened gives the form after about a second at most of waiting for the folder, also on a slow disk. The info panel's metadata comes sooner too. The stars, the sort and the filter come as before, all at once.
- **What must never happen:** a read of an image overtakes a write, a move or a delete that was sent before it; an answer is lost or comes twice; the folder's read gives another result than today, or never ends because windows are opened.
- **Crate:** `rawstride-metadata`. **Files:** `worker.rs`, `test_support.rs`, `docs/test-inventory.md`. The shell is not changed.
- **What:**
  1. **The worker reads a `Request::Read` in chunks** of 10 images, in order, and puts the answers together. One `RatingsRead` with the request's id is sent when all are read, with the same content as today. A chunk that fails fails the whole read, as today, and the rest is not read.
  2. **Between two chunks** the worker takes what has come into its queue and keeps it in order. A `ReadMetadata` runs at once, if only reads stand before it among the commands kept. The first write, move, delete or `SetOptions` stops this: nothing behind it goes before the folder's read is done.
     Everything else keeps its order and runs after the folder's read.
  3. **The back-pressure stays:** the worker keeps at most as many commands as the queue holds (`REQUEST_CAPACITY`), and takes no more until one of them has run.
  4. **At most one `ReadMetadata` between two chunks,** so that the folder's read always goes on.
  5. **Both loops** (`run_serial` and `run_pooled`) do this; in the pooled one a read still waits for every earlier write (T266).
  6. **When the worker is dropped** during a folder's read it ends after the chunk under way, not after the whole folder.
- **Not changed:** the numbers' meaning (a read has seen the writes with lower numbers and none with higher); `ReadAgain`; the reads with progress of their own (`read_chunks`); the filter's values, already 10 at a time; the catalog's worker.
- **Accepted:** a write, for example OK in the window, still waits for the folder's read. The first start of ExifTool is not made faster.
- **Edge cases:** an empty read; 1, 10 and 11 images; two RAW files with one sidecar in different chunks; ExifTool ends in the middle of the read; a `ReadMetadata` for an image of the folder's own list, and one whose image is gone; a write and then a `ReadMetadata` of the same image; two folder reads after each other (the user changes folder); the queue is full when M is pressed; the event queue is full.
- **Tests to add:** each point and edge case with the fake backend, which records the calls in order and is held between chunks by a channel, never by time (`docs/TESTING.md` §4.8); a folder read in chunks gives the same as in one call, with ExifTool.
- **Tests that change:** only those that count or name the backend's calls for a read of more than 10 images. The report names each.
- **Rules:** `AGENTS.md` §3, §4 (nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `fix/metadata-window-waits`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the code. Waits for its cold read |
