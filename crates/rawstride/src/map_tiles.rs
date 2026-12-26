//! The map tile worker (ADR 0028 L9, §2.5 C, §2.7): fetches the tiles the maps ask for, keeps
//! them in the disk cache, decodes and colours them, and follows the tile usage policy (§4.10):
//! kept tiles are used while fresh, stale ones are asked for again with a conditional request,
//! nothing outside the asked lists is fetched, and failures and blocks back off.
//!
//! One coordinating thread owns the cache, the lists, the queue, the back-off and the repaint
//! callback; the fetch threads only fetch and decode, taking jobs from it over channels.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io::{self, Cursor};
use std::mem;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::SeqCst};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rawstride_map::{CacheHeaders, TileCache, TileId, TileSource, TileTheme, tile_colours};

use crate::http::{HttpAnswer, HttpClient, HttpError, HttpRequest};
use crate::shell::{REPOSITORY, VERSION};

/// The width and height of a tile in pixels.
const TILE_PIXELS: u32 = 256;
/// The largest tile body accepted (1 MiB).
const MAX_TILE_BYTES: usize = 1_048_576;
/// A tile that failed is not asked for again within this many seconds (L9-Q8).
const RETRY_AFTER: u64 = 60;
/// After `403`, `418` or `429` nothing is fetched for this many seconds (L9-Q8).
const BLOCKED_FOR: u64 = 600;
/// The fetch threads of [`MapTiles::start`].
const FETCH_THREADS: usize = 2;
/// The coordinating thread wakes at least this often, so a retry needs no new request.
const WAKE: Duration = Duration::from_secs(1);

/// One fetch: a request in, an answer or an error out. It is made and used on its own fetch
/// thread, so it needs no `Send`.
pub type Fetch = Box<dyn FnMut(&HttpRequest) -> Result<HttpAnswer, HttpError>>;
/// Makes the [`Fetch`] of one fetch thread; each fetch thread calls it once.
pub type MakeFetch = Arc<dyn Fn() -> Fetch + Send + Sync>;
/// The current time in Unix seconds.
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// Which map asks for tiles. The Match GPX Track window's are served first, then the Location
/// section's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileUse {
    MatchGpx,
    MapView,
    Location,
}

/// A decoded tile of 256 × 256 RGBA pixels, already coloured for `theme`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileImage {
    pub rgba: Vec<u8>,
    pub theme: TileTheme,
}

/// What the worker answers for one tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TileAnswer {
    Image(TileImage),
    /// The server has no such tile (`404`).
    Missing,
    /// The tile could not be fetched or decoded.
    Failed,
}

/// How fetching goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileStatus {
    Working,
    /// A fetch failed, or the cache cannot be used, so nothing new is fetched.
    Failing,
    /// The server refused with `403`, `418` or `429`.
    Blocked,
}

impl TileStatus {
    fn code(self) -> u8 {
        match self {
            TileStatus::Working => 0,
            TileStatus::Failing => 1,
            TileStatus::Blocked => 2,
        }
    }

    fn from_code(code: u8) -> TileStatus {
        match code {
            1 => TileStatus::Failing,
            2 => TileStatus::Blocked,
            _ => TileStatus::Working,
        }
    }
}

/// `%LOCALAPPDATA%\RawStride\map-tiles`; `None` without `LOCALAPPDATA` (or when it is empty).
pub fn map_tile_folder() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|data| !data.is_empty())
        .map(|data| PathBuf::from(data).join("RawStride").join("map-tiles"))
}

enum Message {
    Want(TileUse, Vec<TileId>),
    Theme(TileTheme),
    Fetched(Fetched),
    Stop,
}

struct Fetched {
    thread: usize,
    tile: TileId,
    result: Result<HttpAnswer, HttpError>,
    /// The decoded, uncoloured pixels of a `200` body that decodes.
    image: Option<Vec<u8>>,
}

struct Job {
    tile: TileId,
    request: HttpRequest,
}

/// The map tile worker. Dropping it tells its threads to end without waiting for them.
pub struct MapTiles {
    orders: Sender<Message>,
    answers: Receiver<(TileId, TileAnswer)>,
    status: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl fmt::Debug for MapTiles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MapTiles")
            .field("status", &self.status())
            .field("threads", &self.threads.len())
            .finish_non_exhaustive()
    }
}

