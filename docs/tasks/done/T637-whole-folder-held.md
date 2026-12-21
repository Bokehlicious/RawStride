# T637. The whole folder held in the readers that open image files — Done

- **Why:** ADR 0035 FO4a, §2.6 (FO-Q10); task 3 of `plans/fo4a-chain.md`. Windows refuses to
  rename or move a folder while RawStride itself has a file in it open. Today only one image at a
  time can be released for a metadata write (`Releaser::release`,
  `crates/rawstride-viewcore/src/core.rs:737`), and only while it waits: the loupe, the prefetch or
  the filmstrip can open a neighbouring file in the folder again before the move. This task gives
  each reader that opens image files a hold on a whole folder. FO4a task 4 starts and ends the
  holds; nothing in the program uses them yet.
- **Crates:** `rawstride-viewcore`, `rawstride-thumbcache`, `rawstride`. **Files:**
  `crates/rawstride-viewcore/src/core.rs`, `crates/rawstride-viewcore/src/state.rs`,
  `crates/rawstride-viewcore/src/lib.rs` (only for an export),
  `crates/rawstride-thumbcache/src/worker.rs`, `crates/rawstride-thumbcache/src/lib.rs` (only
  for an export), `crates/rawstride/src/lib.rs` (only for the `pub use` lists),
  `crates/rawstride/src/histogram.rs`, `crates/rawstride/src/inspector.rs`,
  `crates/rawstride/src/orientations.rs`, `crates/rawstride/src/sort.rs`, `docs/test-inventory.md`.
- **Model:** Opus — a file left open makes Windows refuse the rename; a read refused for good, or
  answered as if the file had no value, shows the user wrong capture times, orientations or
  histograms.
- **What the user will notice (with FO4a task 4):** nothing; Rename Folder… is not refused
  because RawStride itself holds a file in the folder.
