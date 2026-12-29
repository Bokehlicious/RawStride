# T715. RawStride's other reads wait while the metadata window waits — Blocked

- **Why:** the owner, 2026-12-29, after a user's report that M took about 15 seconds in a folder of 2000 CR3 on a hard disk, without the catalog. While the window waits for its few megabytes, other parts of the program read whole files from the same disk (T714's cold read): the histogram (the whole RAW file), the loupe's neighbours (up to three whole files), the visible thumbnails, and the capture times of every file in the folder when it is sorted by them.
  That this is the cause in the user's case is possible, not proven.
- **The user notices:** on a slow disk the metadata window gets its values sooner. The histogram, the thumbnails, the sort by capture time and the images beside the current one are ready a little later; they lie behind the window meanwhile.
- **What must never happen:** a read that waits is lost, or something stays paused after the window has its values or is closed. The current image in the preview is held back. A folder's hold (rename, delete) ends early because of this.
- **Crates:** `rawstride`, `rawstride-viewcore`, `rawstride-thumbcache`. **Files:** `src/main.rs`, `src/histogram.rs`, `src/sort.rs`, `rawstride-viewcore/src/state.rs`, `rawstride-thumbcache/src/worker.rs`, `docs/test-inventory.md`.
- **What:**
  1. **One rule in one place:** the reads below wait while `MetadataCache::window_waiting()` is true, whatever disk they are on. It is worked out once in the frame's end, after the window has been opened, moved or closed, and passed on when it changes. A frame is drawn every 100 ms while the window waits, so the end is seen at once.
  2. **The histogram and the capture times:** `FileRequests` gets a hold of all paths beside the hold of a folder. A request sent meanwhile is kept in order and read when the hold ends. The two holds do not end each other.
  3. **The loupe:** no new job is started for another image than the current one. The current image's own jobs go on.
  4. **The thumbnails:** the worker gets a hold of its own beside `pause` and `resume`, so that `gate_thumbnails` and a change of tab do not end it, and its end does not start thumbnails that the gate has paused.
- **Not changed:** a read already under way is finished; the info panel's own metadata read, which stands in the same queue as the window's; the import; the catalog (T714).
- **Accepted:** if the window's read never answers, these wait until the window is closed. They also wait on another disk than the window's.
- **Edge cases:** the window opened, closed and opened again quickly; Previous and Next; the read after OK or a rating; a read that fails; the worker stopped; a change of tab or mode by another way while the window waits; a folder held for a rename meanwhile; the program closed while something waits; the first image in the preview not yet drawn when M is pressed.
- **Tests to add:** each point and edge case, held by channels and with times given, never waited for (`docs/TESTING.md` §4.8); one through the shell that opens the window and sees all four held, then released when the answer comes, and when the window is closed instead.
- **Rules:** `AGENTS.md` §3, §5, §7. No new dependency. The branch is `fix/other-reads-wait-for-window`, after T714.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the code. Waits for its cold read |