impl MapTiles {
    /// Starts the worker with two fetch threads over HTTPS, each with its own client and the user
    /// agent `RawStride/<version> (+<repository>)` (L9-Q10). `repaint` is called once per batch
    /// of answers.
    pub fn start(
        source: TileSource,
        folder: PathBuf,
        limit_bytes: u64,
        theme: TileTheme,
        repaint: Box<dyn Fn() + Send>,
    ) -> io::Result<MapTiles> {
        let agent = format!("RawStride/{VERSION} (+{REPOSITORY})");
        let make_fetch: MakeFetch = Arc::new(move || -> Fetch {
            match HttpClient::new(&agent) {
                Ok(client) => Box::new(move |request: &HttpRequest| client.fetch(request)),
                Err(error) => Box::new(move |_: &HttpRequest| Err(error)),
            }
        });
        let clock: Clock = Arc::new(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|since| since.as_secs())
                .unwrap_or(0)
        });
        MapTiles::start_with(
            source,
            folder,
            limit_bytes,
            theme,
            repaint,
            FETCH_THREADS,
            make_fetch,
            clock,
        )
    }

    /// [`MapTiles::start`] with the number of fetch threads, their fetch and the clock given.
    #[allow(clippy::too_many_arguments)] // start's five, and the three parts tests replace
    pub fn start_with(
        source: TileSource,
        folder: PathBuf,
        limit_bytes: u64,
        theme: TileTheme,
        repaint: Box<dyn Fn() + Send>,
        fetch_threads: usize,
        make_fetch: MakeFetch,
        clock: Clock,
    ) -> io::Result<MapTiles> {
        let stop = Arc::new(AtomicBool::new(false));
        let status = Arc::new(AtomicU8::new(TileStatus::Working.code()));
        let (orders, messages) = mpsc::channel();
        let (answer_sender, answers) = mpsc::channel();
        let mut threads = Vec::new();
        let mut jobs = Vec::new();
        for index in 0..fetch_threads {
            let (job_sender, job_receiver) = mpsc::channel();
            let results = orders.clone();
            let make_fetch = make_fetch.clone();
            let stop = stop.clone();
            let thread = thread::Builder::new()
                .name(format!("map-tiles-fetch-{index}"))
                .spawn(move || fetch_thread(index, job_receiver, results, make_fetch, stop))?;
            threads.push(thread);
            jobs.push(job_sender);
        }
        let coordinator = Coordinator {
            source,
            cache: None,
            no_fetch: false,
            theme,
            lists: Default::default(),
            listed: Vec::new(),
            tiles: HashMap::new(),
            in_flight: HashMap::new(),
            idle: (0..jobs.len()).rev().collect(),
            jobs,
            failed_at: HashMap::new(),
            blocked_until: 0,
            status: status.clone(),
            answers: answer_sender,
            answered: false,
            repaint,
            clock,
            stop: stop.clone(),
        };
        let thread = thread::Builder::new()
            .name("map-tiles".into())
            .spawn(move || coordinator.run(messages, folder, limit_bytes))?;
        threads.push(thread);
        Ok(MapTiles {
            orders,
            answers,
            status,
            stop,
            threads,
        })
    }

    /// Colours every answer from now on for `theme`; every listed tile is answered again in it.
    pub fn set_theme(&mut self, theme: TileTheme) {
        let _ = self.orders.send(Message::Theme(theme));
    }

    /// Replaces the list of tiles of `use_`. The worker serves all the lists, in the order of
    /// [`TileUse`], each list in its own order; a tile in none of them is never fetched. A tile is
    /// answered once while it stays listed, so the same lists can be given every frame.
    pub fn want(&mut self, use_: TileUse, tiles: &[TileId]) {
        let _ = self.orders.send(Message::Want(use_, tiles.to_vec()));
    }

    /// The answers that arrived since the last call.
    pub fn take_ready(&mut self) -> Vec<(TileId, TileAnswer)> {
        self.answers.try_iter().collect()
    }

    pub fn status(&self) -> TileStatus {
        TileStatus::from_code(self.status.load(SeqCst))
    }

    /// Ends the worker and waits for its threads; a fetch in flight ends within its timeouts and
    /// its answer is dropped.
    pub fn stop(mut self) {
        self.end();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }

    fn end(&self) {
        self.stop.store(true, SeqCst);
        let _ = self.orders.send(Message::Stop);
    }
}

impl Drop for MapTiles {
    fn drop(&mut self) {
        self.end();
    }
}

fn fetch_thread(
    index: usize,
    jobs: Receiver<Job>,
    results: Sender<Message>,
    make_fetch: MakeFetch,
    stop: Arc<AtomicBool>,
) {
    let mut fetch = make_fetch();
    while let Ok(job) = jobs.recv() {
        if stop.load(SeqCst) {
            return;
        }
        let result = fetch(&job.request);
        let image = match &result {
            Ok(answer) if answer.status == 200 && answer.body.len() <= MAX_TILE_BYTES => {
                decode(&answer.body)
            }
            _ => None,
        };
        let fetched = Fetched {
            thread: index,
            tile: job.tile,
            result,
            image,
        };
        if results.send(Message::Fetched(fetched)).is_err() {
            return;
        }
    }
}

/// What was answered for a listed tile, kept so a new theme can answer it again.
enum Shown {
    /// The uncoloured pixels.
    Image(Vec<u8>),
    Missing,
    Failed,
}

/// What a listed tile still needs from the network.
#[derive(Clone)]
enum Need {
    Nothing,
    Plain,
    Conditional {
        etag: Option<String>,
        last_modified: Option<String>,
    },
}

struct Tile {
    shown: Option<Shown>,
    need: Need,
}

struct Coordinator {
    source: TileSource,
    cache: Option<TileCache>,
    /// Set when the cache did not open or a write failed: nothing new is fetched.
    no_fetch: bool,
    theme: TileTheme,
    /// The Match GPX Track window's list, the Location's, then the Map view's.
    lists: [Vec<TileId>; 3],
    /// The union of the lists in serving order.
    listed: Vec<TileId>,
    /// The listed tiles already looked up in the cache.
    tiles: HashMap<TileId, Tile>,
    /// The tiles being fetched, with the time each request was sent.
    in_flight: HashMap<TileId, u64>,
    idle: Vec<usize>,
    jobs: Vec<Sender<Job>>,
    failed_at: HashMap<TileId, u64>,
    blocked_until: u64,
    status: Arc<AtomicU8>,
    answers: Sender<(TileId, TileAnswer)>,
    /// Whether this round answered something, so `repaint` is called once.
    answered: bool,
    repaint: Box<dyn Fn() + Send>,
    clock: Clock,
    stop: Arc<AtomicBool>,
}

