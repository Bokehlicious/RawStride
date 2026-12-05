# T454. Catalog: size and search time with 250,000 made-up images (ADR 0030 K1d) — Done

- **Why:** ADR 0030 §5.1, K-Q14: the trigram search table makes the catalog file larger and a
  one- or two-letter word is a scan. Before K2, the owner gets the catalog's size and the search
  times on about 250,000 images (the owner's archive is about 257,000, ADR 0030 §6.1); a file
  over 1 GB or a search over 1 s, and the owner chooses how to go on. K1 has no hand check of its
  own (K-Q19); this measurement is what the owner gets. Last of four tasks: T451 → T452 → T453 →
  T454.
- **Crates:** `rawstride-catalog`. **Files:**
  - `crates/rawstride-catalog/tests/measure.rs` (new);
  - `tools/check.ps1` (one name added to a list, as `docs/TESTING.md` §5 asks of a new time
    measurement);
  - `docs/test-inventory.md`.
- **Model:** Opus — one crate and three files, but the cold read found gaps in the made-up data
  (fixed), so `docs/tasks/reviewing.md` §6's Sonnet rule does not hold.
- **What:**
  1. **The test** `catalog_size_and_search_time_with_250000_images` in
     `crates/rawstride-catalog/tests/measure.rs`, `#[ignore]` with a reason ("a time
     measurement, run by hand with --release"). Its catalog is
     `<CARGO_TARGET_TMPDIR>/catalog-measure/catalog.sqlite` (`env!("CARGO_TARGET_TMPDIR")`, in
     the project's `target` folder, `AGENTS.md` §5); at the start the folder is removed if present
     and created again (only that folder; T451 makes a missing folder an error), and it is left
     after the run.
  2. **The random numbers:** a linear congruential generator in the test, no new dependency:
     `state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)`, the
     value `state >> 33`, the seed `0x5253_5443`; `below(n)` is the value modulo `n`. Every draw
     below is made in the order written, image by image, so a run is reproducible.
  3. **The vocabulary:** from the syllables `ka lo mi sa ve ru to ni ha bo de fi gu je pa ro si tu
     å ä ö ång sjö bär`, words of `2 + below(4)` syllables (picked with `below(24)`) are made
     until there are 1,000 distinct words of 4–14 characters (`chars().count()`); a word outside
     that length or seen before is dropped. `vocab[i]` is the i-th word kept. The test prints how
     many of the 1,000 hold `å`, `ä` or `ö`.
  4. **The made-up images**, 250,000, written through the public `Writer`:
     - folder `k` in `0..2500`: volume `volume-1` when `k` is even, `volume-2` when odd; its day is
       2005-01-01 plus `3 * k` days (a small civil-date function in the test), its path
       `YYYY\YYYY-MM-DD`;
     - image `j` in `0..100` of folder `k`: file name `DSC<n>.<ext>` with `n = (k * 100 + j) %
       100_000 + 1` written with five digits, `ext` `ARW`, `DNG`, `JPG` for `j % 3` = 0, 1, 2, and
       `file_type` the same text; `capture_time` the day's seconds (as the folder filter's
       `Value::Date`: seconds since 1970-01-01 00:00:00, no time zone) plus `21_600 + j * 300`;
       `mtime_ns` = `(capture_time + 10) * 1_000_000_000`; then, drawn in this order:
       `size` = `20_000_000 + below(40_000_001)`; `stars` = `below(6)`, 0 giving `None`;
       `label` = `below(10)`, 0–4 giving `Red`, `Yellow`, `Green`, `Blue`, `Purple`, else
       `None`; `camera` = `Camera <below(6) + 1>`; `lens` = `Lens <below(12) + 1>`;
       `focal_length` = `14 + below(587)`; `aperture` from `[1.4, 2.0, 2.8, 4.0, 5.6, 8.0,
       11.0]` by `below(7)`; `exposure_time` = `1 / 2^below(13)`; `iso` = `100 * 2^below(7)`;
       keywords: `3 + below(8)` words `vocab[below(1000)]` (a word drawn twice is linked once);
       `title` when `below(10) == 0`: 3 words `vocab[below(1000)]` joined by a space; `headline`
       when `below(20) == 0`: 2 such words; `description` when `below(10) == 0`: 12 such words;
       when `below(10) < 3`: `city` = `vocab[below(200)]`, `country` = `vocab[200 + below(20)]`,
       `location` = `vocab[220 + below(400)]`, otherwise all three `None`; `person_shown` when
       `below(20) == 0`: `1 + below(3)` names `Person <below(300) + 1>`, else empty; `creators`
       = one name `Creator <below(3) + 1>`; position when `below(100) < 15`: `latitude` = `55.0
       + below(14_000) / 1000`, `longitude` = `11.0 + below(13_000) / 1000`;
       `copyright_notice` `None`.
     - 250 batches of 1,000 images (folders in order); each batch's answer is awaited before
       the next is queued (so the queue holds one batch), and asserted `Ok`.
  5. **The order of the run and what it prints** (`println!`, one line each, so `--nocapture`
     shows them; times in seconds with three decimals, sizes in bytes exactly; the limits are
     compared with the unrounded values):
     1. `Writer::start`, the 250 batches, `close()`: the time of all three together, and images
        per second.
     2. A plain `rusqlite::Connection` (the crate's dependency, so the test may use it):
        `PRAGMA wal_checkpoint(TRUNCATE)` read with `query_row` (it returns `busy, log,
        checkpointed`), asserting `busy == 0`; then the size of `catalog.sqlite`
        (`fs::metadata`), the size of `catalog.sqlite-wal` or `no -wal file` when it does not
        exist, and the search table's size: `SELECT sum(pgsize) FROM dbstat WHERE name IN
        ('search_data', 'search_idx', 'search_content', 'search_docsize', 'search_config')` (the
        bundled SQLite has `dbstat`; an FTS5 table's data lies in these shadow tables, not in
        `search`). The connection is dropped.
     3. A `Reader`: `image_count`, asserted to be 250,000.
     4. For each search text, with the same `Reader`: one run not counted, then 5 runs timed;
        printed: the text, the hits of the last run, the median (`sorted[2]`) and the longest.
        The texts: `a`; `jö`; the characters 1..4 of `vocab[0]` (three characters); `vocab[0]`;
        `vocab[0] vocab[1]`; `vocab[0] ka`; `qqqqq`. Asserted: `vocab[0]` has at least one hit
        and `qqqqq` none. No time or size is asserted (the owner chooses, K-Q14).
  6. **The limits** (`docs/tasks/reviewing.md` §7, item 1), printed last, each line ending in
     `over the limit` or `within the limit`: one line for the size, `catalog.sqlite`'s bytes of
     point 5.2 compared with `> 1_000_000_000`; one line per search text, its median compared with
     `> 1.000` s. No tolerance.
  7. **`tools/check.ps1`:** add `'catalog_size_and_search_time_with_250000_images'` to
     `$skippedIgnoredTests`, after `'the_filter_read_of_a_real_folder'`. Nothing else in the file.
  8. **Run it** once by hand, as `docs/TESTING.md` §5 says, and paste its printed lines into the
     log row: `cargo test --workspace --release -- --ignored --nocapture
     catalog_size_and_search_time_with_250000_images`. The log row also gives what
     `docs/TESTING.md` §4.6 asks of a measurement: the CPU, the RAM, the Windows version, the disk
     `target` lies on (SSD or HDD), the build (`--release`), the data (this test's made-up
     images), the method (5 runs after one not counted) and that nothing else heavy ran. It also
     says that the searches ran with the file in the disk cache, right after it was written: a
     first search on a cold disk is not measured.
- **Tests to add:** the one of point 1. Record it in `docs/test-inventory.md` as an ignored time
  measurement: a row for `crates/rawstride-catalog/tests/measure.rs` in the form of the other
  integration-test rows, and the totals; the file's lines are long, so change it by a script
  (`CLAUDE.md` §4).
- **Not in this task:** any change to the catalog's code, schema or search; if the numbers are
  over a limit, report them, do not change anything (the owner chooses).
- **Rules:** `AGENTS.md` §3 and §5 (build only in `target`; no `CARGO_TARGET_DIR`). In
  `tools/check.ps1` only the line of point 7. `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement of point 8 is in the log, and
  `git status --short` shows only the files above (the new one untracked) and this task file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added; waits for T453, the cold read and the chain review |
| 2026-12-05 | Blocked | Cold read: the files and the run command fit; Sonnet once the data is exact. Fixed: the generator (constants, seed, draw order), the vocabulary, every field's rule, unique folders and file names; batches awaited one at a time; the order writer → checkpoint (`query_row`, `busy == 0`) → sizes → reader → searches; the search table's size from its five shadow tables (`dbstat` is in the bundled SQLite); the search texts named; three decimals, the limits on unrounded values, one line per search; the log names what `docs/TESTING.md` §4.6 asks; the inventory row by script; Done when by `git status --short` |
| 2026-12-05 | Blocked: waits for T453 | Chain review (see T451's log): the folder made again at the start; the log says the searches ran with a warm disk cache |
| 2026-12-05 | Open | T453 done. The cold read and chain review are recorded above. |
| 2026-12-05 | Ready for review | Conditions: Intel Core i7-9700K @ 3.60 GHz, 32 GiB RAM (31.94 GiB reported by Windows), Windows 11 Home build 26300, and `target` on a Kingston SNV3S1000G SSD. The `--release` run used this test's 250,000 synthetic images. The writer timing includes generating records batch by batch. Search used one untimed run followed by five timed runs per text. The database was in the disk cache immediately after writing, so a first search on a cold disk was not measured. No other heavy workload was run during the measurement.<br>`Vocabulary: 598 of 1000 words contain å, ä or ö`<br>`Catalog write: 51.676 s, 4837.791 images/s`<br>`catalog.sqlite: 203522048 bytes`<br>`catalog.sqlite-wal: 0 bytes`<br>`Search table: 104275968 bytes`<br>`Search "a": 250000 hits, median 0.075 s, longest 0.078 s`<br>`Search "jö": 171575 hits, median 0.082 s, longest 0.086 s`<br>`Search "itu": 48137 hits, median 0.005 s, longest 0.005 s`<br>`Search "mitujefibär": 2492 hits, median 0.005 s, longest 0.005 s`<br>`Search "mitujefibär rumi": 160 hits, median 0.006 s, longest 0.006 s`<br>`Search "mitujefibär ka": 1733 hits, median 0.007 s, longest 0.008 s`<br>`Search "qqqqq": 0 hits, median 0.000 s, longest 0.000 s`<br>`Catalog size limit (1000000000 bytes): within the limit`<br>`Search "a" median limit (1.000 s): within the limit`<br>`Search "jö" median limit (1.000 s): within the limit`<br>`Search "itu" median limit (1.000 s): within the limit`<br>`Search "mitujefibär" median limit (1.000 s): within the limit`<br>`Search "mitujefibär rumi" median limit (1.000 s): within the limit`<br>`Search "mitujefibär ka" median limit (1.000 s): within the limit`<br>`Search "qqqqq" median limit (1.000 s): within the limit`<br>Ordinary verification<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD e50ebf05433660686347aa79c2e5bd3e292d7706`<br>`Tested state: files 31e633fa019361473e78d62511bba4885e0ae29d7b0515102a374406ffba2a8c`<br>`Tested state at end:`<br>`Tested state: HEAD e50ebf05433660686347aa79c2e5bd3e292d7706`<br>`Tested state: files 31e633fa019361473e78d62511bba4885e0ae29d7b0515102a374406ffba2a8c`<br>`Tested state: unchanged during the run`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK` |
| 2026-12-05 | Done | Reviewed: the code matches points 1–8 (the generator, the draw order, the vocabulary, the 250 awaited batches, checkpoint → sizes → reader → searches, the limits on unrounded values, the one line in `check.ps1`, the inventory row and totals); nothing sent back. Notes, no change: the write time also covers making the records (the log says so; small beside 51.7 s); the folder is removed only after its resolved path is checked (stricter than point 1); point 4's file number reaches `100000` (six digits) for two images, harmless as the names stay unique. The reviewer's `.\tools\check.ps1`: all five steps OK, 3562 passed, 135 ignored, 0 failed, no code warning, state unchanged during the run (the same `files` as the agent's). The measurement was not run again (not a `PW_TESTDATA` test; the agent's numbers are in the row above). Result: 0.20 GB and every median at most 0.082 s, both within the limits, so nothing for the owner to choose (K-Q14); recorded in ADR 0030 §3.2 and the step plan. No leftovers. No change-log line (only a test). K1 done; no hand check of its own (K-Q19), it comes with K2, whose questions are next |