- **What:**
  1. **One hold, in every reader below.** A hold on a folder: while it lasts, no file at or under
     the folder is opened by that reader; the shell can ask at any time, without blocking, whether
     a file there is still open (or a read of one still running); the hold ends only when the
     shell ends it. Starting or ending a hold never blocks the calling thread.
  2. **At or under:** the shell gives the comparison, so that every reader matches as T636's
     `folder_change::at_or_under` does (by path component without regard to case, a relative
     path resolved; `Summer 2` is not under `Summer`). `rawstride-viewcore` and
     `rawstride-thumbcache` gain no dependency.
  3. **The view core** (both of the shell's, `core` and `second_core`; one hold each): at the
     start, every owned session of a file under the folder is dropped and every lent one is
     dropped when it comes back, as `release` does; while it lasts, no session, embedded JPEG read
     or fine render of such a file starts, for the current image as for the prefetch. An open
     already running at the start counts as open, and its session is dropped when it comes back
     instead of being kept (`release` does not count it today: `state.rs:2727`, `state.rs:3117`;
     that gap in the per-image release is not changed here). Views are kept. The hold is kept apart from the per-image release list: `end_release` of an image write
     never lifts it, and ending the hold never ends a release that is waiting.
  4. **The thumbnail worker:** while it lasts, no queued request for a file under the folder is
     taken (it stays queued, or is dropped as today when it falls out of the visible range);
     `pause` and `resume`, called by the shell every frame, neither lift nor replace it.
  5. **The histogram reads and the three inspect readers** (`HistogramReader`, `ExifReader`,
     `EmbeddedOrientationReader`, `CaptureReader`): a read asked for a file under the folder is
     not started while the hold lasts; it is started when the hold ends. It is never answered as
     if the file had no histogram, Exif values, orientation or capture time because of the hold.
     Reads of files elsewhere go on during the hold. A read already running when the hold starts
     counts as open until it has closed the file; a read held back does not count as open (the
     histogram's list of reads asked for, `HistogramReads`, also holds queued ones).
  6. **Seams for the tests:** the three inspect readers call `rawstride_raw::inspect` on their
     own thread; each gets a start, used by its tests, that takes the read function, and the
     program's start passes `rawstride_raw::inspect`. `ExifReader` is in the binary only
     (`main.rs:286`): a hold method that only its tests call before task 4 gets
     `#[allow(dead_code)]` with a comment that FO4a task 4 uses it, as at `main.rs:3374`.
- **Tests to add** (in each crate's own tests; threads followed as `docs/TESTING.md` §4.8 says,
  with the gates the existing tests use where a reader's source can be replaced):
  - in `rawstride-viewcore` and `rawstride-thumbcache` the comparison is one the test gives,
    matching without regard to case;
  - for each reader: a hold refuses a new open of a file under the folder and of the folder in
    another letter case; a file in `Summer 2` beside `Summer` and one elsewhere is read during
    the hold; ending the hold lets the held-back work run;
  - a read or session open when the hold starts is reported as open, and as not open once it has
    ended; with nothing open the answer is "none" at once;
  - view core: an owned session under the folder is dropped at the start; a per-image release
    started and ended during the hold does not lift it;
  - thumbnail worker: `resume` during the hold does not let a held request run;
  - the histogram and inspect readers: a held-back read is answered after the hold ends with its
    real value (a value the test's read function gives), not as unavailable, and is not counted
    as open while it waits;
  - view core: an open running when the hold starts is reported as open, and its session is not
    kept when it comes back.
- **Not in this task:** `main.rs` (starting and ending the holds, the time limit, the status
  line, dropping answers for old paths after a move and the sort asking again for the new
  paths, removing point 6's `allow`: FO4a task 4); the UI-thread
  fallback `embedded_orientation` in `main.rs`, used only when the orientation reader has
  stopped (task 4 keeps rotation from being queued during the change); the metadata worker's
  release (`safe_write.rs`; the folder change runs after its writes, T635).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11 and 12.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-21 | Blocked | Added (ADR 0035 FO4a, chain task 3, with the chain's re-read of task 3). Waits for its cold read |
| 2026-12-21 | Open | Cold read (fresh agent; the reviewer checked its cited lines): `crates/rawstride/src/lib.rs` added (the readers' `pub use` lists); point 3: an open already running at the start counts as open and its session is not kept (`state.rs:3117` stores it without looking at `releasing`); point 5: a held-back read is not counted as open; point 6: the three inspect readers get a start taking the read function, so their tests can hold a read and give a real value, and `ExifReader`'s hold method an `allow(dead_code)` until task 4 (reviewer's technical choices, `reviewing.md` §7 point 3). Into `plans/fo4a-chain.md` task 4: answers for old paths dropped, the sort asks again, the `allow` removed, the Info section waits while its one read is held. Nothing for the owner |
| 2026-12-21 | Ready for review | Added folder holds to the view core, thumbnail worker, histogram and three inspect readers. Nine tests cover running and deferred reads, session disposal and independent releases. The first ordinary run timed out in watcher::tests::watch_again_right_after_a_set_without_the_folder_opens_nothing. The unchanged rerun passed (4960 passed, 161 ignored). `Mode: ordinary` `PW_TESTDATA: set` `Tested state at start:` `Tested state: HEAD cb4684868af0c6b1a61ac60fde7c9bfbfda3deaa` `Tested state: files 1ff573c2ef62217ad31e1f714a820403b2ff0df170ca18a0e72a5e935c3566be` `Tested state at end:` `Tested state: HEAD cb4684868af0c6b1a61ac60fde7c9bfbfda3deaa` `Tested state: files 1ff573c2ef62217ad31e1f714a820403b2ff0df170ca18a0e72a5e935c3566be` `Tested state: unchanged during the run` |
| 2026-12-21 | Done | Review: only the named files changed (the two crates' `lib.rs` not needed). Points 1–6 are there: the view core's hold is kept apart from `releasing` both ways, an open running at the start is counted (`opening`) and its session not kept, owned sessions dropped and views kept; the thumbnail worker skips held requests in its pick, also after `resume`; the histogram and the three inspect readers share `FileRequests` (in `histogram.rs`), which reserves a read under the lock that starts the hold, counts only the running read, and runs held-back reads on the hold's end; the inspect readers have `start_with` for their tests and `ExifReader`'s hold methods `allow(dead_code)` until task 4. The tests wait on answers in an order the code guarantees (`docs/TESTING.md` §4.8). Not changed: a held-back histogram read stays in `HistogramReads`' list, so a metadata write of that file would wait for it (task 4 queues none under the folder). Extra code review (`/code-review` medium, the owner's yes, README §8.3: two crates and more than eight files): no important findings. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4960 passed, 0 failed, 161 ignored, no clippy warnings; same tested state as the agent's (HEAD cb468486, files 1ff573c2…). Leftovers: the watcher test that timed out in the agent's first run → `known-limits.md`, "Tests that fail now and then"; nothing else. No change log line: the user notices nothing until FO4a task 4 |
