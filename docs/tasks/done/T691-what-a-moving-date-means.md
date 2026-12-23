# T691. K10d: what a moving date means, the calculation — Done

- **Why:** ADR 0030 §5.10, K-Q194 (K10d): This Year, Last Year and Last … Days for Capture Date, so that a
  collection such as Five stars last year follows the calendar by itself. This task takes only the
  calculation, before its place in the order of the steps (owner, 2026-12-23), because ADR 0028 L7 works in
  the windows at the same time.
- **The user notices:** nothing yet. The choices come in "Filter…" and in a collection's window in a later
  task of K10d.
- **What must never happen:** an image found or left out by a day because of a time zone, a leap day or the
  turn of the year; an image without a capture date found by a moving date (a collection with None finds what its rules do not, K-Q180).
- **Crates:** `rawstride-core`, and a test in `rawstride-catalog`. **Files:** a new module
  `crates/rawstride-core/src/moving_date.rs` with its tests, `src/lib.rs`;
  `crates/rawstride-catalog/src/query_tests.rs`; `docs/test-inventory.md`.
- **What:**
  1. **The three moving dates:** this year, last year, and the last N days. N is a whole number from 1 to
     36,500 (a hundred years); any other number is refused with a reason, with an error type of the module's own.
  2. **What each covers on a given day,** from the first second of its first day to the last second of its
     last day:
     - This Year: 1 January to 31 December of the day's year.
     - Last Year: the same for the year before.
     - Last N Days: the day itself and the N − 1 days before it.
  3. **It becomes an ordinary Capture Date row** ("between", both ends included), in the same form as a month's
     row (`month_capture_row`). The folder filter and the catalog's search then need no change, and
     they give the same images.
  4. **The day is given by the caller** as a day number of `dates.rs`; the module reads no clock (`rawstride-core`
     does no I/O). It is the computer's local date. A capture date has no time zone and is compared as the
     camera wrote it, as Capture Date is today.
  5. A day so far off that an end cannot be counted exactly gives no row: an end beyond ±2^53 seconds, where
     the row's numbers no longer hold every second. Nothing panics or wraps round.
  6. The moving date is a type of its own, public and apart from the row it gives, so that the later task can
     keep it in a filter row and in a collection's file. A row alone would hold fixed dates.
- **Tests to add:**
  - `rawstride-core`: each moving date on an ordinary day, on 1 January, on 31 December and on 29 February;
    Last Year when either year is a leap year; Last 1, 7 and 366 Days, over a month's end, a year's end
    and a leap day; days before 1970; N of 0, 1, 36,500 and 36,501; the first and the last day number there
    is. Through `Filter`: the first and the last second are found, the second before and the second after are
    not, nor is an image without a capture date.
  - `rawstride-catalog`: for each of the three, the same made-up images at and just outside both ends, one
    without a capture date and one that could not be read, are found by the catalog's search exactly as by
    `Filter`; the same with None of the rules, which finds the images without a capture date (K-Q180).
- **Not in this task:** the choices in the windows and their texts; how a collection's file keeps a moving
  date; when an open tab and the numbers follow a new day; the rows Edited, Exported and Export Older Than
  Edit (K-Q195). They are listed for K10d in `plans/adr-0018-0025-steps.md`'s row and are written after L7.
- **Rules:** `AGENTS.md` §3 and §5; no new dependency. The existing tests stay unchanged. The work is done on
  the branch `k10d/moving-dates`, which starts from `k10a/faster-collection-numbers` (T690, not merged yet).
  `rawstride-core` and `rawstride-catalog` may be checked on their own on Linux and `check.ps1` run on GitHub
  on this branch, as for T690 (owner, 2026-12-23).
- **Done when:** `.\tools\check.ps1` is all OK (run on GitHub), and `git diff --stat` and `git status` show only
  the files above, this task's file and the documents its Done row names.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added at the owner's request, beside ADR 0028 L7. Waits for its cold read and for the owner: whether today counts in Last N Days, and what happens to an image dated after today |
| 2026-12-23 | Blocked | Cold read (a fresh agent, against the code): nothing stops the task, and no other file has to change; `Filter` and the catalog's search treat the row alike. Written in: None finds images without a capture date; how far off a day may be; the type kept apart from its row. The two questions to the owner stay |
| 2026-12-23 | Open | The owner's answers (ADR 0030 K-Q194): today counts in Last N Days, which ends with today; This Year is the whole calendar year, also the days after today. What 2 says so already |
| 2026-12-23 | Ready for review | A new module, `moving_date.rs`: the moving date, a checked number of days, and the ordinary row it gives on a day. The filter and the catalog's search are unchanged. On Linux: 60 tests passed in `rawstride-core` and 201 in `rawstride-catalog`, no clippy or doc warnings; `check.ps1` not run yet |
| 2026-12-23 | Ready for review | Independent code review (a fresh agent; asked for by the owner, since the code was written by the reviewing session): no fault in the dates; every day of the years 1 to 9999 was compared with a standard calendar. Fixed: the number of days is now checked whatever whole number is typed, also a negative one or one above 65,535; bounds as fixed seconds in a test, 1900 among them; the images found with None written out. For the later task: a moving date that gives no row must not drop its rule in silence, since Any and None would then find other images. On Linux: 61 tests passed in `rawstride-core` and 202 in `rawstride-catalog`, no clippy warnings; `check.ps1` runs on GitHub after this commit |
| 2026-12-23 | Done | Review: approved after the independent review's points were fixed. No file outside the list, but for the ADR, the plan and T690's own review, merged in. `check.ps1` on GitHub (Windows, run 51417086514) all OK: 5361 passed, 0 failed, 171 ignored; no code warnings; the numbers are read from the job's log.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD f5e548e292dd6a2b4376ebd727490146da0854c3<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left: what the later task of K10d must take up, in `plans/adr-0018-0025-steps.md`, "Taken up when a step is written". No line in `CHANGELOG.md`: the user notices nothing yet |
