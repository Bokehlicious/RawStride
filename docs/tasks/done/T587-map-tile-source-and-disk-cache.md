# T587. ADR 0028 L9: the tile source and the disk cache of map tiles — Done

- **Why:** ADR 0028 L9, §2.5 C, §2.6 (the tile cache and its limit in the plain part), L9-Q1,
  L9-Q7 (owner, 2026-12-17). The plain part of source C: where a tile is fetched from, and how
  fetched tiles are kept on disk within a limit, as OpenStreetMap's tile usage policy asks (§4.10).
  Nothing fetches yet (T588). Chain: T587 (this task) → T588 → T589 → T590.
- **Crates:** `rawstride-map`. **Files:** `crates/rawstride-map/src/tile_source.rs` (new),
  `crates/rawstride-map/src/tile_cache.rs` (new), `crates/rawstride-map/src/tile_colours.rs`
  (new), `crates/rawstride-map/src/lib.rs`,
  `crates/rawstride-map/src/tests.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one plain crate, std only, every type, rule and test named.
- **What:** Every new public type derives `Debug` (the workspace lints). Paths are built with
  `Path::join`; the `\` below only shows the layout.
  1. **The tile source** (`tile_source.rs`, L9-Q1): `pub struct TileSource` with private fields
     `template: String`, `attribution: String`, `max_zoom: u8`, and the getters `template()`,
     `attribution()` and `max_zoom()`; `Clone`, `PartialEq`, `Eq` derived.
     - `TileSource::openstreetmap()`: `https://tile.openstreetmap.org/{z}/{x}/{y}.png`,
       `© OpenStreetMap contributors`, 19.
     - `TileSource::parse(template: &str, attribution: &str, max_zoom: u8) -> Option<Self>`: the
       template is ASCII; starts with `https://`; after it, a host of at least one character up to
       the first `/`, holding no `{` or `}`; the rest holds `{z}`, `{x}` and `{y}` exactly once
       each and no other `{` or `}`; no space or control character; `max_zoom` 0–22. Otherwise
       `None`. The attribution is any text.
     - `host(&self) -> &str` and `path(&self, tile: TileId) -> String` (the part from the `/` after
       the host, the three placeholders filled in decimal).
     - `cache_key(&self) -> String`: FNV-1a 64 (offset `0xcbf29ce484222325`, prime
       `0x100000001b3`) of the template's bytes as 16 lower-case hex digits, own code, so each
       address keeps its tiles apart. The default's key is `5eadd9700772b9dc`.
  2. **The kept answer's headers** (`tile_cache.rs`): `pub struct CacheHeaders { pub cache_control,
     pub expires, pub etag, pub last_modified: Option<String> }` (`Default` derived) and
     `pub fn fresh_until(headers: &CacheHeaders, now: u64) -> u64` (Unix seconds):
     - Cache-Control is split on `,`, each directive trimmed and compared without regard to case;
       `no-cache` or `no-store` anywhere gives `now`, whatever else it holds;
     - else `max-age=N`, N decimal digits without quotes, gives `now.saturating_add(N)`; an N that
       does not parse is as if `max-age` were absent;
     - else an `Expires` in the IMF-fixdate form (`Sun, 06 Nov 1994 08:49:37 GMT`, own parser: the
       weekday is checked only as one of the seven names; day 1–31 within the month's length, leap
       years counted; hour 0–23, minute and second 0–59; any other form ignored) gives that time;
     - else `now + 7 days`.
     A result before `now` gives `now`. A tile is fresh while `now < fresh_until`, so `max-age=0`
     is stale at once; it is still kept and shown (L9-Q7).
  3. **The cache** (`tile_cache.rs`): `TileCache::open(folder: &Path, source: &TileSource,
     limit_bytes: u64) -> io::Result<Self>`, kept under `folder\<cache_key>\`, created when missing.
     - **The files:** each tile is `<z>\<x>\<y>.png` (the bytes as fetched) and `<z>\<x>\<y>.txt`
       with the line `fresh_until = <u64>` and, when known, `etag = <text>` and
       `last_modified = <text>`; a value is the text after the first ` = `, kept exactly (an ETag's
       quotes included); a missing `etag` or `last_modified` line is `None`; unknown lines are
       ignored. When the tile was last used is the `.txt`'s modified time (no line of its own), so
       `open` needs no file read. A `.txt` without a `fresh_until` that parses, or a tile with one
       of its two files missing, is not kept: its files are removed when met.
     - **Writing:** a file is written to `<name>.<process id>.tmp` in the same folder and renamed
       over the old one, the `.png` before the `.txt`. On any error `store` and `refresh` remove
       their `.tmp` and, for `store`, both of the tile's files (each removal best effort), drop the
       tile from memory, and return the error; so a tile is never left half written or with an old
       `.txt`. `open` removes `.tmp` files older than one hour (another RawStride may be writing a
       younger one) and counts none.
     - **`open`** lists the folder once (names, the `.png`'s length and the `.txt`'s modified time
       from the directory entries, no file opened) and keeps each tile's size and time of use, and
       the total. Only this address's folder is listed and limited; another address's tiles stay
       until `empty_all` (a changed address is rare, L9-Q1).
     - **Two RawStride programs** may use the folder at once: neither breaks the other; each one's
       limit counts only the tiles it knows, so the total can then exceed the limit for a while.
     - **`get(&mut self, tile, now) -> Option<KeptTile>`**, `KeptTile { pub bytes: Vec<u8>, pub
       fresh: bool, pub etag: Option<String>, pub last_modified: Option<String> }`: reads both
       files, also for a tile not in memory (another program may have stored it; it is then added);
       a tile that does not read is removed and gives `None`. The first `get` of a tile after `open`
       sets its `.txt`'s modified time to `now` (`File::set_modified`); later ones update it in
       memory only. A failure of that is ignored (the tile is still given), as it only weakens the
       order of removal.
     - **`store(&mut self, tile, bytes: &[u8], headers: &CacheHeaders, now) -> io::Result<()>`**:
       writes both files, the `.txt` with the modified time `now`; a tile stored over an old one
       replaces its size in the total; then removes the tiles used longest ago (ties: the smaller
       `TileId`) until the total is within the limit, never the tile just stored (a single tile
       larger than the limit stays). Emptied `<z>` and `<x>` folders are left.
     - **`refresh(&mut self, tile, headers, now) -> io::Result<()>`** (after a `304`): a new
       `fresh_until`, used at `now`, the ETag and Last-Modified replaced when the headers have
       them; a tile not kept is `Ok` and does nothing.
     - **`remove(&mut self, tile) -> io::Result<()>`** (a kept tile that does not decode, T588); a
       tile not kept is `Ok`.
     - **`TileCache::empty_all(folder: &Path) -> io::Result<()>`** (an associated function):
       removes everything under `folder` (every address's tiles) and leaves `folder` itself; a
       missing `folder` is `Ok`. It is called only with the tile worker stopped (T589, T590), and a
       new worker opens the cache anew.
     No `set_limit`: a changed limit starts a new worker (T590). Every file error is returned (except
     `get`'s time of use above), never a panic. A tile is never removed because it is old, only by
     the limit, `remove` or `empty_all` (L9-Q7: an old tile is shown while it is fetched again).
  4. **The theme's colours** (L9-Q4), in a new `tile_colours.rs`, so the worker colours tiles off
     the window's thread (T588): `pub enum TileTheme { Dark, Light }` (`Debug`, `Clone`, `Copy`,
     `PartialEq`, `Eq`, `Hash`) and `pub fn tile_colours(rgba: &mut [u8], theme: TileTheme)`, which
     changes each pixel in place through HSL, keeping its hue and alpha:
     - `Dark`: lightness `L' = 0.12 + 0.70 × (1 − L)` (inverted into 0.12–0.82: light land dark,
       dark text light), saturation `S' = 0.45 × S`;
     - `Light`: lightness unchanged, saturation `S' = 0.75 × S`.
     A slice whose length is not a multiple of four changes nothing. (The inverted tile's water is
     lighter than its land, unlike the built-in dark map; the owner judges the look in the hand
     check.)
  5. **Exported** from `lib.rs`: `TileSource`, `CacheHeaders`, `fresh_until`, `TileCache`,
     `KeptTile`, `TileTheme`, `tile_colours`.
