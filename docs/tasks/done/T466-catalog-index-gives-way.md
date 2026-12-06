# T466. Catalog: the index gives way on the window's disk (ADR 0030 K3, K-Q43) — Done

- **Why:** the owner's hand check of K3, point 8 (2026-12-06): with the index reading G: (an
  HDD), the loupe in a folder on G: showed "Preparing RAW …" much longer than usual; with the index
  paused, or in a folder on E: while G: was read, it was as quick as usual. The index's own threads
  read at Windows' background disk priority (`background_priority`, `catalog_index.rs`), but its
  ExifTool process gets only a lower processor priority (`creation_flags`,
  `rawstride-metadata/src/exiftool.rs`; Windows documents no low disk priority for another
  process), so the disk serves both at once. ADR 0030 K-Q43 (owner, 2026-12-06): while the window
  works in a folder on a disk the index reads, the index starts no new read on that disk, and goes
  on by itself 5 s after the window has stopped working there.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_index.rs`;
  - `crates/rawstride/src/main.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — concurrency: the waiting is read by the index's running disk threads and must
  not keep a stop, a removed catalog folder or a removed disk waiting.
- **What:**
  1. **The index waits for a disk the window uses** (`catalog_index.rs`).
     - `CatalogIndex` gets `yielding: Arc<Mutex<HashMap<char, Instant>>>`: an upper-case drive
       letter and the time until which the index gives way on it. It is made in `new` like
       `paused` and handed to each `Run` through `Shared` (`Run::new` takes it as a third
       argument, at both of its call sites), so it holds across runs and also before `start`.
     - `pub fn give_way(&mut self, until: HashMap<char, Instant>)` replaces the map (letters are
       stored upper-case). Since each letter carries its own end time, the index goes on by
       itself even if the window stops calling (for example while it is minimised).
     - `ready` (called before each item, which also holds the listing in `plan`, before each
       chunk, and before each image of a chunk read again after a failure) waits, as it does for
       `paused`, while `paused` is set **or** `yielding` holds `item.root.letter` (upper-case)
       with an end time later than `Instant::now()`; it still returns at once on `cancelled` or
       `gone`. A read already sent is not interrupted.
     - `IndexProgress::paused`, `paused()`, `pause()`, `resume()`, the counts and
       `catalog_needs_poll` are unchanged: giving way is not a pause, and no text is added.
  2. **The window's disk** (`main.rs`).
     - A pure function `window_disk(folder: Option<&Path>, cwd: Option<&Path>, working: bool) ->
       Option<char>`: the upper-case drive letter of the folder (resolved against `cwd` when it is
       relative, as `tab_pending` resolves paths), when `working` is true; `None` for no folder
       (a tab of files only), a UNC or other path without a drive letter, or `working` false.
     - `working` for the active tab is true when any of these holds:
       - the tab is in the loupe (`tab.mode == ViewMode::Loupe`, which is also the preview,
         `in_preview`) and `last_frame_status` is `Status::Preparing { .. }`;
       - a thumbnail the window shows is waiting: a new field `thumbs_waiting: bool`, set to false
         at the start of `ui` and set to true by the two existing checks that a shown cell is
         `CellState::Requested` (the contact sheet's `visible_files` check and the filmstrip's
         `keep_files` check, each followed today by `request_repaint_after(50 ms)`). Only those
         shown cells count: a cell left `Requested` far from the view never gets an answer;
       - the window got a key press, a pointer button press or a `MouseWheel` event this frame
         (`ctx.input`; `Event::Key { pressed: true, .. }` including repeats,
         `Event::PointerButton { pressed: true, .. }`, `Event::MouseWheel { .. }`). Pointer moves
         alone do not count.
       `last_frame_status` and `thumbs_waiting` are those of the previous frame; a one-frame lag is
       fine.
     - A small private struct `DiskUse { last: HashMap<char, Instant> }` with `fn note(&mut self,
       letter: Option<char>, now: Instant)` and `fn until(&mut self, now: Instant) ->
       HashMap<char, Instant>`: each noted letter with `last + GIVE_WAY_QUIET`; a letter is dropped
       (and removed from `last`) once `now >= last + GIVE_WAY_QUIET` (exact, no tolerance).
       `GIVE_WAY_QUIET` is 5 s.
     - The `Loupe` holds a `DiskUse`. Once per frame in `ui`, right after `self.poll_catalog()`
       (before `draw` takes the key events): note `window_disk` for the active tab and call
       `catalog_index.give_way(disk_use.until(now))`. No extra repaint is needed: while the index
       runs unpaused, `catalog_needs_poll` already repaints every `WINDOW_POLL_INTERVAL`, and the
       end times run out without a frame.