impl Coordinator {
    fn run(mut self, messages: Receiver<Message>, folder: PathBuf, limit_bytes: u64) {
        match TileCache::open(&folder, &self.source, limit_bytes) {
            Ok(cache) => self.cache = Some(cache),
            Err(error) => self.cache_broken(&error),
        }
        loop {
            let first = match messages.recv_timeout(WAKE) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            let now = (self.clock)();
            for message in first.into_iter().chain(messages.try_iter()) {
                if self.stopped() {
                    return;
                }
                match message {
                    Message::Want(use_, tiles) => self.want(use_, tiles),
                    Message::Theme(theme) => self.set_theme(theme),
                    Message::Fetched(fetched) => self.fetched(fetched, now),
                    Message::Stop => return,
                }
            }
            if self.stopped() {
                return;
            }
            self.work(now);
            if mem::take(&mut self.answered) {
                (self.repaint)();
            }
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(SeqCst)
    }

    fn want(&mut self, use_: TileUse, tiles: Vec<TileId>) {
        let index = match use_ {
            TileUse::MatchGpx => 0,
            TileUse::Location => 1,
            TileUse::MapView => 2,
        };
        if let Some(list) = self.lists.get_mut(index) {
            *list = tiles;
        }
        let mut seen = HashSet::new();
        self.listed = self
            .lists
            .iter()
            .flatten()
            .copied()
            .filter(|tile| seen.insert(*tile))
            .collect();
        self.tiles.retain(|tile, _| seen.contains(tile));
    }

    fn set_theme(&mut self, theme: TileTheme) {
        if theme == self.theme {
            return;
        }
        self.theme = theme;
        for tile in self.listed.clone() {
            let answer = match self.tiles.get(&tile).and_then(|state| state.shown.as_ref()) {
                Some(shown) => self.answer_for(shown),
                None => continue,
            };
            self.send(tile, answer);
        }
    }

    fn answer_for(&self, shown: &Shown) -> TileAnswer {
        match shown {
            Shown::Image(rgba) => {
                let mut rgba = rgba.clone();
                tile_colours(&mut rgba, self.theme);
                TileAnswer::Image(TileImage {
                    rgba,
                    theme: self.theme,
                })
            }
            Shown::Missing => TileAnswer::Missing,
            Shown::Failed => TileAnswer::Failed,
        }
    }

    fn send(&mut self, tile: TileId, answer: TileAnswer) {
        let _ = self.answers.send((tile, answer));
        self.answered = true;
    }

    /// Answers `shown` for a listed tile and remembers it.
    fn show(&mut self, tile: TileId, shown: Shown) {
        let answer = self.answer_for(&shown);
        if let Some(state) = self.tiles.get_mut(&tile) {
            state.shown = Some(shown);
            self.send(tile, answer);
        }
    }

    fn set_status(&self, status: TileStatus) {
        let status = if self.no_fetch {
            TileStatus::Failing
        } else {
            status
        };
        self.status.store(status.code(), SeqCst);
    }

    fn cache_broken(&mut self, error: &io::Error) {
        if !self.no_fetch {
            eprintln!(
                "Map tiles: the tile cache cannot be used, so no new tiles are fetched: {error}"
            );
        }
        self.no_fetch = true;
        self.set_status(TileStatus::Failing);
    }

    /// Reads a newly listed tile from the cache and answers it when it is kept.
    fn look_up(&mut self, tile: TileId, now: u64) {
        let kept = self.cache.as_mut().and_then(|cache| cache.get(tile, now));
        self.tiles.insert(
            tile,
            Tile {
                shown: None,
                need: Need::Plain,
            },
        );
        let Some(kept) = kept else {
            return;
        };
        let Some(rgba) = decode(&kept.bytes) else {
            if let Some(cache) = self.cache.as_mut() {
                let _ = cache.remove(tile);
            }
            return;
        };
        self.show(tile, Shown::Image(rgba));
        if let Some(state) = self.tiles.get_mut(&tile) {
            state.need = if kept.fresh {
                Need::Nothing
            } else {
                Need::Conditional {
                    etag: kept.etag,
                    last_modified: kept.last_modified,
                }
            };
        }
    }

    fn work(&mut self, now: u64) {
        let listed = self.listed.clone();
        for tile in &listed {
            if !self.tiles.contains_key(tile) {
                self.look_up(*tile, now);
            }
        }
        let waiting = now < self.blocked_until;
        for tile in listed {
            let Some(state) = self.tiles.get(&tile) else {
                continue;
            };
            if matches!(state.need, Need::Nothing) || self.in_flight.contains_key(&tile) {
                continue;
            }
            if self.no_fetch {
                let unanswered = state.shown.is_none();
                if let Some(state) = self.tiles.get_mut(&tile) {
                    state.need = Need::Nothing;
                }
                if unanswered {
                    self.show(tile, Shown::Failed);
                }
                continue;
            }
            if waiting
                || self
                    .failed_at
                    .get(&tile)
                    .is_some_and(|at| now < at.saturating_add(RETRY_AFTER))
            {
                continue;
            }
            let request = self.request(tile, &state.need);
            let Some(thread) = self.idle.pop() else {
                break;
            };
            let sent = self
                .jobs
                .get(thread)
                .is_some_and(|jobs| jobs.send(Job { tile, request }).is_ok());
            if sent {
                self.in_flight.insert(tile, now);
            }
        }
        self.failed_at
            .retain(|_, at| now < at.saturating_add(RETRY_AFTER));
    }

    /// The request for a tile; a conditional one holds only its validators.
    fn request(&self, tile: TileId, need: &Need) -> HttpRequest {
        let mut headers = Vec::new();
        if let Need::Conditional {
            etag,
            last_modified,
        } = need
        {
            if let Some(etag) = etag {
                headers.push(("If-None-Match".to_string(), etag.clone()));
            }
            if let Some(last_modified) = last_modified {
                headers.push(("If-Modified-Since".to_string(), last_modified.clone()));
            }
        }
        HttpRequest {
            host: self.source.host().to_string(),
            path: self.source.path(tile),
            headers,
            max_bytes: MAX_TILE_BYTES,
        }
    }

    fn fetched(&mut self, fetched: Fetched, now: u64) {
        let Fetched {
            thread,
            tile,
            result,
            image,
        } = fetched;
        self.idle.push(thread);
        let sent_at = self.in_flight.remove(&tile).unwrap_or(now);
        let answer = match result {
            Ok(answer) => answer,
            Err(_) => return self.failed(tile, now),
        };
        match answer.status {
            200 if answer.body.len() <= MAX_TILE_BYTES => {
                let Some(rgba) = image else {
                    return self.failed(tile, now);
                };
                self.succeeded(tile, sent_at);
                if self.stopped() {
                    return;
                }
                if let Some(cache) = self.cache.as_mut()
                    && let Err(error) =
                        cache.store(tile, &answer.body, &cache_headers(&answer), now)
                {
                    self.cache_broken(&error);
                }
                if let Some(state) = self.tiles.get_mut(&tile) {
                    state.need = Need::Nothing;
                }
                self.show(tile, Shown::Image(rgba));
            }
            304 => {
                self.succeeded(tile, sent_at);
                if self.stopped() {
                    return;
                }
                if let Some(cache) = self.cache.as_mut()
                    && let Err(error) = cache.refresh(tile, &cache_headers(&answer), now)
                {
                    self.cache_broken(&error);
                }
                if let Some(state) = self.tiles.get_mut(&tile) {
                    state.need = Need::Nothing;
                }
            }
            404 => {
                self.failed_at.remove(&tile);
                let shown_missing = match self.tiles.get_mut(&tile) {
                    Some(state) => {
                        state.need = Need::Nothing;
                        matches!(state.shown, Some(Shown::Missing))
                    }
                    None => true,
                };
                if !shown_missing {
                    self.show(tile, Shown::Missing);
                }
            }
            403 | 418 | 429 => {
                self.blocked_until = now.saturating_add(BLOCKED_FOR);
                self.set_status(TileStatus::Blocked);
                self.failed(tile, now);
            }
            _ => self.failed(tile, now),
        }
    }

    /// A fetch sent at `sent_at` succeeded. `Blocked` ends only with a fetch sent after the
    /// block's time has passed, not with one that was already in flight when it began.
    fn succeeded(&mut self, tile: TileId, sent_at: u64) {
        self.failed_at.remove(&tile);
        let blocked = TileStatus::from_code(self.status.load(SeqCst)) == TileStatus::Blocked;
        if !blocked || sent_at >= self.blocked_until {
            self.set_status(TileStatus::Working);
        }
    }

    /// A failed fetch: the tile waits before it is asked for again, and is answered `Failed`
    /// unless something was answered for it already.
    fn failed(&mut self, tile: TileId, now: u64) {
        self.failed_at.insert(tile, now);
        if TileStatus::from_code(self.status.load(SeqCst)) != TileStatus::Blocked {
            self.set_status(TileStatus::Failing);
        }
        if self
            .tiles
            .get(&tile)
            .is_some_and(|state| state.shown.is_none())
        {
            self.show(tile, Shown::Failed);
        }
    }
}

fn cache_headers(answer: &HttpAnswer) -> CacheHeaders {
    CacheHeaders {
        cache_control: answer.cache_control.clone(),
        expires: answer.expires.clone(),
        etag: answer.etag.clone(),
        last_modified: answer.last_modified.clone(),
    }
}

/// Decodes a 256 × 256 PNG into RGBA pixels; any other size or a body that is not a PNG gives
/// `None`.
fn decode(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.width != TILE_PIXELS || info.height != TILE_PIXELS {
        return None;
    }
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    let data = buffer.get(..frame.buffer_size())?;
    let (colour, depth) = reader.output_color_type();
    if depth != png::BitDepth::Eight {
        return None;
    }
    let rgba: Vec<u8> = match colour {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        png::ColorType::GrayscaleAlpha => data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[v, a]| [v, v, v, a])
            .collect(),
        png::ColorType::Indexed => return None,
    };
    let pixels = TILE_PIXELS as usize * TILE_PIXELS as usize;
    (rgba.len() == pixels * 4).then_some(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, AtomicUsize};
    use std::time::Instant;

