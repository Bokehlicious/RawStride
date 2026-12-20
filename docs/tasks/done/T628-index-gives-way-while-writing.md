# T628. Catalog: the index gives way while metadata is written (ADR 0030 K-Q43) — Done

- **Why:** the owner, 2026-12-20 (ADR 0030, the note after K-Q43): adding a keyword to 35 marked
  images on E: took 20 s in the folder's catalog tab and 5 s in its folder tab. T627 showed why:
  the index gives way only on the shown folder tab's disk (K-Q43), so in a folder tab it waited
  5 s after the Write click, which happened to cover the writes, while in a catalog tab it read
  the written files at once, through a second ExifTool on the same disk.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/metadata.rs` (the paths with an unanswered write are known only there),
  `docs/test-inventory.md`.
- **What the user notices:** writing metadata (Apply to All Marked, a template, Set Position for
  Marked, a capture-time change, the metadata window's Write for one image, a rating or a
  rotation) takes as long in a catalog tab as in a folder tab of the same images. The catalog
  takes in the new values a few seconds after the writes end instead of during them.
- **What:** (the design is the agent's)
  1. While any of RawStride's metadata writes is queued or sent and not yet answered, the index
     starts no new read on the disk of an image being written, in every tab and with the metadata
     window open or closed. It goes on by itself when no write on that disk has been unanswered
     for 5 s (K-Q43's time). Each image's own disk counts: marked images on two disks make the
     index give way on both. A rotation that waits for its embedded value has no write yet and
     does not count.
  2. The time is renewed by the frames, so a frame must run while a write is unanswered even with
     no input (a repaint asked for); check that each kind of write above asks for one, and make it
     do so if not.
  3. K-Q43's rule stays as it is: the shown folder tab's disk while the window is working. The
     two add up (the later end time of a disk wins).
  4. Everything else of K-Q43 is unchanged: a read already sent is finished first, other disks
     are read on, and Pause, Resume, the counts, the status line and the Tasks list are as before;
     no text is added.
  5. T627's timing test (`timing_of_apply_to_marked_in_folder_and_catalog_tabs`) copies the
     frame's give-way steps; they are changed to follow the frame as it now is, so the test still
     measures the program. It stays ignored; run it once by hand in a release build and give its
     batch medians and "first index read" per view in the log row.
- **Tests to add:** (`docs/TESTING.md` §4.8: what each waits for is named, no sleep; waiting out
  the real 5 s is allowed, with a hang limit long enough for it)
  - in a catalog tab of the catalog test fixture that writes through ExifTool
    (`SearchWindow::with_writes`), with the program's catalog reads and each read logged (as T627's
    test does, not the fixture's empty fake reads), Apply to All Marked on the marked images through
    the metadata window (the key, the field, Apply, Write): until the batch's own answer the log has
    no read of the written files; after the last answer and the 5 s they are read, and the catalog
    finds the keyword on every marked image;
  - a batch whose writes are held unanswered longer than 5 s by a fake metadata backend, in a folder
    tab with no input after the Write click: the index still starts no read on the disk until the
    last answer (it no longer depends on the click's 5 s);
  - one write that fails: the index goes on 5 s after its answer, as after a success;
  - the disks given way are those of the unanswered writes only: with made-up drive letters, a
    write on one disk does not hold another disk (a test of the computation; the fixture has one
    disk).
- **Not in this task:** any other change to the index, the follow query or the writes; a lower
  disk priority for ExifTool (K-Q33).
- **What must never happen to the user's files:** no write is delayed, left out or changed; the
  index only waits. Tests write only to their own temporary copies and catalog.
- **Rules:** `docs/tasks/README.md`; `AGENTS.md` §3 and §5.
- **Done when:** `.\tools\check.ps1` is all OK, T627's timing test has run once with its results in
  the log, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-20 | Open | Added. Cold read: the unanswered writes' paths are private to `metadata.rs`, so it is a named file, not "only if"; the fixture's fake reads return no values, so the catalog test uses the program's reads with a log, as T627's; held writes need a fake metadata backend; another disk is shown by a test of the computation; frames must run while a write is unanswered to renew the time (point 2); T627's test copies the frame's give-way and is changed with it (point 5); the claim about when "Updating catalog" shows was dropped (the status line is unchanged); a rotation waiting for its embedded value does not count. Nothing for the owner. |
| 2026-12-20 | Ready for review | Frames renew each unanswered write's drive deadline before polling and after commands, requesting a repaint while writes remain. Four tests cover logged catalog reads and keyword search, a held folder batch, failure and separate drives. Ordinary check all OK (4888 passed, 155 ignored). T627 release on Windows 11 Home, i7-9700K, 35 of 62 fresh copies, five alternating runs per view and format. Medians in ms from Write (batch / first index read), JPEG then P7310404.ORF: folder 971 / 5994 and 1012 / 6033, folder with catalog tab kept 987 / 6004 and 1025 / 6038, catalog 1026 / 6049 and 1016 / 6034. Zero index reads during all 30 batches. One measured series reported, repeated because PowerShell hid the first output. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 0a2464ba37ce7dda7890e29a0413f29c51832d9f<br>Tested state: files 74d512d3010cce47131401f205d10d551977c13d83c258625685691ad9221f1a<br>Tested state at end:<br>Tested state: HEAD 0a2464ba37ce7dda7890e29a0413f29c51832d9f<br>Tested state: files 74d512d3010cce47131401f205d10d551977c13d83c258625685691ad9221f1a<br>Tested state: unchanged during the run |
| 2026-12-20 | Done | Review: the diff is the three named files plus this file. Each frame notes the disk of every unanswered write (ratings, rotations, the metadata window's single Write, Apply to All Marked, template and position batches, capture-time batches; a rotation waiting for its embedded value is not counted) before `draw` polls the answers, and again after the commands, with a repaint asked for while writes remain; K-Q43's folder-tab rule is kept and the two add up in `DiskUse`. T627's test follows the frame with both steps. The held-writes tests drive the frame's give-way and poll steps by hand with a fake worker rather than through the metadata window; the catalog-tab test goes through the window, so this was accepted. The reviewer's `check.ps1`: `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 0a2464ba`, `files 74d512d3…`, unchanged during the run; fmt, personal data, hooks, audit, tests (4,888 passed, 0 failed, 155 ignored), clippy (no warnings), doc all OK. T627's timing test run again by the reviewer (`--release`, `PW_TESTDATA` set, 323 s): batch medians JPEG 1012 / 1017 / 1028 ms, ORF 1017 / 1074 / 971 ms (folder tab / catalog tab kept / catalog tab); first index read 5.99–6.09 s in every view; 0 index reads in all 30 batches. No extra code review (one crate, four files, no safe write). Change log: one line under Fixed, Catalog tabs. No leftovers. The owner may try the 35-image keyword in a catalog tab on E: again; it is not a step's hand check. |