- **Tests to add** (`tests.rs`; a helper `temp_dir(name)` as `crates/rawstride-imagecheck/src/tests.rs`
  has, one folder per test named by the process id and the test, removed at the test's end):
  - `TileSource`: the default's host and path for z 15, x 17 600, y 9 500; `parse` refusing `http://`,
    no host, `https://{z}.a/{x}/{y}`, `{z}` twice, `{y}` missing, `{s}`, a space, a non-ASCII
    character, `max_zoom` 23; `cache_key` of the default is `5eadd9700772b9dc` and of `https://a/{z}/{x}/{y}`
    another key; the template `a` alone is not a source, but FNV-1a 64 of `a` is
    `af63dc4c8601ec8c` (tested on the hashing function).
  - `fresh_until`: `max-age=86400`; `Max-Age=86400, public`; `max-age="5"` (as absent: 7 days);
    `Expires` in the IMF-fixdate form; both, `max-age` winning; neither, 7 days; `no-cache`,
    `no-store`, `max-age=0`, `max-age=600, no-cache` (all `now`); an `Expires` before `now`; an
    `Expires` of 30 Feb or in another date form (7 days); `max-age` of `u64::MAX` (saturates).
  - The cache, each step with its own `now`: stored and got again after a new `open`, fresh and then
    stale by the clock; `refresh` making it fresh with a new ETag kept with its quotes; a limit of
    three tiles' bytes removing the one used longest ago, not the one just stored; a tile larger
    than the limit kept alone; storing over a tile keeping the total right; the time of use read
    back from the `.txt`'s modified time after a new `open`; a `.png` without its `.txt`, and a
    `.txt` without `fresh_until`, not kept and removed; a `.tmp` set two hours old removed by `open`
    and a fresh one left; a tile stored by a second `TileCache` on the same folder found by the
    first's `get`; `remove`; `empty_all` removing two addresses' folders and leaving `folder`;
    `empty_all` of a missing folder; `store` where a plain file stands in the place of the tile's
    `<z>` folder returning an error without a panic; `store` over a kept tile whose `.txt` cannot be
    written (a folder standing in the `.txt`'s place) leaving neither of the tile's files nor a
    `.tmp`.
  - `tile_colours`: black, white, a blue and a green pixel in both themes against hand-worked
    values, each channel within ±1, alpha unchanged; a slice of length 5 unchanged.
- **Not in this task:** fetching and decoding (T588); the setting (T589); drawing (T590).
- **Rules:** `docs/tasks/README.md`. No new dependencies: `rawstride-map` stays without any.
  `docs/test-inventory.md` has very long lines: change its row by a script, not by hand.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Blocked | Added (ADR 0028 L9) |
| 2026-12-17 | Blocked | Cold read: `Debug` on every public type; `TileSource`'s fields private with getters, `parse`'s types and its rules on the host and other braces; the FNV-1a values given (the default's key and `a`); `fresh_until`'s directive parsing, `no-cache` winning, saturation, the strict date; `fresh` as `now < fresh_until`; the `.txt` format and the `.tmp` files; return types of `remove`, `set_limit` and `refresh`; `get`'s `used` write may fail silently; `store` and `refresh` set `used`; the order of removal with ties; a tile above the limit; the limit per address; `empty_all` as an associated function; `open` without `now`; the temp-folder helper |
| 2026-12-17 | Blocked | Chain review: the time of use is the `.txt`'s modified time, so `open` only lists the folder; `.tmp` names with the process id, only old ones removed; two programs on one folder tolerated, `get` reading a tile not in memory; a failed `store` or `refresh` cleans up after itself; no `set_limit` (a changed limit starts a new worker); `TileTheme` and `tile_colours` moved here from T590, so the worker colours tiles off the window's thread |
| 2026-12-17 | Open | Cold read and chain review noted; the first task of the chain |
| 2026-12-17 | Ready for review | Implemented the tile source, disk cache and tile colours with 17 tests. `tools/check.ps1` passed. Mode: ordinary; PW_TESTDATA: set; Tested state at start:; Tested state: HEAD 04904c27019afd86e34aef05e42d2fec9422cf87; Tested state: files eea04cf5fc7e8767ffe184531b85735f973d54478c2597b263b2b62c17b885b9; Tested state at end:; Tested state: HEAD 04904c27019afd86e34aef05e42d2fec9422cf87; Tested state: files eea04cf5fc7e8767ffe184531b85735f973d54478c2597b263b2b62c17b885b9; Tested state: unchanged during the run |
| 2026-12-17 | Done | Review: the diff holds only the named files; every point of What and every test of Tests to add is there; no panic path in non-test code, no dependency. Added beyond the text: a lock file `tiles.lock` in the address's folder (`File::lock`), held by `get`, `store`, `refresh`, `remove` and `open`'s cleanup, so a reader never sees a new `.png` with an old `.txt` while another program writes (tested with two caches on one folder in two threads); accepted, as it is how "neither breaks the other" is met. The run added 19 tests, not 17: `docs/test-inventory.md`'s row corrected from 56 to 58 by the reviewer, and its total to 4606 passed, 145 ignored (T587 added to the list). The reviewer's `.\tools\check.ps1`: all OK (Mode: ordinary; PW_TESTDATA: set; HEAD 04904c2, files eea04cf5…, unchanged during the run), clippy without warnings. Left, theoretical (kept here): an error while `open` removes an orphan or an old `.tmp` makes `open` fail as a whole; a removal that fails during the limit's trimming leaves that tile's files on disk uncounted until the next `open`; a failed `refresh` drops the tile from memory but keeps its old pair on disk (counted again at its next `get`). No CHANGELOG line: nothing a user sees until T590. T588 set Open |