    use rawstride_map::KeptTile;

    const NOW: u64 = 1_800_000_000;
    const LIMIT: u64 = 100_000_000;
    const TIMEOUT: Duration = Duration::from_secs(20);
    const LAST_MODIFIED: &str = "Tue, 15 Dec 2026 10:00:00 GMT";

    static FOLDERS: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "rawstride-map-tiles-{}-{}-{}",
                std::process::id(),
                FOLDERS.fetch_add(1, SeqCst),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    type Reply = Sender<Result<HttpAnswer, HttpError>>;

    /// The fake network: each fetch hands its request to the test and waits for the reply.
    struct Server {
        requests: Receiver<(HttpRequest, Reply)>,
    }

    impl Server {
        fn new() -> (MakeFetch, Server) {
            let (sender, requests) = mpsc::channel::<(HttpRequest, Reply)>();
            let make: MakeFetch = Arc::new(move || -> Fetch {
                let sender = sender.clone();
                Box::new(move |request: &HttpRequest| {
                    let (reply, answer) = mpsc::channel();
                    sender
                        .send((request.clone(), reply))
                        .map_err(|_| HttpError::BadAnswer)?;
                    answer.recv().unwrap_or(Err(HttpError::BadAnswer))
                })
            });
            (make, Server { requests })
        }

        fn next(&self) -> (HttpRequest, Reply) {
            self.requests.recv_timeout(TIMEOUT).expect("a request")
        }