- **Tests to add:**
  - `catalog_index.rs`: `give_way` of the fixture's drive letter until one hour from now, before
    `start`, holds every read (no call to the fake reader, `paused()` false,
    `progress().paused` false) until `give_way` with an empty map; then the run finishes with the
    images read (as `pause_before_start_holds_reads_until_resume`).
  - `catalog_index.rs`: `give_way` of the fixture's letter with an end time already past, and of
    another letter (one not equal to the fixture's) until one hour from now, holds nothing: the
    run finishes as without it. The letter is matched in either case.
  - `catalog_index.rs`: `stop` while a disk thread waits because of `give_way` returns at once and
    the thread ends (as `stop_releases_paused_workers_without_resuming`); likewise `forget_root`
    of the waiting root drops its reads.
  - `main.rs`: `window_disk` for an absolute folder on `g:\` gives `'G'`; a relative folder takes
    `cwd`'s letter; `None` for no folder, a UNC path, and `working` false.
  - `main.rs`: `DiskUse` gives a letter noted at `t` with the end `t + 5 s`; at `t + 4.999 s` it
    is kept, at exactly `t + 5 s` dropped; a new note at `t + 3 s` keeps it until `t + 8 s`
    (constructed `Instant`s).
- **Not in this task:** a lower disk priority for ExifTool itself; a smaller `READ_CHUNK` (the
  first step after a quiet spell may still wait for one chunk in flight; the hand check shows
  whether that matters); the window's own metadata, sort and filter reads on the disk (they count
  only through the input and the 5 s); a text in the status line or the Tasks list for giving way;
  a second window (K-Q26: it does not index, and its work is not seen).
- **Rules:** `AGENTS.md` §3 (no panic paths in non-test code), `docs/tasks/README.md` rules 1–12.
  No user-visible text is added. Do not change `READ_CHUNK`, `WAIT`, `background_priority`,
  `thumbs.rs`, `rawstride-thumbcache` or `exiftool.rs`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  The owner's hand check (after Done): point 8's second half again, the loupe stepped through a
  folder on the disk the index reads, as quick as usual; and the index goes on by itself a few
  seconds after the window is left alone.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added after the owner's hand check of K3, point 8 (ADR 0030 K-Q43); waits for the cold read |
| 2026-12-06 | Open | Cold read (one fresh agent): the plumbing fits the code. Fixed: a whole-grid `any_requested` would stay true for good (cells left `Requested` far from the view get no answer), so only the shown cells' existing checks count (`thumbs_waiting`, `thumbs.rs` no longer changed); a test of `give_way` before `start` contradicted "no run gives the empty set", so the map is kept by letter with an end time across runs, which also lets the index go on while the window is minimised; `ready` before each item (the listing) named; the loupe and the preview are one mode; the call's place in `ui` and the existing 100 ms repaint named; the window's own reads are under "Not in this task" |
| 2026-12-06 | Ready for review | The catalog index gives way on the active folder's drive for five seconds after window activity. Six tests added. Ordinary Windows check all OK (3714 passed, 135 ignored, 0 failed). `Mode: ordinary`, `PW_TESTDATA: set`. Tested state at start: `Tested state: HEAD c7505578970bf579187718e2fff33dff91472864`, `Tested state: files eb3e3c3edd0664bfc1445e0fce35b91b4b98af66ddf73dcded34838538b413f6`. Tested state at end: `Tested state: HEAD c7505578970bf579187718e2fff33dff91472864`, `Tested state: files eb3e3c3edd0664bfc1445e0fce35b91b4b98af66ddf73dcded34838538b413f6`. `Tested state: unchanged during the run`. |
| 2026-12-06 | Review | Approved. Every point and the six tests as written; one crate and four files, so no extra code review (`reviewing.md` §6). Noted, not changed: `ready` now returns false when the disk is gone (it returned `!cancelled`); every caller then ends the item, the next item or `send` sees `gone`, so nothing is written either way. The reviewer's Windows `check.ps1`: all OK, 3714 passed, 135 ignored, 0 failed, no clippy code warnings; the same tested state as the agent's run |
| 2026-12-06 | Done | Leftovers: the chunk in flight and the window's own reads in `known-limits.md` ("The catalog's index", T466's review); a lower disk priority for ExifTool is not possible (ADR 0030 K-Q33); no text and the second window are decided by K-Q43. `CHANGELOG.md` line; plan K3 row: T466 done, awaiting the owner's hand check of point 8's second half |
| 2026-12-06 | Hand check | OK (owner): the loupe stepped through a folder on the disk the index reads as quick as usual, and the index went on by itself a few seconds after the window was left alone. ADR 0030 §5.3 and the plan K3 row updated |
