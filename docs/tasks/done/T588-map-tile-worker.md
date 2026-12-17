# T588. ADR 0028 L9: the map tile worker, fetching over WinHTTP and decoding PNG — Done

- **Why:** ADR 0028 L9, §2.5 C, §2.7, L9-Q6, L9-Q7, L9-Q8, L9-Q10, L9-Q11 (owner, 2026-12-17). A
  worker of its own fetches the tiles the maps ask for, keeps them with T587's cache, decodes them
  and follows OpenStreetMap's tile usage policy (§4.10). Nothing draws them yet (T590). Chain: T587
  → T588 (this task) → T589 → T590.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/Cargo.toml`, `Cargo.lock`,
  `crates/rawstride/src/http.rs` (new), `crates/rawstride/src/update_check.rs`,
  `crates/rawstride/src/map_tiles.rs` (new), `crates/rawstride/src/lib.rs`,
  `docs/test-inventory.md`.
- **Model:** Opus — a worker with threads, cancellation and back-off; Windows FFI moved and widened.
- **What:** (find functions by name; line numbers move) Every new public type derives `Debug`, or
  implements it by hand where it holds a closure.
  1. **The dependency** (L9-Q11, approved by the owner 2026-12-17): `png = "=0.18.1"` in
     `crates/rawstride/Cargo.toml`'s `[dependencies]`, the version already in `Cargo.lock` through
     `image` and already in `THIRD-PARTY-NOTICES.txt`; `Cargo.lock` changes only by `png` in
     `rawstride`'s list. No other crate and no new `windows-sys` feature (the header constants and
     `ERROR_WINHTTP_HEADER_NOT_FOUND` are in `Win32_Networking_WinHttp`, already on).
  2. **HTTPS in one place** (`http.rs`, `mod http` in `lib.rs` with `pub use http::{HttpRequest,
     HttpAnswer as TileHttpAnswer, HttpError}`, so the shell's tests can build a fake fetch and the
     name stays apart from `update_check::HttpAnswer`; doc comments of public items link only to
     public ones): the `winhttp` module of
     `update_check.rs` moves here and is widened:
     - `HttpClient::new(user_agent: &str) -> Result<HttpClient, HttpError>` opens one WinHTTP
       session (automatic proxy, the ten-second timeouts) kept for its life, so its connections
       are reused; `client.fetch(&HttpRequest) -> Result<HttpAnswer, HttpError>` opens a connection
       and a request on it. The `Handle` guard stays.
     - `HttpRequest { host: String, path: String, headers: Vec<(String, String)>, max_bytes: usize }`;
       `pub(crate) fn header_block(headers: &[(String, String)]) -> String` joins them as
       `Name: value` lines separated by `\r\n`, without a trailing one, on every platform.
     - `HttpAnswer { status: u16, body: Vec<u8>, cache_control, expires, etag, last_modified:
       Option<String> }`: each header read as text with `WinHttpQueryHeaders` and
       `WINHTTP_QUERY_CACHE_CONTROL`, `_EXPIRES`, `_ETAG`, `_LAST_MODIFIED` (its size asked first,
       `ERROR_INSUFFICIENT_BUFFER`, then the UTF-16 text; `ERROR_WINHTTP_HEADER_NOT_FOUND` gives
       `None`; `Expires` as text, never as `SYSTEMTIME`, since T587 parses it).
     - `HttpError { Unsupported, Network { code: u32 }, TooLarge, BadAnswer }`, the same meanings
       as today's `CheckError` variants of those names. Off Windows `HttpClient::new` returns
       `Unsupported`.
     - `update_check.rs` keeps its own public `HttpAnswer { status, body }`, `CheckError`,
       `check_with` and `start_check_with` as they are. Only its private `fetch_https(host, path)`
       becomes an adapter: an `HttpClient` with the user agent `RawStride`, its `Accept` header,
       `MAX_ANSWER_BYTES`, and the errors mapped one to one. Its behaviour, texts and tests are
       unchanged (ADR 0031 UC-Q5).
  3. **The worker's face** (`map_tiles.rs`, `mod map_tiles` with `pub use map_tiles::{MapTiles,
     TileUse, TileAnswer, TileImage, TileStatus, Fetch, MakeFetch, Clock, map_tile_folder}` in `lib.rs`, as `MapClusters`):
     - `pub fn map_tile_folder() -> Option<PathBuf>`: `%LOCALAPPDATA%\RawStride\map-tiles`, `None`
       without `LOCALAPPDATA`, as `settings_path`.
     - `MapTiles::start(source: TileSource, folder: PathBuf, limit_bytes: u64, theme: TileTheme,
       repaint: Box<dyn Fn() + Send>) -> io::Result<MapTiles>`: two fetch threads, each with its
       own `HttpClient` with the user agent `RawStride/{VERSION} (+{REPOSITORY})` from `shell.rs`
       (L9-Q10). A fetch thread whose `HttpClient::new` fails answers every fetch with that error
       (tiles `Failed`, status `Failing`).
       `start_with(…, fetch_threads: usize, make_fetch: MakeFetch, clock: Clock)` for tests, with
       the exported aliases `pub type Fetch = Box<dyn FnMut(&HttpRequest) -> Result<TileHttpAnswer,
       HttpError>>` (no `Send`: it is made and used on its own fetch thread, and the real one holds
       WinHTTP handles), `pub type MakeFetch = Arc<dyn Fn() -> Fetch + Send + Sync>` (called once
       by each fetch thread) and `pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>` (Unix
       seconds).
     - `set_theme(&mut self, theme: TileTheme)`: images are coloured by the worker with T587's
       `tile_colours` before they are answered, so the window's thread does no pixel work; a new
       theme makes every listed tile answered again in it.
     - `want(&mut self, use_: TileUse, tiles: &[TileId])`, `TileUse { MapView, Location }`: the
       latest list per use replaces the earlier one; the worker serves the union, the Location's
       tiles first, each list in its own order. A queued tile no longer in either list is not
       fetched (L9-Q6: no tile outside the lists is ever asked for).
     - `take_ready(&mut self) -> Vec<(TileId, TileAnswer)>`, `TileAnswer { Image(TileImage),
       Missing, Failed }`, `TileImage { pub rgba: Vec<u8>, pub theme: TileTheme }` of 256 × 256
       pixels, already coloured.
     - **Answered once:** a tile is answered once while it stays in a list; it is answered again
       only after it has left both lists and been listed anew, after `set_theme`, or when a newer
       image arrives (a stale tile fetched again with `200`). Calling `want` with the same lists
       every frame therefore answers nothing new.
     - `status(&self) -> TileStatus { Working, Failing, Blocked }`: `Working` at the start.
     - No `empty`: emptying the kept tiles is done by the settings page with the worker dropped
       first (T589, T590).
     - `stop(self)` ends the worker and joins its threads (for tests, and for T589's Empty, which
       calls it on a thread of its own). `Drop` only tells the threads to end and does not wait: a
       fetch in flight ends within its timeouts and its answer is dropped, so closing the program
       never waits for the network. The coordinating thread checks the stop flag before each
       `store` and `refresh` and ends without writing.
     - `MapTiles` implements `Debug` by hand (it holds closures and channels).
  4. **The threads:** one coordinating thread owns the `TileCache`, the lists, the queue, the
     back-off state and the repaint callback (only it calls `repaint`, once per batch of answers);
     it reads and decodes kept tiles. The fetch threads only fetch and decode, taking jobs from it
     and sending results back over channels; no `Mutex` around the cache. The coordinating thread
     waits on its channel with a timeout of one second and then reads the clock, so a retry after
     back-off needs no new `want`. **Without a working cache nothing is fetched** (the policy's
     caching): when `TileCache::open` fails (for example no rights on the folder), or a `store`
     fails (a full disk), it is written once with `eprintln!`, the image of that `store` is still
     answered, and from then on no new request is made: kept tiles are still answered, others are
     `Failed`, and `status()` is `Failing` until the worker is started again.
  5. **One tile** (L9-Q7, §4.10's policy):
     - kept and fresh: decoded and answered; no request;
     - kept and not fresh: decoded and answered at once, then a conditional request with
       `If-None-Match` (its ETag) and `If-Modified-Since` (its Last-Modified) where kept; `304`
       calls `TileCache::refresh`; `200` stores and answers the new image; a failure sends no
       second answer but counts as a failure for item 7;
     - not kept: a plain request; `200` is decoded, stored and answered (a store that fails: item
       4);
     - a `200` whose body does not decode (a captive portal's page, an error page) is neither
       stored nor answered: `Failed`, a failure for item 7; a kept stale tile stays as it was;
     - `404`: `Missing`, not a failure; another status, an `HttpError` or a body over
       1,048,576 bytes (checked by the worker itself as well as by `max_bytes`): `Failed`;
     - a kept tile that does not decode is removed with `TileCache::remove` and fetched as not kept.
     A request holds only those headers: never `Cache-Control` or `Pragma` (no no-cache headers).
  6. **Decoding** with `png`: a `Decoder` over a `Cursor` of the bytes, with
     `Transformations::normalize_to_color8()` (palette expanded, 16 bits stripped), then own code
     turning `Grayscale`, `GrayscaleAlpha` and `Rgb` from `output_color_type()` into RGBA
     (alpha 255 where there is none); an image that is not 256 × 256 does not decode.
  7. **Back-off** (L9-Q8): a tile that failed is not asked for again within 60 s of the clock;
     after `403`, `418` or `429` nothing is fetched for 600 s and `status()` is `Blocked` until a
     later fetch succeeds; after any other failure it is `Failing` until a fetch succeeds (`200` or
     `304`). Kept tiles are still answered while fetching waits.
- **Tests to add** (with the fake fetch and clock, one fetch thread unless the test is about two;
  a fake fetch that waits on a channel where a test needs order or a fetch held in flight):
  - `http.rs`: `header_block` of two headers; of none (empty). The update check's tests unchanged
    and passing.
  - `map_tiles.rs`: a fresh kept tile is answered with no fetch; a stale one is answered, then
    fetched with `If-None-Match` and `If-Modified-Since`, and a `304` makes it fresh; `200` stores
    and answers; `404` is `Missing` and `status()` stays `Working`; `500` is `Failed` and
    `Failing`, and the tile is not fetched again before 60 s of the fake clock but is after, with no
    new `want`; `429` is `Blocked`, nothing is fetched for 600 s, then a fetch is made and its
    success gives `Working`; a stale tile whose conditional request fails gives no second answer; a
    body of 1,048,577 bytes is `Failed`; a `200` with an HTML body is `Failed` and not stored; a
    kept file that is not a PNG is removed and fetched; `want` with the same list twice answers
    once, and after `set_theme(Light)` again, coloured (the first pixel differs from the `Dark`
    one); a `want` replacing a queued list leaves the dropped tiles unfetched; the Location's tiles
    are fetched before the Map view's; the request's headers hold neither `Cache-Control` nor
    `Pragma`; a store that fails (a plain file in the place of the tile's `<z>` folder) still
    answers the image, and the next tile not kept is `Failed` without a fetch; a folder where the
    cache cannot open gives no fetch at all; a failing `make_fetch` client gives `Failed` and
    `Failing`; two fetch threads fetch two held tiles at once; `stop` joins the threads and a fetch
    answered after the stop is not stored; a drop while a fetch is held returns at once.
  - Decoding: an RGB, an RGBA, a palette, a grey and a 16-bit PNG made in the test with
    `png::Encoder` give 256 × 256 × 4 bytes with the right first pixel; a 128 × 128 PNG does not
    decode.
- **Not in this task:** the setting (T589); the drawing, the textures and the theme (T590).
- **Rules:** `docs/tasks/README.md`. The only new dependency is `png` (point 1). No test reaches the
  network: every worker test uses the fake fetch. `docs/test-inventory.md` has very long lines:
  change its row by a script, not by hand.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Blocked | Added (ADR 0028 L9); waits for T587 |
| 2026-12-17 | Blocked | Cold read: the update check keeps its own `HttpAnswer` and signatures, only its private fetch adapted; `HttpError`'s variants; `HttpClient` keeping one session per fetch thread, so connections are reused; `header_block` and how text headers are read; `lib.rs`'s exports and `Debug`; `png`'s `normalize_to_color8` and own RGBA conversion, 16-bit included; one coordinating thread owning the cache and the repaint, no `Mutex`; a tile answered once while listed, `forget`; retries woken by a one-second wait; `status()` after a block and at the start; `404` not a failure; a failed conditional request gives no second answer; no `empty` (T589 empties with the worker dropped); a cache that does not open; 1 MiB exactly; `stop` joins and `Drop` does not wait; one fetch thread and held fetches in the tests |
| 2026-12-17 | Blocked | Chain review: the HTTP types exported (as `TileHttpAnswer`) with the aliases `Fetch`, `MakeFetch` and `Clock`, so the shell's tests can fake the fetch and clippy's `type_complexity` is avoided; the inner fetch without `Send`; a failing `HttpClient`; the worker colours tiles (`set_theme` in place of `forget`, T587's `tile_colours`); without a working cache nothing is fetched (the policy's caching); a `200` that does not decode; `Blocked` until a success; no store after a stop; `stop` used by T589's Empty |
| 2026-12-17 | Open | T587 Done; cold read and chain review noted |
| 2026-12-17 | Ready for review | `http.rs` (the WinHTTP module moved from `update_check.rs` and widened: `HttpClient` with one session, `HttpRequest`, `HttpAnswer` with the four cache headers read as text, `HttpError`, `header_block`); `update_check.rs`'s private `fetch_https` an adapter, its tests unchanged; `map_tiles.rs` (`MapTiles` with one coordinating thread and N fetch threads, one job channel each; back-off, block, no fetch without a working cache, `stop` and `Drop`; PNG decoding with `png`); `png = "=0.18.1"`; 25 new tests (2 + 23), inventory 2755 / 4631. Decisions of mine: a `404` for a stale kept tile answers `Missing`; a failure while `Blocked` keeps `Blocked`; a `refresh` that fails counts as a failing store (item 4); on a new theme `Missing` and `Failed` are answered again too. `check.ps1`: fmt, personal data, commit message hooks, cargo audit, cargo test, clippy, cargo doc all OK; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 62474e10534109c1fcf759b0adcb27f4cdd91ddd, files b53e6f1e845770e3f4503f5e78adb6efdfbc8fd6ce132cb6e95f755b15dd5505 |
| 2026-12-17 | Open | Review: sent back by the owner. `check.ps1` all OK (4631 passed, 145 ignored, no clippy warnings), the diff within the named files, points 1–7 and all 25 tests done. **Left:** after `403`, `418` or `429`, a fetch already in flight on the other fetch thread that succeeds sets `status()` to `Working` while nothing is fetched until the block ends (`succeeded`). Keep `Blocked` until the block's 600 s have passed and a fetch made after them succeeds; add a test with two fetch threads: one held, the other answered `429`, then the held one answered `200`, and `status()` stays `Blocked`. Noted, not to change: a failed tile that leaves both lists and is listed again within 60 s gets no answer until its retry; the `stop` test answers only after the coordinating thread has ended, so it does not reach the stop check before `store`; the update check now also reads four headers, and an unexpected error there fails the check |
| 2026-12-17 | Ready for review | The review's point done: each fetch in flight keeps the time it was sent (`in_flight` a map), and `succeeded` ends `Blocked` only for a fetch sent at or after `blocked_until`, so a fetch already in flight when the block began no longer sets `Working`. New test `a_fetch_in_flight_when_a_block_begins_does_not_end_it` (two fetch threads, one held, the other `429`, the held one `200`, `status()` stays `Blocked` and nothing more is fetched); it fails with the old rule. 26 tests (2 + 24); inventory 2756 / 4632. `check.ps1`: fmt, personal data, commit message hooks, cargo audit, cargo test, clippy, cargo doc all OK; 4632 passed, 145 ignored; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 62474e10534109c1fcf759b0adcb27f4cdd91ddd, files 66846b85107201959fb010bf26deef3a9c8807d52ac142f27cb6312c0eb79b60 |
| 2026-12-17 | Done | Review: the block's fix is right (`succeeded` keeps `Blocked` for a fetch sent before `blocked_until`) and its test covers it. Reviewer's `check.ps1` all OK: 4632 passed, 145 ignored, no clippy warnings; same files hash as the agent's run. Leftovers: the three items noted in the first review are theoretical and stay in this log; no known limit, no change log line (nothing a user sees until T590). T589 Open |
