# T524. The catalog query can list the images of disks not connected — Done

- **Why:** ADR 0030 K-Q90, K-Q97 and K-Q94 (owner, 2026-12-09 and 2026-12-10). K6d shows the
  images of a disk that is not connected in a catalog tab with an Offline mark. Today
  `Reader::query` returns only the images of the connected disks and counts the others
  (`Hits.not_connected`). This task, the first of K6d's chain 1 (T524 → T525 → T526), lets the
  query also return them, each marked connected or not, and keeps the cap and the counts right.
  Nothing in the program uses it yet (T525 does).
- **Crates:** `rawstride-catalog`, and one test line in `rawstride`. **Files:**
  `crates/rawstride-catalog/src/query.rs`, `crates/rawstride-catalog/src/query_tests.rs`,
  `crates/rawstride/src/catalog_tab.rs` (only `connected: true` in the `Hit` literal of the test
  `catalog_files_follow_hit_order_across_volumes_and_skip_a_lost_disk`, `#[cfg(windows)]`, near
  line 197), `docs/test-inventory.md`.
- **Model:** Opus — a change to the query that every catalog tab uses, and to its counts and cap.
- **What:**
  1. **`Hit.connected: bool`** (`query.rs`, struct `Hit`, built near line 416): set in Rust as
     `query.connected.contains(&volume_key)` (the SQL row has only the key; `query.connected` may
     be empty). `Reader::query` therefore gives `true` for every hit. The one other place that
     builds a `Hit` is the test literal in `catalog_tab.rs` named above: add `connected: true`
     there and change nothing else in `rawstride` (a search for `Hit {` finds no other).
  2. **`Reader::query_with_offline(&self, query: &Query<'_>) -> Result<Hits, CatalogError>`**
     in `query.rs`, beside `Reader::query` (line 209). `Reader::query` keeps its signature and
     behaviour exactly. Both call the same `read_hits` (line 317), which gets a parameter
     `offline: bool` (false for `query`). `Query` is not changed, so its other users need no edit.
  3. **What `offline = true` changes in `read_hits`**, for every scope except `Scope::Missing`
     and `Scope::Unreadable` (for those two nothing changes at all, not the hits and not
     `total`, `not_connected` or `missing`: images of connected disks only, K-Q83):
     - the hits CTE (`WHERE ({connected}) AND {eligible} AND {filter}`) drops the `connected`
       term: the hits are the eligible images (`i.missing = 0`) of **every** volume, in the one
       order and under the one cap (`query.limit`, K-Q94) the scope already has; the cap counts
       connected and offline images together and both limit paths (capture time descending: the
       plain `LIMIT`; every other sort: the `kept` CTE) apply to the whole set;
     - `Hits.total` counts all eligible images of every volume (the `connected AND eligible`
       count becomes `eligible`), and the cut test `limit < total` uses it;
     - `Hits.not_connected` stays `NOT connected AND eligible`, so it counts the offline images
       the cap cut as well as those listed; `Hits.missing` stays `connected AND NOT eligible`,
       so an image marked Missing on a disk not connected is in neither count and not listed;
     - an unreadable image (`unreadable = 1`, `missing = 0`) is eligible like any other, on any
       disk, in every scope but `Scope::Unreadable`.
     With `offline = false` nothing changes: `total` counts the connected images only and
     `not_connected` the others, as today.
  4. The text search (`Scope` with a filter or `Filter` text) and the rating filter apply to
     offline images exactly as to connected ones; the rows are in the catalog.