        fn none(&self) {
            if let Ok((request, _)) = self.requests.recv_timeout(Duration::from_millis(300)) {
                panic!("unexpected request {}", request.path);
            }
        }
    }

    struct FakeClock {
        now: Arc<AtomicU64>,
        reads: Arc<AtomicUsize>,
    }

    impl FakeClock {
        fn new() -> Self {
            Self {
                now: Arc::new(AtomicU64::new(NOW)),
                reads: Arc::new(AtomicUsize::new(0)),
            }
        }

        fn clock(&self) -> Clock {
            let now = self.now.clone();
            let reads = self.reads.clone();
            Arc::new(move || {
                reads.fetch_add(1, SeqCst);
                now.load(SeqCst)
            })
        }

        fn set(&self, now: u64) {
            self.now.store(now, SeqCst);
        }

        /// Waits until the coordinating thread has gone through `rounds` more rounds.
        fn rounds(&self, rounds: usize) {
            let target = self.reads.load(SeqCst) + rounds;
            let deadline = Instant::now() + TIMEOUT;
            while self.reads.load(SeqCst) < target {
                assert!(
                    Instant::now() < deadline,
                    "the worker stopped reading the clock"
                );
                thread::sleep(Duration::from_millis(2));
            }
        }
    }

    fn start(folder: &Path, threads: usize, make: MakeFetch, clock: &FakeClock) -> MapTiles {
        MapTiles::start_with(
            TileSource::openstreetmap(),
            folder.to_path_buf(),
            LIMIT,
            TileTheme::Dark,
            Box::new(|| {}),
            threads,
            make,
            clock.clock(),
        )
        .unwrap()
    }

    fn tile(z: u8, x: u32, y: u32) -> TileId {
        TileId { z, x, y }
    }

