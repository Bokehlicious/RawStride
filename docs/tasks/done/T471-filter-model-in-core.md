# T471. Catalog search: the filter model moves to `rawstride-core` (ADR 0030 K5a) — Done

- **Why:** ADR 0030 K-Q63 (decided by the owner 2026-12-07, §5.5, with the owner's narrowing of
  the same day): the catalog translates a tab's filter to SQL (T474), and `rawstride-catalog` must
  not depend on the shell crate. So the filter model (the fields, the conditions, the quick search,
  the star and label filter and the date arithmetic) moves to `rawstride-core`. The conversion of
  Exif and IPTC values stays in `rawstride`: it is built on types of `rawstride-metadata` and
  `rawstride-raw`, which depend on `rawstride-core`, and the catalog's index already uses the same
  function as a folder tab (`exif_values_with_capture`, `catalog_index.rs`). A move only: nothing
  a user sees changes. First of eleven tasks: T471 → T472 → T473 → T474 → T475 → T476 → T480 →
  T477 → T481 → T478 → T479.
- **Crates:** `rawstride-core`, `rawstride`. **Files:**
  - `crates/rawstride-core/src/lib.rs` (the module declarations);
  - `crates/rawstride-core/src/filter.rs` (new: the text and metadata filter model);
  - `crates/rawstride-core/src/rating_filter.rs` (new: the star and label filter);
  - `crates/rawstride-core/src/dates.rs` (new: the day arithmetic);
  - `crates/rawstride/src/meta_filter.rs`;
  - `crates/rawstride/src/filter.rs`;
  - `crates/rawstride/src/filter_values.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — two crates, and the moved tests must keep every case.
- **What:**
  1. **The text and metadata model** (`rawstride-core/src/filter.rs`, `pub mod filter` in
     `lib.rs`): move from `rawstride/src/meta_filter.rs`, unchanged in behaviour, `FILE_TYPES`,
     `Group`, `Field` (with `ALL`, `group`, `kinds`, `has_value_list`), `Value`, `Condition`,
     `ConditionKind`, `RowError`, `Row`, `Outcome`, `ImageValues` and `Filter`, with their doc
     comments. `SEARCH_FIELDS` becomes `pub` (T474 and the catalog writer's comment use it).
     `ImageValues::texts` and `ImageValues::number` stay private; T474 needs no access to them.
     `normalized` is not moved: the model calls `crate::normalized_text` directly.
  2. **What stays in `meta_filter.rs`:** `pub use rawstride_core::filter::*;` and the
     `pub(crate) fn normalized` wrapper the other shell modules call, so no other shell file
     changes. Its module comment says where the model is now.
  3. **The star and label filter** (`rawstride-core/src/rating_filter.rs`,
     `pub mod rating_filter`): move from `rawstride/src/filter.rs` `StarCondition`,
     `StarFilter`, `LabelChoice`, `LabelFilter` (with `all`, `only`, `is_all`, `contains`,
     `toggle`, `choices`, which becomes `pub`), `Filter`, `STAR_FILTERS`, `STAR_CONDITIONS` and
     `LABEL_CHOICES`, and the private `choice_bit`, `label_bit`, `ALL_CHOICES`, `REJECTED`.
     `LabelFilter::matches` becomes `pub`. The match becomes
     `pub fn matches(filter: &Filter, stars: Option<i8>, label: Option<&str>) -> bool` with the
     body of today's `matches` after its two `let` lines. The doc comments that name
     `rawstride_metadata::LABELS` keep the name (the labels are the same five strings; core does
     not depend on `rawstride-metadata`).
  4. **What stays in `filter.rs`:** `pub use rawstride_core::rating_filter::{…}` of every moved
     public item except `matches`; a `pub fn matches(filter: &Filter, rating: Option<&Rating>) ->
     bool` that takes the stars and label out of `rating` as today and calls the core function;
     `visible` and `nearest_visible`, unchanged.
  5. **The day arithmetic** (`rawstride-core/src/dates.rs`, `pub mod dates`): move
     `SECONDS_PER_DAY`, `day_number` and `civil_date` from `filter_values.rs`, made `pub`.
     `filter_values.rs` keeps them reachable under their old paths with
     `pub(crate) use rawstride_core::dates::{SECONDS_PER_DAY, civil_date, day_number};`, so
     `filter_window.rs` and the others do not change. `capture_seconds`, `camera_name`,
     `exif_values`, `exif_values_with_capture` and `iptc_values` stay where they are.
  6. **Tests move with their code:** the tests of `meta_filter.rs` move to `filter.rs` in core
     unchanged (their names and cases kept). The tests of `filter.rs` that use only the moved
     items move to `rating_filter.rs` in core, calling the core `matches` with the stars and label
     of the `Rating` they built: the helper `rating` becomes a pair `(Option<i8>, Option<&str>)`,
     and a call `matches(&f, None)` (no `Rating` at all) becomes `(None, None)`, which is what the
     shell's wrapper passes for `None`. `no_rating_counts_as_unrated` stays in the shell, so the
     wrapper keeps a test of its `None`. The tests that use `crate::rating_text` or
     `rawstride_metadata::LABELS`, and those of `visible` and `nearest_visible`, stay in the shell.
     Helpers and constants both sides use (`stars_only`, `label_only`, `set_of`, `RED`, `YELLOW`,
     `GREEN`, `STAR_VALUES`, `STAR_EXPECTED` and any other) are copied into each test module that
     uses them, and a copy no test of its module uses is left out (no `dead_code` warning). The
     test of `civil_date` and `day_number` (`civil_dates_round_trip_over_leap_day_and_epoch`)
     moves to `dates.rs`. No test is split in two.
  6b. **Module comments:** `rating_filter.rs` says it is the star and label filter of a tab (ADR
     0014 §2.1–§2.3, amendments 1 and 2), plain Rust, used by folder and catalog tabs; `dates.rs`
     says it counts days from 1970-01-01 in the proleptic Gregorian calendar; the shell's
     `filter.rs` keeps its comment for what stays (the visible list and the nearest visible
     image) and names `rawstride_core::rating_filter`. `rawstride-core`'s crate comment lists the
     filter model, the star and label filter and the day arithmetic among its responsibilities.
  7. **`docs/test-inventory.md`:** the counts of both crates and the description of
     `rawstride-core`'s tests (the model's tests now there), by script as `CLAUDE.md` §4 says.
- **Tests to add:** none beyond the moved ones; one new test in `rating_filter.rs`:
  `LABEL_CHOICES`' labels are the five strings `"Red"`, `"Yellow"`, `"Green"`, `"Blue"`,
  `"Purple"` in that order (the shell's test against `rawstride_metadata::LABELS` stays).
- **Not in this task:** the SQL translation (T474); any change of behaviour or text; moving
  `capture_seconds` or the Exif and IPTC conversion (stays in the shell, K-Q63 as narrowed).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency and no change of any `Cargo.toml` (`rawstride-core` keeps no dependencies).
  No user-visible text is added or changed. `docs/tasks/README.md` rules 1–13. Never weaken or
  rewrite a test to make it pass; a test that seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK, the total number of tests is the same as before
  plus one, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added (ADR 0030 K5, K-Q52–K-Q68 decided by the owner 2026-12-07; K-Q63 narrowed by the owner the same day: only the model moves) |
| 2026-12-07 | Blocked | Cold read: every moved item depends only on `std` and `normalized_text`, and the re-exports cover every user. Point 6: `matches(&f, None)` in the moved tests becomes `(None, None)`, `no_rating_counts_as_unrated` stays in the shell for the wrapper; shared test helpers copied, unused copies left out; no test split. Point 6b added (module comments, the crate comment) |
| 2026-12-07 | Blocked | Chain review (T471–T481): T480 raises the request number at every change of conditions, sent or not (an old answer could refill an emptied tab), and holds an answer for the active tab while a move, delete, the capture-time window or Compare holds its list; T476 keeps no `Reader` between requests (Start a New Catalog failed after a search); T475 gets `answered` and `error`, and its counts are stored as given (not counted twice); T480 uses `running()`, not `counting()`, for the K-Q65 text, and owns the glossary lines; T477 draws no edit marks and does not hide exports in a catalog tab, and Go to Folder reuses an open folder tab (owner, 2026-12-07); the rating gap after a quick new search is a known limit (owner, 2026-12-07); T472 and T479 state that the migration holds the window at the first start and that an older RawStride refuses schema 3; T478 names the request and answer enums and its stale-count limit; T481 states the batch's queue limits and matches paths by T475 point 8's rule, with a test in other case; T472's record gets `xmp_capture_time: None` too |
| 2026-12-07 | Open | Cold reads of T471–T481 and the chain review done |
| 2026-12-07 | Ready for review | Moved the filter models and day arithmetic to `rawstride-core` with shell re-exports. Preserved all existing test cases and added the label order test. Ordinary Windows check all OK (3,759 passed, 135 ignored, 0 failed). `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state at start:`. `Tested state: HEAD 100f04d7a3c7445a26771fecb7886ff05fb89bf2`. `Tested state: files e8ceef5d35863940ba373b475f5725665451ac8b6f1a50e36001cf1cceb5164d`. `Tested state at end:`. `Tested state: HEAD 100f04d7a3c7445a26771fecb7886ff05fb89bf2`. `Tested state: files e8ceef5d35863940ba373b475f5725665451ac8b6f1a50e36001cf1cceb5164d`. `Tested state: unchanged during the run`. |
| 2026-12-07 | Reviewed | Review: the moved code matches the old line for line apart from the named changes; all 69 test names kept plus the new one; the reviewer's `check.ps1` all OK (3,759 passed). Independent review (`/code-review`, the owner's yes): no bug, five nits. Fixed by the reviewer with the owner's yes: a shell test that a `Rating`'s stars and label reach the filter (`a_rating_passes_its_stars_and_label_to_the_filter`; the wrapper was tested only with `None`); `rawstride-catalog/src/writer.rs`'s comment points at `SEARCH_FIELDS` in `rawstride-core/src/filter.rs` (outside the file list, the owner's yes); the crate comment lists the three modules under Responsibilities (point 6b); a blank line left in the wrapper. Not changed: the core tests' repeated `(None, None)` checks (the tests moved unchanged) |
| 2026-12-07 | Done | `.\tools\check.ps1` all OK: 3,760 passed, 135 ignored, 0 failed (before plus two: the label order test and the reviewer's shell test); no clippy warnings. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run`. Leftover: the repeated `(None, None)` checks are noted in `docs/test-inventory.md`'s `rawstride-core` row. `docs/test-inventory.md` counts updated (core 54, `rawstride` 2122) |
