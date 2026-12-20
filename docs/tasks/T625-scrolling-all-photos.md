# T625. ADR 0030 K-Q126: scrolling All Photos as quick as a folder tab — Open

- **Why:** K9's `latency.ps1` run (ADR 0030, "K9's `latency.ps1` run of K-Q126", owner,
  2026-12-20): a down arrow in the contact sheet of the All Photos tab of 500,000 made-up images
  first changes the screen after 161 ms (median), against 55 ms in a folder tab of about 90
  images. The owner does not accept this: this task makes it as quick as in a folder tab and
  starts by measuring where the time goes. Step K9b: T617 → T618 → T625 (this task) → a task for
  Show Folder in Catalog.
- **What the user notices:** in the All Photos tab of 500,000 images, the arrow keys, Page Up,
  Page Down, Home and End in the contact sheet move the current image and scroll as quickly as
  in a folder tab, with Shift too when it moves a row or a page; a Shift move that marks
  hundreds of thousands of images (Shift+End) may take longer (owner, 2026-12-20, ADR 0030
  K-Q126). Everything else stays: which image becomes current, the
  marking, the scrolling, the status line and the folder tab's behaviour.
- **What must never happen to the user's files:** a move making current or marking an image the
  tab does not show, or an image the filter hides staying marked. A command (Delete, Move,
  a rating, metadata) acts on the marked images, so the marking after a move, with or without
  Shift, is exactly what it is today. Today a move first drops the images that stopped matching
  without a key (a rating or metadata that changed and no longer passes the star or metadata
  filter, the search, or an export now hidden under its original) and only then moves; that
  stays for every kind of filter, in a folder tab and a catalog tab, and also where the same
  move serves the preview and the map's strip.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (the timing test, and the
  contact sheet's key handling if the time is there), `browse.rs`, `grid.rs`, `selection.rs`, `filter.rs`,
  `tabs.rs`, `tools/check.ps1` (the skipped list), `docs/test-inventory.md`.
- **Model:** Opus: a move sets the marking that later commands write to.
- **What:** (the design is the agent's)
  1. First an ignored timing test, built as `timing_of_the_map_view_with_500000_positions`
     (T608, T618) builds its tab: the All Photos tab of 500,000 made-up images on a volume not
     connected (with the fixture's own few images), the contact sheet shown. It times five
     down-arrow frames (the key's frame drawn and tessellated, without the GPU, as T618) and
     prints where the time of such a frame goes, part by part, at least: the move with its
     filtering and marking, the key handling, the contact sheet's drawing, and what the app's
     frame does that the test's frame leaves out (the status line, the catalog's details and
     follow requests), timed on its own; the same for a folder tab of 90 images. Parts may be
     timed with test-only code (`#[cfg(test)]`), none in the program as built. Its name goes
     into `$skippedIgnoredTests` in `tools/check.ps1` (`docs/TESTING.md` §5). Run it and write
     the parts in the log row before changing anything else.
  2. Then remove the work that grows with the tab's images from a move and from the frames it
     causes, where the measurement shows it. If most of the time is outside the files above, stop
     and report the measurement instead (`docs/tasks/README.md` rule 2).
  3. The test of point 1 then asserts its limit: each down-arrow frame and each Shift+down-arrow
     frame in All Photos at most 16 ms (a 60 Hz frame); it also prints, without a limit, one
     Shift+End from the top.
- **Tests to add:** through the key; what a test waits for as `docs/TESTING.md` §4.8 says.
  - The timing test of point 1 (ignored, made-up images, no `PW_TESTDATA`).
  - In a catalog tab and in a folder tab, with a star filter and with a metadata filter: an image
    whose rating or metadata changed without a key so the filter hides it is not current or
    marked after a down arrow, and with Shift the marked range is the shown images from the
    anchor, as today. The change comes by a route the app itself takes (in a catalog tab an
    image without a known rating passes the star filter, so for example a catalog details answer
    or a read of the file), waited for as §4.8 says; the report names the route. Also an export
    hidden under its original in a folder tab. Existing tests may cover a part; the report says
    which.
  - No existing test is changed.
- **Measurement:** the timing test run by hand as T608's point 3 says, the printed lines and the
  conditions in the log row (`docs/TESTING.md` §4.6). After Done the reviewer runs `latency.ps1`
  with the owner, as in K9, against the folder tab's median measured the same day; the owner
  judges.
- **Not in this task:** opening the tab and its memory (T608, accepted); the Map view (T618);
  scrolling with the wheel or the scroll bar, which moves no current image; making a Shift move
  over hundreds of thousands of images quick (a known limit, written at Done with the printed
  time).
- **Rules:** `docs/tasks/README.md`, `docs/TESTING.md` §4.6 and §4.8. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-20 | Blocked | Written against the code after T618 (`reviewing.md` §12); waits for its cold read |
| 2026-12-20 | Blocked | Cold read (one): fixed in the text: the move's filtering before it covers every kind of filter, the search and hidden exports, not only stars (`browse.rs` `refilter`), and the same move serves the preview and the map's strip; the timing test names its parts, including what the app's frame does that the test's frame leaves out (the status line, the catalog's details and follow requests), and may time them with test-only code; the fixture's own few images besides the 500,000; a catalog tab's rating change comes by the app's own route, since an image without a known rating passes the star filter there. Needs the owner: a Shift move over a very long range (Shift+End in All Photos, a marking of hundreds of thousands) is not quick as the marking is kept today, and the task timed only the plain down arrow |
| 2026-12-20 | Open | Owner, 2026-12-20, as proposed (ADR 0030 K-Q126): as quick as a folder tab are the plain moves and a Shift move of a row or a page; a Shift move marking hundreds of thousands may take longer and becomes a known limit at Done. Written into What the user notices, point 3 and Not in this task; set Open |
| 2026-12-20 | Open | The task agent asked before starting: `docs/TESTING.md` §5 puts a new timing test in `check.ps1`'s skipped list, and the file was missing from the list (as T608 and T623 had it). Owner, 2026-12-20: `tools/check.ps1` (the skipped list) added to Files and point 1 |