    fn kind(answer: &TileAnswer) -> &'static str {
        match answer {
            TileAnswer::Image(image) if image.rgba.len() == 256 * 256 * 4 => "image",
            TileAnswer::Image(_) => "image of the wrong size",
            TileAnswer::Missing => "missing",
            TileAnswer::Failed => "failed",
        }
    }

    fn answers(tiles: &mut MapTiles, count: usize) -> Vec<(TileId, TileAnswer)> {
        let deadline = Instant::now() + TIMEOUT;
        let mut got = Vec::new();
        while got.len() < count {
            assert!(
                Instant::now() < deadline,
                "{} of {count} answers",
                got.len()
            );
            got.extend(tiles.take_ready());
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(got.len(), count);
        got
    }

    fn one_answer(tiles: &mut MapTiles, expected: TileId) -> TileAnswer {
        let (tile, answer) = answers(tiles, 1).remove(0);
        assert_eq!(tile, expected);
        answer
    }

    fn wait_status(tiles: &MapTiles, status: TileStatus) {
        let deadline = Instant::now() + TIMEOUT;
        while tiles.status() != status {
            assert!(
                Instant::now() < deadline,
                "status {:?}, not {status:?}",
                tiles.status()
            );
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn png(
        size: u32,
        colour: png::ColorType,
        depth: png::BitDepth,
        palette: Option<&[u8]>,
        pixel: &[u8],
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, size, size);
        encoder.set_color(colour);
        encoder.set_depth(depth);
        if let Some(palette) = palette {
            encoder.set_palette(palette.to_vec());
        }
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&pixel.repeat(size as usize * size as usize))
            .unwrap();
        writer.finish().unwrap();
        bytes
    }

    fn rgb_tile(pixel: [u8; 3]) -> Vec<u8> {
        png(256, png::ColorType::Rgb, png::BitDepth::Eight, None, &pixel)
    }

    fn ok(body: Vec<u8>) -> Result<HttpAnswer, HttpError> {
        Ok(HttpAnswer {
            status: 200,
            body,
            cache_control: Some("max-age=3600".into()),
            etag: Some("\"v2\"".into()),
            ..HttpAnswer::default()
        })
    }

    fn status(status: u16) -> Result<HttpAnswer, HttpError> {
        Ok(HttpAnswer {
            status,
            ..HttpAnswer::default()
        })
    }

    fn keep(folder: &Path, tile: TileId, bytes: &[u8], fresh: bool) {
        let mut cache = TileCache::open(folder, &TileSource::openstreetmap(), LIMIT).unwrap();
        let headers = CacheHeaders {
            cache_control: Some("max-age=3600".into()),
            etag: Some("\"v1\"".into()),
            last_modified: Some(LAST_MODIFIED.into()),
            ..CacheHeaders::default()
        };
        let at = if fresh { NOW } else { NOW - 7200 };
        cache.store(tile, bytes, &headers, at).unwrap();
    }

    fn kept(folder: &Path, tile: TileId) -> Option<KeptTile> {
        TileCache::open(folder, &TileSource::openstreetmap(), LIMIT)
            .unwrap()
            .get(tile, NOW)
    }

    fn header_names(request: &HttpRequest) -> Vec<&str> {
        request
            .headers
            .iter()
            .map(|(name, _)| name.as_str())
            .collect()
    }

    #[test]
    fn a_fresh_kept_tile_is_answered_without_a_fetch() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        keep(&folder.0, t, &rgb_tile([10, 20, 30]), true);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        assert_eq!(kind(&one_answer(&mut tiles, t)), "image");
        clock.rounds(2);
        server.none();
        assert_eq!(tiles.status(), TileStatus::Working);
    }

    #[test]
    fn a_stale_kept_tile_is_answered_then_fetched_conditionally_and_a_304_makes_it_fresh() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        keep(&folder.0, t, &rgb_tile([10, 20, 30]), false);
        assert!(!kept(&folder.0, t).unwrap().fresh);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        assert_eq!(kind(&one_answer(&mut tiles, t)), "image");
        let (request, reply) = server.next();
        assert_eq!(request.host, "tile.openstreetmap.org");
        assert_eq!(request.path, "/3/1/2.png");
        assert_eq!(request.max_bytes, MAX_TILE_BYTES);
        assert_eq!(
            request.headers,
            [
                ("If-None-Match".to_string(), "\"v1\"".to_string()),
                ("If-Modified-Since".to_string(), LAST_MODIFIED.to_string()),
            ]
        );
        reply
            .send(Ok(HttpAnswer {
                status: 304,
                cache_control: Some("max-age=3600".into()),
                ..HttpAnswer::default()
            }))
            .unwrap();
        let deadline = Instant::now() + TIMEOUT;
        while !kept(&folder.0, t).is_some_and(|kept| kept.fresh) {
            assert!(Instant::now() < deadline, "the tile did not become fresh");
            thread::sleep(Duration::from_millis(10));
        }
        clock.rounds(2);
        assert!(tiles.take_ready().is_empty());
        assert_eq!(tiles.status(), TileStatus::Working);
    }

    #[test]
    fn a_200_is_stored_and_answered() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        let body = rgb_tile([10, 20, 30]);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        let (request, reply) = server.next();
        assert!(request.headers.is_empty());
        reply.send(ok(body.clone())).unwrap();
        let TileAnswer::Image(image) = one_answer(&mut tiles, t) else {
            panic!("not an image");
        };
        assert_eq!(image.theme, TileTheme::Dark);
        let mut expected = [10, 20, 30, 255];
        tile_colours(&mut expected, TileTheme::Dark);
        assert_eq!(image.rgba.get(..4), Some(&expected[..]));
        let stored = kept(&folder.0, t).unwrap();
        assert_eq!(stored.bytes, body);
        assert!(stored.fresh);
        assert_eq!(stored.etag.as_deref(), Some("\"v2\""));
        assert_eq!(tiles.status(), TileStatus::Working);
    }

    #[test]
    fn a_404_is_missing_and_not_a_failure() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        server.next().1.send(status(404)).unwrap();
        assert_eq!(one_answer(&mut tiles, t), TileAnswer::Missing);
        clock.rounds(2);
        assert_eq!(tiles.status(), TileStatus::Working);
        server.none();
    }

    #[test]
    fn a_500_is_failed_and_retried_after_60_seconds_without_a_new_want() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        server.next().1.send(status(500)).unwrap();
        assert_eq!(one_answer(&mut tiles, t), TileAnswer::Failed);
        wait_status(&tiles, TileStatus::Failing);
        clock.set(NOW + 59);
        clock.rounds(2);
        server.none();
        clock.set(NOW + 60);
        let (request, reply) = server.next();
        assert_eq!(request.path, "/3/1/2.png");
        reply.send(ok(rgb_tile([1, 2, 3]))).unwrap();
        assert_eq!(kind(&one_answer(&mut tiles, t)), "image");
        wait_status(&tiles, TileStatus::Working);
    }

    #[test]
    fn a_429_blocks_fetching_for_600_seconds_until_a_success() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        server.next().1.send(status(429)).unwrap();
        assert_eq!(one_answer(&mut tiles, t), TileAnswer::Failed);
        wait_status(&tiles, TileStatus::Blocked);
        let other = tile(3, 1, 3);
        tiles.want(TileUse::Location, &[other]);
        clock.set(NOW + 599);
        clock.rounds(2);
        server.none();
        assert_eq!(tiles.status(), TileStatus::Blocked);
        clock.set(NOW + 600);
        let (request, reply) = server.next();
        assert_eq!(request.path, "/3/1/3.png");
        reply.send(ok(rgb_tile([1, 2, 3]))).unwrap();
        wait_status(&tiles, TileStatus::Working);
        let (_, reply) = server.next();
        reply.send(ok(rgb_tile([1, 2, 3]))).unwrap();
        assert_eq!(answers(&mut tiles, 2).len(), 2);
    }

    #[test]
    fn a_fetch_in_flight_when_a_block_begins_does_not_end_it() {
        let folder = TempDir::new();
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 2, make, &clock);
        tiles.want(TileUse::MapView, &[tile(3, 0, 0), tile(3, 0, 1)]);
        let (_, held) = server.next();
        let (refused, refused_reply) = server.next();
        refused_reply.send(status(429)).unwrap();
        let refused_tile = if refused.path == "/3/0/0.png" {
            tile(3, 0, 0)
        } else {
            tile(3, 0, 1)
        };
        assert_eq!(one_answer(&mut tiles, refused_tile), TileAnswer::Failed);
        wait_status(&tiles, TileStatus::Blocked);
        held.send(ok(rgb_tile([1, 2, 3]))).unwrap();
        assert_eq!(kind(&answers(&mut tiles, 1).remove(0).1), "image");
        clock.rounds(2);
        assert_eq!(tiles.status(), TileStatus::Blocked);
        server.none();
    }

    #[test]
    fn a_stale_tile_whose_conditional_request_fails_gives_no_second_answer() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        keep(&folder.0, t, &rgb_tile([10, 20, 30]), false);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        assert_eq!(kind(&one_answer(&mut tiles, t)), "image");
        let (request, reply) = server.next();
        assert!(!request.headers.is_empty());
        reply.send(Err(HttpError::Network { code: 12002 })).unwrap();
        wait_status(&tiles, TileStatus::Failing);
        clock.rounds(2);
        assert!(tiles.take_ready().is_empty());
        server.none();
    }

    #[test]
    fn a_body_over_one_mebibyte_is_failed_and_one_of_exactly_one_mebibyte_is_not() {
        let folder = TempDir::new();
        let over = tile(3, 1, 2);
        let exact = tile(3, 1, 3);
        let padded = |len: usize| {
            let mut body = rgb_tile([1, 2, 3]);
            body.resize(len, 0);
            body
        };
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[over, exact]);
        server.next().1.send(ok(padded(1_048_577))).unwrap();
        assert_eq!(one_answer(&mut tiles, over), TileAnswer::Failed);
        assert!(kept(&folder.0, over).is_none());
        server.next().1.send(ok(padded(1_048_576))).unwrap();
        assert_eq!(kind(&one_answer(&mut tiles, exact)), "image");
    }

    #[test]
    fn a_200_with_an_html_body_is_failed_and_not_stored() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        server
            .next()
            .1
            .send(ok(
                b"<html><body>Sign in to the network</body></html>".to_vec()
            ))
            .unwrap();
        assert_eq!(one_answer(&mut tiles, t), TileAnswer::Failed);
        wait_status(&tiles, TileStatus::Failing);
        assert!(kept(&folder.0, t).is_none());
    }

    #[test]
    fn a_kept_file_that_is_not_a_png_is_removed_and_fetched() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        keep(&folder.0, t, b"not a png", true);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        let (request, reply) = server.next();
        assert!(request.headers.is_empty(), "{:?}", request.headers);
        assert!(kept(&folder.0, t).is_none());
        reply.send(ok(rgb_tile([1, 2, 3]))).unwrap();
        assert_eq!(kind(&one_answer(&mut tiles, t)), "image");
    }

    #[test]
    fn the_same_list_is_answered_once_and_again_coloured_after_a_new_theme() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        server.next().1.send(ok(rgb_tile([200, 120, 40]))).unwrap();
        let TileAnswer::Image(dark) = one_answer(&mut tiles, t) else {
            panic!("not an image");
        };
        tiles.want(TileUse::MapView, &[t]);
        clock.rounds(2);
        assert!(tiles.take_ready().is_empty());
        server.none();
        tiles.set_theme(TileTheme::Light);
        let TileAnswer::Image(light) = one_answer(&mut tiles, t) else {
            panic!("not an image");
        };
        assert_eq!(dark.theme, TileTheme::Dark);
        assert_eq!(light.theme, TileTheme::Light);
        assert_ne!(dark.rgba.get(..4), light.rgba.get(..4));
        server.none();
    }

    #[test]
    fn a_want_replacing_a_queued_list_leaves_the_dropped_tiles_unfetched() {
        let folder = TempDir::new();
        let (held, dropped, kept_in) = (tile(3, 0, 0), tile(3, 0, 1), tile(3, 0, 2));
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[held]);
        let (_, reply) = server.next();
        tiles.want(TileUse::MapView, &[held, dropped]);
        tiles.want(TileUse::MapView, &[held, kept_in]);
        reply.send(status(404)).unwrap();
        let (request, reply) = server.next();
        assert_eq!(request.path, "/3/0/2.png");
        reply.send(status(404)).unwrap();
        answers(&mut tiles, 2);
        clock.rounds(2);
        server.none();
    }

    #[test]
    fn the_match_gpx_tiles_are_fetched_before_the_locations_and_the_map_views() {
        let folder = TempDir::new();
        let [held, map_view, location, gpx] = [0, 1, 2, 3].map(|y| tile(3, 0, y));
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[held]);
        let (_, reply) = server.next();
        tiles.want(TileUse::MapView, &[held, map_view]);
        tiles.want(TileUse::Location, &[location]);
        tiles.want(TileUse::MatchGpx, &[gpx]);
        reply.send(status(404)).unwrap();
        for path in ["/3/0/3.png", "/3/0/2.png", "/3/0/1.png"] {
            let (request, reply) = server.next();
            assert_eq!(request.path, path);
            reply.send(status(404)).unwrap();
        }
        answers(&mut tiles, 4);
    }

    #[test]
    fn the_location_tiles_are_fetched_before_the_map_views() {
        let folder = TempDir::new();
        let (held, map_view, location) = (tile(3, 0, 0), tile(3, 0, 1), tile(3, 0, 2));
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[held]);
        let (_, reply) = server.next();
        tiles.want(TileUse::MapView, &[held, map_view]);
        tiles.want(TileUse::Location, &[location]);
        reply.send(status(404)).unwrap();
        let (first, reply) = server.next();
        assert_eq!(first.path, "/3/0/2.png");
        reply.send(status(404)).unwrap();
        let (second, reply) = server.next();
        assert_eq!(second.path, "/3/0/1.png");
        reply.send(status(404)).unwrap();
        answers(&mut tiles, 3);
    }

    #[test]
    fn requests_hold_neither_cache_control_nor_pragma() {
        let folder = TempDir::new();
        let stale = tile(3, 1, 2);
        let new = tile(3, 1, 3);
        keep(&folder.0, stale, &rgb_tile([1, 2, 3]), false);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[stale, new]);
        for _ in 0..2 {
            let (request, reply) = server.next();
            for name in header_names(&request) {
                assert!(
                    ["If-None-Match", "If-Modified-Since"].contains(&name),
                    "{name}"
                );
            }
            reply.send(status(404)).unwrap();
        }
    }

    #[test]
    fn a_store_that_fails_still_answers_and_then_nothing_new_is_fetched() {
        let folder = TempDir::new();
        let cache_folder = folder.0.join(TileSource::openstreetmap().cache_key());
        fs::create_dir_all(&cache_folder).unwrap();
        fs::write(cache_folder.join("3"), b"in the place of a folder").unwrap();
        let first = tile(3, 1, 2);
        let next = tile(4, 1, 2);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[first]);
        server.next().1.send(ok(rgb_tile([1, 2, 3]))).unwrap();
        assert_eq!(kind(&one_answer(&mut tiles, first)), "image");
        wait_status(&tiles, TileStatus::Failing);
        tiles.want(TileUse::MapView, &[first, next]);
        assert_eq!(one_answer(&mut tiles, next), TileAnswer::Failed);
        clock.rounds(2);
        server.none();
        assert_eq!(tiles.status(), TileStatus::Failing);
    }

    #[test]
    fn a_folder_where_the_cache_cannot_open_gives_no_fetch() {
        let folder = TempDir::new();
        let file = folder.0.join("tiles");
        fs::write(&file, b"a file, not a folder").unwrap();
        let t = tile(3, 1, 2);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&file, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        assert_eq!(one_answer(&mut tiles, t), TileAnswer::Failed);
        assert_eq!(tiles.status(), TileStatus::Failing);
        clock.rounds(2);
        server.none();
    }

    #[test]
    fn a_failing_client_gives_failed_and_failing() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        let make: MakeFetch = Arc::new(|| -> Fetch {
            Box::new(|_: &HttpRequest| Err(HttpError::Network { code: 12007 }))
        });
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        assert_eq!(one_answer(&mut tiles, t), TileAnswer::Failed);
        wait_status(&tiles, TileStatus::Failing);
    }

    #[test]
    fn two_fetch_threads_fetch_two_held_tiles_at_once() {
        let folder = TempDir::new();
        let (a, b) = (tile(3, 0, 0), tile(3, 0, 1));
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 2, make, &clock);
        tiles.want(TileUse::MapView, &[a, b]);
        let (first, first_reply) = server.next();
        let (second, second_reply) = server.next();
        // Both are held at once; the two threads hand them over in either order.
        let mut paths = [first.path, second.path];
        paths.sort();
        assert_eq!(paths, ["/3/0/0.png", "/3/0/1.png"]);
        first_reply.send(status(404)).unwrap();
        second_reply.send(status(404)).unwrap();
        answers(&mut tiles, 2);
    }

    #[test]
    fn stop_joins_the_threads_and_a_fetch_answered_after_it_is_not_stored() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let (alive, gone) = mpsc::channel::<()>();
        let mut tiles = MapTiles::start_with(
            TileSource::openstreetmap(),
            folder.0.clone(),
            LIMIT,
            TileTheme::Dark,
            Box::new(move || {
                let _ = alive.send(());
            }),
            1,
            make,
            clock.clock(),
        )
        .unwrap();
        tiles.want(TileUse::MapView, &[t]);
        let (_, reply) = server.next();
        // The answer is given only once the coordinating thread has ended (its repaint dropped).
        let late = thread::spawn(move || {
            while gone.recv().is_ok() {}
            reply.send(ok(rgb_tile([1, 2, 3]))).unwrap();
        });
        tiles.stop();
        late.join().unwrap();
        assert!(matches!(
            server.requests.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
        assert!(kept(&folder.0, t).is_none());
    }

    #[test]
    fn a_drop_while_a_fetch_is_held_returns_at_once() {
        let folder = TempDir::new();
        let t = tile(3, 1, 2);
        let (make, server) = Server::new();
        let clock = FakeClock::new();
        let mut tiles = start(&folder.0, 1, make, &clock);
        tiles.want(TileUse::MapView, &[t]);
        let (_, reply) = server.next();
        let started = Instant::now();
        drop(tiles);
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(reply);
    }

    #[test]
    fn decoding_gives_rgba_for_each_colour_type() {
        use png::{BitDepth, ColorType};
        let cases: [(Vec<u8>, [u8; 4]); 5] = [
            (
                png(256, ColorType::Rgb, BitDepth::Eight, None, &[10, 20, 30]),
                [10, 20, 30, 255],
            ),
            (
                png(
                    256,
                    ColorType::Rgba,
                    BitDepth::Eight,
                    None,
                    &[10, 20, 30, 40],
                ),
                [10, 20, 30, 40],
            ),
            (
                png(
                    256,
                    ColorType::Indexed,
                    BitDepth::Eight,
                    Some(&[1, 2, 3, 200, 100, 50]),
                    &[1],
                ),
                [200, 100, 50, 255],
            ),
            (
                png(256, ColorType::Grayscale, BitDepth::Eight, None, &[77]),
                [77, 77, 77, 255],
            ),
            (
                png(
                    256,
                    ColorType::Rgb,
                    BitDepth::Sixteen,
                    None,
                    &[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc],
                ),
                [0x12, 0x56, 0x9a, 255],
            ),
        ];
        for (bytes, first) in cases {
            let rgba = decode(&bytes).unwrap();
            assert_eq!(rgba.len(), 256 * 256 * 4);
            assert_eq!(rgba.get(..4), Some(&first[..]));
        }
    }

    #[test]
    fn a_png_of_128_by_128_does_not_decode() {
        let bytes = png(
            128,
            png::ColorType::Rgb,
            png::BitDepth::Eight,
            None,
            &[1, 2, 3],
        );
        assert_eq!(decode(&bytes), None);
    }

    #[test]
    fn the_map_tile_folder_is_in_the_rawstride_folder_of_local_app_data() {
        match std::env::var_os("LOCALAPPDATA").filter(|data| !data.is_empty()) {
            Some(data) => assert_eq!(
                map_tile_folder(),
                Some(PathBuf::from(data).join("RawStride").join("map-tiles"))
            ),
            None => assert_eq!(map_tile_folder(), None),
        }
    }
}
