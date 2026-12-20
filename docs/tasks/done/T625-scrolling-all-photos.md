# T625. ADR 0030 K-Q126: scrolling All Photos as quick as a folder tab — Done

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
| 2026-12-20 | Ready for review | T625 agent. Intel Core i7-9700K 3.60 GHz, 32 GiB, Windows 11 Home 10.0.26300, `cargo test --workspace --release -- --ignored --nocapture timing_of_contact_sheet_navigation_500000`, one run per version, 1000 × 700 drawn and tessellated, no GPU, folder of 90 JPEG copies and All Photos with 500,000 made-up offline images plus 3 fixture images. Grid includes status calculation, status drawing and requests timed separately. Before, median Down 0.6507 ms / 65.916 ms. 90 images, Down<br>frame 316.100µs, move 3.400µs, other keys 1.400µs, grid 42.300µs, separate status 166.200µs, follow 6.500µs, details 11.700µs<br>frame 674.800µs, move 4.300µs, other keys 2.100µs, grid 126.100µs, separate status 62.200µs, follow 200.000ns, details 300.000ns<br>frame 636.100µs, move 3.600µs, other keys 1.600µs, grid 119.100µs, separate status 122.200µs, follow 100.000ns, details 200.000ns<br>frame 650.700µs, move 3.400µs, other keys 1.500µs, grid 151.600µs, separate status 59.200µs, follow 200.000ns, details 200.000ns<br>frame 693.400µs, move 3.300µs, other keys 1.200µs, grid 130.300µs, separate status 56.300µs, follow 200.000ns, details 100.000ns<br>500003 images, Down<br>frame 65.916ms, move 13.664ms, other keys 4.400µs, grid 51.874ms, separate status 281.500µs, follow 300.000ns, details 32.900µs<br>frame 65.773ms, move 12.966ms, other keys 8.800µs, grid 52.204ms, separate status 87.300µs, follow 300.000ns, details 31.800µs<br>frame 65.470ms, move 12.683ms, other keys 6.900µs, grid 52.203ms, separate status 232.100µs, follow 300.000ns, details 32.300µs<br>frame 66.842ms, move 13.681ms, other keys 10.300µs, grid 52.500ms, separate status 107.700µs, follow 200.000ns, details 33.100µs<br>frame 66.063ms, move 13.240ms, other keys 8.800µs, grid 52.147ms, separate status 89.100µs, follow 400.000ns, details 33.200µs <br>Final run, median Down 0.7048 ms / 0.6185 ms and Shift+Down 0.6419 ms / 0.6161 ms (folder / All Photos). All ten All Photos frames ≤ 0.7642 ms. Shift+End marked 500,003 in 29.696 ms. The limit excludes Shift+End. An intermediate build failed two existing reversed-order metadata tests. The final lookup checks the direct index and otherwise searches in display order. Both tests passed on rerun.<br>90 images, Down<br>frame 290.800µs, move 700.000ns, other keys 1.300µs, grid 36.800µs, separate status 178.700µs, follow 4.000µs, details 3.100µs<br>frame 704.800µs, move 1.300µs, other keys 2.100µs, grid 130.800µs, separate status 61.700µs, follow 200.000ns, details 500.000ns<br>frame 683.700µs, move 1.500µs, other keys 2.400µs, grid 125.000µs, separate status 123.200µs, follow 200.000ns, details 400.000ns<br>frame 713.300µs, move 1.500µs, other keys 10.100µs, grid 163.800µs, separate status 70.300µs, follow 100.000ns, details 200.000ns<br>frame 714.500µs, move 1.100µs, other keys 2.000µs, grid 155.700µs, separate status 58.100µs, follow 200.000ns, details 200.000ns<br>90 images, Shift+Down<br>frame 395.300µs, move 10.200µs, other keys 1.100µs, grid 143.300µs, separate status 68.300µs, follow 200.000ns, details 200.000ns<br>frame 693.600µs, move 1.400µs, other keys 1.300µs, grid 121.300µs, separate status 36.000µs, follow 100.000ns, details 200.000ns<br>frame 615.700µs, move 1.400µs, other keys 1.200µs, grid 113.300µs, separate status 98.100µs, follow 100.000ns, details 200.000ns<br>frame 641.900µs, move 1.600µs, other keys 1.100µs, grid 120.400µs, separate status 54.200µs, follow 100.000ns, details 100.000ns<br>frame 677.200µs, move 1.800µs, other keys 1.200µs, grid 143.600µs, separate status 41.800µs, follow 200.000ns, details 200.000ns<br>500003 images, Down<br>frame 341.900µs, move 700.000ns, other keys 1.200µs, grid 116.000µs, separate status 295.500µs, follow 300.000ns, details 30.100µs<br>frame 646.400µs, move 1.000µs, other keys 1.200µs, grid 185.300µs, separate status 52.400µs, follow 100.000ns, details 24.900µs<br>frame 617.200µs, move 800.000ns, other keys 1.200µs, grid 177.400µs, separate status 190.500µs, follow 100.000ns, details 22.700µs<br>frame 618.500µs, move 900.000ns, other keys 1.300µs, grid 177.800µs, separate status 58.500µs, follow 100.000ns, details 22.200µs<br>frame 764.200µs, move 800.000ns, other keys 1.100µs, grid 206.200µs, separate status 48.100µs, follow 200.000ns, details 23.000µs<br>500003 images, Shift+Down<br>frame 415.700µs, move 1.500µs, other keys 1.000µs, grid 203.500µs, separate status 60.400µs, follow 100.000ns, details 23.400µs<br>frame 616.100µs, move 1.200µs, other keys 1.100µs, grid 181.400µs, separate status 27.300µs, follow 100.000ns, details 21.800µs<br>frame 603.300µs, move 1.100µs, other keys 1.200µs, grid 176.400µs, separate status 168.300µs, follow 100.000ns, details 22.800µs<br>frame 621.400µs, move 1.500µs, other keys 1.100µs, grid 180.500µs, separate status 51.600µs, follow 100.000ns, details 21.700µs<br>frame 656.600µs, move 1.600µs, other keys 1.100µs, grid 204.700µs, separate status 61.200µs, follow 100.000ns, details 22.400µs<br>Shift+End<br>frame 29.696ms, move 29.203ms, other keys 1.900µs, grid 170.000µs, separate status 72.500µs, follow 200.000ns, details 38.700µs<br>Down and Shift+Down exercised a real catalog details answer, simulated folder reload ratings and preserved export name, and IPTC answers through the write invalidation and filter read path in both tabs. Ordinary check all OK, 4880 passed, 154 ignored.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 6395aa25025732283346b12712e1bb3372846293<br>Tested state: files 9c149b5089983b05a2846ce162a752bc8efb18ee829f8402fd0d79b994227421<br>Tested state at end:<br>Tested state: HEAD 6395aa25025732283346b12712e1bb3372846293<br>Tested state: files 9c149b5089983b05a2846ce162a752bc8efb18ee829f8402fd0d79b994227421<br>Tested state: unchanged during the run |
| 2026-12-20 | Done | Reviewer. The diff read against the task, `README.md` and `AGENTS.md`; `.\tools\check.ps1` all OK, 4880 passed, 154 ignored, no `^warning` beyond `raw-decode-bench`, tested state the agent's (files `9c149b51…`). The timing test was not run again (`reviewing.md` §5). **The marking:** a move skips its two `refilter` calls only when no star, label or metadata filter and no hidden export applies, every file is shown in order, the current image is shown and every mark is within the list; `refilter` then changes nothing (its branch without filters keeps `0..len` and every mark), so the marking is exactly as before; in every other case both calls stay. The new tests cover a star and a metadata filter in a folder tab and All Photos, with and without Shift (a reload's ratings, a catalog details answer, a filter read), and an export confirmed in a folder tab; the report did not say which existing tests already covered parts. **Files:** all in the list, but in `main.rs` beyond the key handling: the time was in the contact sheet's frame (a copy of the whole tab each frame, releasing thumbnails over every cell, finding the details answers' places, the offline check of the current image), not in the key handling the Files line guessed (`reviewing.md` §8 point 4). Theoretical, left here: `draw_grid` now ends the frame early if the active tab is gone between its cells (nothing removes it there today; before, it drew from a copy); `offline_current` repeats `CatalogSearch::offline_kind`'s few lines for the current index, as `catalog_tab.rs` was not in the list; the shortcut relies on `visible` being written only by `refilter`, which holds today (`browse.rs`). **Leftovers:** Shift+End's 29.7 ms to `known-limits-accepted.md`, "Rating, moving and deleting in a catalog tab" (a consequence of K-Q126's decision). Change log: the catalog tab's line under Changed. Still to do: `latency.ps1` with the owner against the folder tab's median of the same day (Measurement) |