- **Tests to add** (`query_tests.rs`; each through `Reader::query_with_offline`, and one through
  `Reader::query` to show it is unchanged). Reuse `common_images()` and `scoped_catalog` (which
  already hold `OTHER_VOLUME` images, among them `offline-broken.raw`) where they fit; the cap
  needs a small catalog of its own. **Every test asserts `total`, `not_connected` and `missing`
  as well as the hits' names and `connected`:**
  - two volumes, one connected, an offline image the newest: `All Photos` lists both volumes'
    images in capture-time order (the offline one first, so connected-first is not what
    happens), `connected` true and false as expected, `total` all of them, `not_connected` the
    offline count;
  - `connected: &[]` with `offline = true`: everything listed, every `Hit.connected` false,
    `not_connected` equal to `total`;
  - the same catalog through `Reader::query`: only the connected images, as before, every
    `Hit.connected` true;
  - the cap: limit 3 with 2 connected and 3 offline images, the newest 3 overall are returned
    whatever disk they are on, `total` is 5, `not_connected` is 3 (it counts the offline images
    the cap cut); run it with `SortBy::Capture` descending and with `SortBy::Name` (the two
    limit paths);
  - a folder scope on `OTHER_VOLUME` lists that folder and the folders below it (K-Q97) and not a
    folder with a similar name (as the test near `query_tests.rs:1256`);
  - `Scope::Missing` and `Scope::Unreadable` with `offline = true`: no image of a disk not
    connected is listed, and `total`, `not_connected` and `missing` equal what `Reader::query`
    gives (compare with the existing test near `query_tests.rs:1010`);
  - an image marked Missing on a disk not connected: not listed, `not_connected` and `missing`
    do not count it;
  - an unreadable image on a disk not connected is listed in a search scope;
  - a text filter and a rating filter each keep an offline image that matches and drop one that
    does not.
- **Not in this task:** any other change in `rawstride` (T525), a new field in `Query`, the
  thumbnails.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11 and 12 (`docs/test-inventory.md`: counts and the
  crate's description).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added (owner's decisions K-Q90, K-Q94, K-Q97); waits for its cold read and the chain review |
| 2026-12-11 | Blocked | Cold read (fresh agent, against `query.rs`, `query_tests.rs`, `catalog_tab.rs`): not doable as first written. Fixed in the text: (1) the test literal of a `Hit` in `catalog_tab.rs` (near line 197) breaks when `Hit` gets a field: the file and the one line are now named, and "Not in this task" and the Crates line follow; (2) `query_with_offline` goes in `query.rs`, not `reader.rs`; (3) the SQL change is spelled out (the hits CTE drops the `connected` term, `total` counts all eligible images, both limit paths, `not_connected` and `missing` as today); (4) `Hit.connected` is computed in Rust from `query.connected`; (5) for `Scope::Missing` and `Scope::Unreadable` every count stays as today (the existing test near `query_tests.rs:1010` counts an offline Missing image in `not_connected`); (6) the tests assert all three counts, test both limit paths, an empty `connected`, a similar folder name, an unreadable offline image, and reuse the existing fixtures |
| 2026-12-11 | Open | Cold read done and fixed; the chain review (T524–T529, one fresh agent, owner's yes) done: nothing in T524 changed. Set Open
| 2026-12-12 | Ready for review | Added offline catalog queries and seven regression tests. All seven checks OK, 4074 passed, 0 failed, 139 ignored. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 82c06dbf724c719bd3911065f34c4e4b320a207d`<br>`Tested state: files b366736423dccf3c2c433155b33ade2baf2efc97ee6071ec8fa45e580695b035`<br>`Tested state at end:`<br>`Tested state: HEAD 82c06dbf724c719bd3911065f34c4e4b320a207d`<br>`Tested state: files b366736423dccf3c2c433155b33ade2baf2efc97ee6071ec8fa45e580695b035`<br>`Tested state: unchanged during the run` |
| 2026-12-12 | Done | Review (reviewer): the diff follows points 1–4: `query` and `query_with_offline` share one snapshot and `read_hits`; the parameters of the connected disks are bound only where the SQL names them; `Missing` and `Unreadable` take the old path whole. Every test of the list is there and asserts the three counts; only the named files changed. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4074 passed, 0 failed, 139 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run` (HEAD 82c06db, files b3667364…, the same as the agent's run). Extra code review (`reviewing.md` §8.3, two crates, the second with one test line): skipped on the owner's word, 2026-12-12. No new owner decision, no leftovers. Nothing uses the query yet, so no `CHANGELOG.md` line and no hand check. T525 set Open |
