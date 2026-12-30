//! Catalog searches run on one worker, with only the newest waiting query kept; value counts
//! for catalog tabs are queued behind it, and the count of a smart collection or a group behind
//! everything. A count that runs is stopped by what the user asks for and made again afterwards
//! (K-Q213).

use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rawstride_catalog::{CatalogError, HitDetails, HitKey, Query, ReadStop, Reader, Scope, SortBy};

use crate::catalog_tab::{
    CatalogFiles, CatalogKind, CatalogSearch, catalog_files, month_capture_range,
    smart_group_number,
};
use crate::catalog_volumes::{RootState, root_state};
use crate::collection_numbers::CollectionCount;
use crate::filter::Filter;
use crate::library::{Drive, read_drives};
use crate::library_catalog::{
    CatalogRow, catalog_rows, disk_name, mark_missing_folders, not_on_disk,
};
use crate::library_text::catalog_library_disk_name;
use crate::meta_filter::{Field, Filter as MetaFilter};
use crate::tab_files::{CatalogIdentity, CatalogKeys, TabFiles};

pub(crate) const LIST_OFFLINE_IMAGES: bool = true;

#[derive(Debug)]
pub struct QueryRequest {
    pub kind: CatalogKind,
    pub path: PathBuf,
    pub tab: u64,
    pub number: u64,
    pub meta_filter: MetaFilter,
    pub filter: Filter,
    pub sort: SortBy,
    pub descending: bool,
    /// A follow query (ADR 0030 K-Q152, T609) with the tab's images: it waits in a slot of its
    /// own, and its answer names the images it leaves out that are Missing (K-Q155).
    pub follow: Option<CatalogKeys>,
}

#[derive(Debug)]
pub struct QueryAnswer {
    pub tab: u64,
    pub number: u64,
    pub result: Result<(CatalogFiles, u64, u64), CatalogError>,
    /// The answer to a follow query.
    pub follow: bool,
    /// For a follow: the tab's images the answer leaves out whose details say Missing.
    pub kept_missing: Vec<HitKey>,
}

/// The tab's images in `keys` that `files` leaves out and whose details say Missing (K-Q155):
/// they stay in the tab. One gone from the catalog or no longer matching leaves.
fn kept_missing(
    reader: &Reader,
    keys: &CatalogKeys,
    files: &TabFiles,
) -> Result<Vec<HitKey>, CatalogError> {
    let listed: HashSet<CatalogIdentity<'_>> = (0..files.len())
        .filter_map(|index| files.catalog_identity(index))
        .collect();
    let left: Vec<HitKey> = keys
        .iter()
        .filter(|identity| !listed.contains(identity))
        .map(|identity| HitKey {
            volume_key: identity.volume_key.to_owned(),
            folder: identity.folder.to_owned(),
            file_name: identity.file_name.to_owned(),
        })
        .collect();
    if left.is_empty() {
        return Ok(Vec::new());
    }
    let details = reader.hit_details(&left)?;
    Ok(left
        .into_iter()
        .zip(details)
        .filter(|(_, details)| details.as_ref().is_some_and(|details| details.missing))
        .map(|(key, _)| key)
        .collect())
}

/// A catalog tab's follow queries (ADR 0030 K-Q152, T609). The shell sends one for the active
/// tab when `follow_wait` gives zero; at most one per tab is in flight.
impl CatalogSearch {
    /// The catalog's images changed: a follow is due.
    pub fn follow_changed(&mut self) {
        self.follow_due = true;
    }

    /// How long until this tab's due follow may be sent at `now`, no sooner than `interval` after
    /// the tab's last answer: `None` when none is due, one is in flight, or the tab's own query
    /// has not answered yet; zero when it may go now.
    pub fn follow_wait(&self, now: Instant, interval: Duration) -> Option<Duration> {
        if !self.follow_due || self.follow_sent || self.request != self.answered {
            return None;
        }
        Some(self.follow_answered.map_or(Duration::ZERO, |answered| {
            answered
                .checked_add(interval)
                .map_or(Duration::MAX, |due| due.saturating_duration_since(now))
        }))
    }

    /// The follow is sent.
    pub fn follow_sending(&mut self) {
        self.follow_due = false;
        self.follow_sent = true;
    }

    /// The tab's follow answer came at `now`; after an error the follow is due again.
    pub fn follow_came(&mut self, now: Instant, failed: bool) {
        self.follow_sent = false;
        self.follow_answered = Some(now);
        self.follow_due |= failed;
    }

    /// A user's query of the tab started: it replaces a due follow.
    pub fn follow_replaced(&mut self) {
        self.follow_due = false;
    }

    /// The worker dropped the tab's waiting follow for a user's query: none is in flight.
    pub fn follow_dropped(&mut self) {
        self.follow_sent = false;
        self.follow_stale = false;
    }

    /// A move or a delete took images out of the tab (ADR 0030 K-Q152, owner 2026-12-19): a
    /// follow answer on its way was read before the catalog write and is thrown away when it
    /// comes (`follow_stale`), and a follow is due again. The shell throws away a held answer.
    pub fn follow_after_drop(&mut self) {
        self.follow_due = true;
        self.follow_stale = self.follow_sent;
    }

    /// A follow answer came: whether it is thrown away (`follow_after_drop`). A thrown-away
    /// answer counts as an error: the follow is due again after the interval.
    pub fn follow_thrown_away(&mut self, now: Instant) -> bool {
        let stale = std::mem::take(&mut self.follow_stale);
        if stale {
            self.follow_came(now, true);
        }
        stale
    }

    /// A user's query of the tab answered at `now`.
    pub fn query_came(&mut self, now: Instant) {
        self.follow_answered = Some(now);
    }
}

pub fn run_query(
    reader: &Reader,
    request: &QueryRequest,
    drives: &[Drive],
) -> Result<(CatalogFiles, u64, u64), CatalogError> {
    run_query_with(reader, request, drives, LIST_OFFLINE_IMAGES)
}

pub fn run_query_with(
    reader: &Reader,
    request: &QueryRequest,
    drives: &[Drive],
    list_offline: bool,
) -> Result<(CatalogFiles, u64, u64), CatalogError> {
    let mut not_unique = HashSet::new();
    let letters: HashMap<_, _> = drives
        .iter()
        .filter_map(|drive| {
            let key = drive.volume_key.as_ref()?;
            // Only resolve the drive here. Missing files are accounted for by the catalog.
            match root_state(key, "", drives, |_| true) {
                RootState::Connected(letter) => Some((key.clone(), letter)),
                RootState::Conflict(_) => {
                    not_unique.insert(key.clone());
                    None
                }
                _ => None,
            }
        })
        .collect();
    let connected = letters.keys().cloned().collect::<Vec<_>>();
    let scope = request.kind.scope();
    let query = Query {
        scope,
        filter: &request.meta_filter,
        rating: &request.filter,
        sort: request.sort,
        descending: request.descending,
        connected: &connected,
        // Every hit is listed (ADR 0030 K-Q126).
        limit: None,
    };
    let list_offline = list_offline && !matches!(scope, Scope::Missing | Scope::Unreadable);
    let hits = if list_offline {
        reader.hit_list_with_offline(&query)?
    } else {
        reader.hit_list(&query)?
    };
    let not_connected = if list_offline { 0 } else { hits.not_connected };
    let missing = hits.missing;
    let mut files = catalog_files(hits, &letters)?;
    files.not_unique = not_unique;
    let offline_keys: HashSet<_> = files
        .files
        .catalog_folders()
        .filter(|(_, folder)| !folder.connected)
        .map(|(_, folder)| folder.volume_key.as_str())
        .collect();
    if !offline_keys.is_empty() {
        let roots = reader.roots()?;
        let mut roots_by_key = HashMap::new();
        for root in &roots {
            roots_by_key.entry(root.volume_key.as_str()).or_insert(root);
        }
        for key in offline_keys {
            let name = roots_by_key.get(key).map_or_else(
                || catalog_library_disk_name(None, None, key),
                |root| {
                    let state = root_state(key, &root.path, drives, |_| true);
                    disk_name(root, &state, drives).0
                },
            );
            files.disk_names.insert(key.to_owned(), name);
        }
    }
    files.folder_disconnected =
        matches!(scope, Scope::Folder { volume_key, .. } if !letters.contains_key(volume_key));
    Ok((files, not_connected, missing))
}

/// A request to the catalog worker.
#[derive(Debug)]
pub enum CatalogRequest {
    /// A catalog tab's search; a newer one replaces one still waiting.
    Query(QueryRequest),
    Details {
        path: PathBuf,
        tab: u64,
        number: u64,
        keys: Vec<HitKey>,
    },
    /// A delete owns this lookup until answered, independently of tab details.
    Partners {
        path: PathBuf,
        number: u64,
        keys: Vec<HitKey>,
    },
    /// The value counts for a field in the tab's shown kind, run in the order sent. A request
    /// with the same field, catalog path and kind gives the waiting request its number.
    /// The window can discard counts still waiting when their lists are invalidated.
    ValueCounts {
        field: Field,
        path: PathBuf,
        kind: CatalogKind,
        number: u64,
    },
    /// The library's catalog section; only the newest waiting refresh is kept.
    Library { path: PathBuf, number: u64 },
    /// How many images the catalog holds in `folder` and under it, for the question of Remove
    /// from Catalog… (ADR 0030 K-Q177). Each is answered.
    FolderImages {
        path: PathBuf,
        volume_key: String,
        folder: String,
    },
    /// The number of a smart collection or a group (ADR 0030 K-Q186, K-Q189), behind every other
    /// request.
    /// `CollectionNumbers` has at most one sent at a time.
    CollectionNumber {
        path: PathBuf,
        count: CollectionCount,
    },
}

impl CatalogRequest {
    /// Whether a running count of a collection gives way to it (ADR 0030 K-Q213). A follow query
    /// and a refresh of the library do not stop one, so an import does not keep the numbers away.
    fn stops_a_count(&self) -> bool {
        match self {
            Self::Query(request) => request.follow.is_none(),
            Self::Details { .. }
            | Self::Partners { .. }
            | Self::ValueCounts { .. }
            | Self::FolderImages { .. } => true,
            Self::Library { .. } | Self::CollectionNumber { .. } => false,
        }
    }
}

pub type DetailsResult = Result<Vec<(HitKey, Option<HitDetails>)>, CatalogError>;

pub fn details_match(search: &CatalogSearch, tab: u64, number: u64) -> bool {
    search.id == tab && search.request == number && search.answered == number
}

/// An answer from the catalog worker.
#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // Keep the worker's query result by value.
pub enum CatalogAnswer {
    Partners {
        number: u64,
        result: DetailsResult,
    },
    Query(QueryAnswer),
    Details {
        tab: u64,
        number: u64,
        result: DetailsResult,
    },
    ValueCounts {
        field: Field,
        number: u64,
        result: Result<Vec<(String, u64)>, CatalogError>,
    },
    Library {
        number: u64,
        result: Result<Vec<CatalogRow>, CatalogError>,
    },
    FolderImages {
        volume_key: String,
        folder: String,
        result: Result<usize, CatalogError>,
    },
    CollectionNumber {
        number: u64,
        result: Result<u64, CatalogError>,
    },
}

#[derive(Debug)]
struct WaitingCounts {
    field: Field,
    path: PathBuf,
    kind: CatalogKind,
    number: u64,
}

/// The count of a collection from when the worker takes it until its reader has closed the file.
#[derive(Debug)]
struct RunningCount {
    stop: ReadStop,
    /// The window has dropped it (`drop_waiting_collection`): it is answered, never made again.
    dropped: bool,
}

#[derive(Debug, Default)]
struct Pending {
    query: Option<QueryRequest>,
    /// Follow queries, one per tab, behind the details (T609).
    follows: VecDeque<QueryRequest>,
    value_counts: VecDeque<WaitingCounts>,
    details: VecDeque<CatalogRequest>,
    library: Option<(PathBuf, u64)>,
    collection: Option<(PathBuf, CollectionCount)>,
    running: Option<RunningCount>,
    closed: bool,
}

#[derive(Debug, Default)]
struct Inbox {
    pending: Mutex<Pending>,
    changed: Condvar,
}

impl Inbox {
    /// The waiting query first, then details, follow queries, value counts, the library and the
    /// number of a collection. A count is marked as running before the lock is let go, and its
    /// stop is returned with it; nobody asks for the stop returned with another request.
    fn recv(&self) -> Option<(CatalogRequest, ReadStop)> {
        let pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let mut pending = self
            .changed
            .wait_while(pending, |pending| {
                !pending.closed
                    && pending.query.is_none()
                    && pending.follows.is_empty()
                    && pending.value_counts.is_empty()
                    && pending.details.is_empty()
                    && pending.library.is_none()
                    && pending.collection.is_none()
            })
            .unwrap_or_else(PoisonError::into_inner);
        if pending.closed {
            return None;
        }
        let stop = ReadStop::default();
        let request = pending
            .query
            .take()
            .map(CatalogRequest::Query)
            .or_else(|| pending.details.pop_front())
            .or_else(|| pending.follows.pop_front().map(CatalogRequest::Query))
            .or_else(|| {
                pending
                    .value_counts
                    .pop_front()
                    .map(|waiting| CatalogRequest::ValueCounts {
                        field: waiting.field,
                        path: waiting.path,
                        kind: waiting.kind,
                        number: waiting.number,
                    })
            })
            .or_else(|| {
                pending
                    .library
                    .take()
                    .map(|(path, number)| CatalogRequest::Library { path, number })
            })
            .or_else(|| {
                let (path, count) = pending.collection.take()?;
                pending.running = Some(RunningCount {
                    stop: stop.clone(),
                    dropped: false,
                });
                Some(CatalogRequest::CollectionNumber { path, count })
            })?;
        Some((request, stop))
    }

    /// Ends the running count, whose reader has closed the file. One that was stopped waits again
    /// and gets no answer yet, unless it was dropped or a newer one waits. Any other is answered.
    fn count_ended(
        &self,
        path: PathBuf,
        count: CollectionCount,
        result: Result<u64, CatalogError>,
    ) -> Option<CatalogAnswer> {
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let gave_way = pending
            .running
            .take()
            .is_some_and(|running| running.stop.is_asked() && !running.dropped)
            && result == Err(CatalogError::Stopped);
        if gave_way && !pending.closed && pending.collection.is_none() {
            pending.collection = Some((path, count));
            return None;
        }
        Some(CatalogAnswer::CollectionNumber {
            number: count.number,
            result,
        })
    }
}

/// `None` for a count that was stopped and waits again. `in_count` runs in each count, once its
/// file is open.
fn run_request(
    request: CatalogRequest,
    stop: &ReadStop,
    inbox: &Inbox,
    in_count: impl FnOnce(&Reader),
) -> Option<CatalogAnswer> {
    // Release the reader before posting the answer, so the file can be set aside.
    let answer = match request {
        CatalogRequest::Query(request) => {
            let drives = read_drives();
            let result = Reader::open(&request.path).and_then(|reader| {
                let answer = run_query(&reader, &request, &drives)?;
                let kept = match &request.follow {
                    Some(keys) => kept_missing(&reader, keys, &answer.0.files)?,
                    None => Vec::new(),
                };
                Ok((answer, kept))
            });
            let (result, kept_missing) = match result {
                Ok((answer, kept)) => (Ok(answer), kept),
                Err(error) => (Err(error), Vec::new()),
            };
            CatalogAnswer::Query(QueryAnswer {
                tab: request.tab,
                number: request.number,
                result,
                follow: request.follow.is_some(),
                kept_missing,
            })
        }
        CatalogRequest::Details {
            path,
            tab,
            number,
            keys,
        } => CatalogAnswer::Details {
            tab,
            number,
            result: Reader::open(&path)
                .and_then(|reader| reader.hit_details(&keys))
                .map(|details| keys.into_iter().zip(details).collect()),
        },
        CatalogRequest::Partners { path, number, keys } => CatalogAnswer::Partners {
            number,
            result: Reader::open(&path)
                .and_then(|reader| reader.hit_details(&keys))
                .map(|details| keys.into_iter().zip(details).collect()),
        },
        CatalogRequest::ValueCounts {
            field,
            path,
            kind,
            number,
        } => CatalogAnswer::ValueCounts {
            field,
            number,
            result: Reader::open(&path).and_then(|reader| {
                let captured = match kind {
                    CatalogKind::Month { year, month } => {
                        Some(month_capture_range(year, month).ok_or(CatalogError::InvalidDate)?)
                    }
                    _ => None,
                };
                reader.value_counts_in(field, kind.scope(), captured)
            }),
        },
        CatalogRequest::Library { path, number } => CatalogAnswer::Library {
            number,
            result: (|| {
                let reader = Reader::open(&path)?;
                let summary = reader.library()?;
                let roots = reader.roots()?;
                drop(reader);
                let drives = read_drives();
                let mut rows = catalog_rows(summary, roots, &drives, Path::is_dir);
                mark_missing_folders(&mut rows, &drives, not_on_disk);
                Ok(rows)
            })(),
        },
        CatalogRequest::FolderImages {
            path,
            volume_key,
            folder,
        } => CatalogAnswer::FolderImages {
            result: Reader::open(&path)
                .and_then(|reader| reader.stamps(&volume_key, &folder))
                .map(|stamps| stamps.len()),
            volume_key,
            folder,
        },
        CatalogRequest::CollectionNumber { path, count } => {
            let result = Reader::open(&path).and_then(|reader| {
                reader.stoppable(stop, |reader| {
                    in_count(reader);
                    smart_group_number(reader, &count.sets, &count.programs, count.show_exports)
                })
            });
            return inbox.count_ended(path, count, result);
        }
    };
    Some(answer)
}

/// One worker for the catalog tabs. Dropping this handle discards the waiting requests, stops the
/// running count of a collection and lets the worker exit without making the caller wait for disk I/O.
#[derive(Debug)]
pub struct CatalogQueries {
    inbox: Arc<Inbox>,
    answers: Receiver<CatalogAnswer>,
}

impl CatalogQueries {
    /// Starts the worker. After posting an answer, the worker calls `wake`.
    pub fn start(wake: Box<dyn Fn() + Send>) -> io::Result<Self> {
        Self::spawn(wake, || true, |_| {}).map(|(queries, _thread)| queries)
    }

    fn spawn(
        wake: Box<dyn Fn() + Send>,
        mut before_query: impl FnMut() -> bool + Send + 'static,
        mut in_count: impl FnMut(&Reader) + Send + 'static,
    ) -> io::Result<(Self, JoinHandle<()>)> {
        let inbox = Arc::new(Inbox::default());
        let worker_inbox = Arc::clone(&inbox);
        let (sender, answers) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("rawstride-catalog-query".into())
            .spawn(move || {
                while let Some((request, stop)) = worker_inbox.recv() {
                    if !before_query() {
                        break;
                    }
                    let answer = run_request(request, &stop, &worker_inbox, &mut in_count);
                    let Some(answer) = answer else {
                        continue;
                    };
                    if sender.send(answer).is_err() {
                        break;
                    }
                    wake();
                }
            })?;
        Ok((Self { inbox, answers }, thread))
    }

    /// Queues a request. A query replaces the waiting query, leaving one already running to
    /// finish; value counts are queued behind the earlier ones, and one for the same field,
    /// catalog path and shown kind only gives the waiting request its number. A request of the
    /// user's stops the running count of a collection, which is made again behind it.
    pub fn send(&self, request: CatalogRequest) {
        let mut pending = self
            .inbox
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // Under the lock, so that the count cannot end and another request begin meanwhile.
        if request.stops_a_count()
            && let Some(running) = &pending.running
        {
            running.stop.ask();
        }
        match request {
            CatalogRequest::Query(request) if request.follow.is_some() => {
                let tab = request.tab;
                if let Some(waiting) = pending.follows.iter_mut().find(|waiting| waiting.tab == tab)
                {
                    *waiting = request;
                } else {
                    pending.follows.push_back(request);
                }
            }
            CatalogRequest::Query(request) => pending.query = Some(request),
            request @ (CatalogRequest::Partners { .. } | CatalogRequest::FolderImages { .. }) => {
                pending.details.push_back(request);
            }
            request @ CatalogRequest::Details { tab, .. } => {
                if let Some(waiting) = pending.details.iter_mut().find(|waiting| {
                    matches!(waiting, CatalogRequest::Details { tab: id, .. } if *id == tab)
                }) {
                    *waiting = request;
                } else {
                    pending.details.push_back(request);
                }
            }
            CatalogRequest::Library { path, number } => pending.library = Some((path, number)),
            CatalogRequest::CollectionNumber { path, count } => {
                pending.collection = Some((path, count));
            }
            CatalogRequest::ValueCounts {
                field,
                path,
                kind,
                number,
            } => {
                if let Some(waiting) = pending.value_counts.iter_mut().find(|waiting| {
                    waiting.field == field && waiting.path == path && waiting.kind == kind
                }) {
                    waiting.number = number;
                } else {
                    pending.value_counts.push_back(WaitingCounts {
                        field,
                        path,
                        kind,
                        number,
                    });
                }
            }
        }
        self.inbox.changed.notify_one();
    }

    /// Drops all waiting value counts, leaving any running request and the waiting
    /// query and library refresh in place.
    pub fn drop_waiting_counts(&self) {
        self.inbox
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .value_counts
            .clear();
    }

    /// Drops tab `tab`'s waiting follow query, for a user's query of the tab (T609). Returns
    /// whether one was waiting: a follow already running still answers.
    pub fn cancel_follow(&self, tab: u64) -> bool {
        let mut pending = self
            .inbox
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let before = pending.follows.len();
        pending.follows.retain(|waiting| waiting.tab != tab);
        pending.follows.len() != before
    }

    /// Drops the waiting count of a collection. Returns whether one was waiting: it gets no
    /// answer. One already running still answers, with `CatalogError::Stopped` when it is stopped,
    /// and does not open the file again.
    pub fn drop_waiting_collection(&self) -> bool {
        let mut pending = self
            .inbox
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(running) = &mut pending.running {
            running.dropped = true;
        }
        pending.collection.take().is_some()
    }

    pub fn try_recv(&self) -> Option<CatalogAnswer> {
        self.answers.try_recv().ok()
    }
}

impl Drop for CatalogQueries {
    fn drop(&mut self) {
        let mut pending = self
            .inbox
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        pending.closed = true;
        pending.query = None;
        pending.follows.clear();
        pending.value_counts.clear();
        pending.library = None;
        pending.collection = None;
        if let Some(running) = &pending.running {
            running.stop.ask();
        }
        self.inbox.changed.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc::Sender;
    use std::time::{Duration, Instant};

    use rawstride_catalog::{Change, ImageRecord, Writer};

    use crate::catalog_tab::offline_image_path;
    use crate::catalog_volumes::folder_on_letter;
    use crate::library::DriveKind;
    use crate::tab_files::CatalogEntry;

    const TIMEOUT: Duration = Duration::from_secs(5);

    impl CatalogQueries {
        fn start_gated(
            wake: Box<dyn Fn() + Send>,
            gate: Receiver<()>,
            started: Sender<()>,
        ) -> (Self, JoinHandle<()>) {
            Self::spawn(
                wake,
                move || started.send(()).is_ok() && gate.recv().is_ok(),
                |_| {},
            )
            .unwrap()
        }
    }

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "rawstride-catalog-query-worker-{}-{id}",
                std::process::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn catalog(&self, changes: Vec<Change>) -> PathBuf {
            let path = self.0.join("catalog.sqlite");
            let writer = Writer::start(&path).unwrap();
            if !changes.is_empty() {
                writer.write(changes).unwrap().recv().unwrap().unwrap();
            }
            writer.close().unwrap();
            path
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn request(path: PathBuf, tab: u64, number: u64) -> QueryRequest {
        QueryRequest {
            kind: CatalogKind::Search,
            path,
            tab,
            number,
            meta_filter: MetaFilter::default(),
            filter: Filter::default(),
            sort: SortBy::Name,
            descending: false,
            follow: None,
        }
    }

    fn query(path: PathBuf, tab: u64, number: u64) -> CatalogRequest {
        CatalogRequest::Query(request(path, tab, number))
    }

    fn query_answer(queries: &CatalogQueries) -> QueryAnswer {
        match queries.try_recv() {
            Some(CatalogAnswer::Query(answer)) => answer,
            other => panic!("expected a query answer, got {other:?}"),
        }
    }

    fn image(volume_key: &str, file_name: &str) -> Change {
        image_with_keywords(volume_key, file_name, &[])
    }

    fn image_with_keywords(volume_key: &str, file_name: &str, keywords: &[&str]) -> Change {
        Change::Upsert(ImageRecord {
            volume_key: volume_key.into(),
            folder: "photos".into(),
            file_name: file_name.into(),
            size: 100,
            mtime_ns: 200,
            sidecar_size: None,
            sidecar_mtime_ns: None,
            unreadable: false,
            file_type: None,
            stars: None,
            label: None,
            capture_time: None,
            xmp_capture_time: None,
            orientation: None,
            camera: None,
            lens: None,
            focal_length: None,
            aperture: None,
            exposure_time: None,
            iso: None,
            title: None,
            headline: None,
            description: None,
            copyright_notice: None,
            city: None,
            country: None,
            location: None,
            latitude: None,
            longitude: None,
            keywords: keywords.iter().map(|text| (*text).to_owned()).collect(),
            person_shown: Vec::new(),
            creators: Vec::new(),
            other_languages: Vec::new(),
        })
    }

    fn drive(letter: char, key: &str) -> Drive {
        Drive {
            volume_key: Some(key.into()),
            ..Drive::new(letter, DriveKind::Fixed, None)
        }
    }

    #[test]
    fn run_query_resolves_only_unique_volume_keys_and_counts_omitted_hits() {
        let dir = TestDir::new();
        let path = dir.catalog(vec![
            image("unique", "connected.jpg"),
            image("duplicate", "conflict.jpg"),
            image("absent", "offline.jpg"),
            image("unique", "missing.jpg"),
            Change::SetMissing {
                volume_key: "unique".into(),
                folder: "photos".into(),
                file_name: "missing.jpg".into(),
                missing: true,
            },
        ]);
        let reader = Reader::open(&path).unwrap();
        let request = request(path, 1, 1);
        let drives = [
            drive('E', "unique"),
            drive('F', "duplicate"),
            drive('G', "duplicate"),
        ];
        let (files, not_connected, missing) =
            run_query_with(&reader, &request, &drives, false).unwrap();
        assert_eq!(
            files.files.to_vec(),
            [folder_on_letter('E', "photos").join("connected.jpg")]
        );
        assert_eq!(not_connected, 2);
        assert_eq!(missing, 1);
        assert!(files.files.offline_paths().next().is_none());

        let (files, not_connected, missing) =
            run_query_with(&reader, &request, &drives, true).unwrap();
        let conflict = offline_image_path("duplicate", "photos", "conflict.jpg");
        let offline = offline_image_path("absent", "photos", "offline.jpg");
        assert_eq!(
            files.files.to_vec(),
            [
                conflict.clone(),
                folder_on_letter('E', "photos").join("connected.jpg"),
                offline.clone()
            ]
        );
        assert_eq!(
            files.files.offline_paths().collect::<HashSet<_>>(),
            [conflict, offline].into()
        );
        assert_eq!(files.not_unique, ["duplicate".to_owned()].into());
        assert_eq!((not_connected, missing), (0, 1));
    }

    #[test]
    fn the_programs_own_queries_list_offline_images_except_for_missing_and_unreadable() {
        const { assert!(LIST_OFFLINE_IMAGES) };
        let dir = TestDir::new();
        // No drive of the computer has this key.
        let key = "t529-disconnected-test-disk";
        let Change::Upsert(mut unreadable) = image(key, "unreadable.jpg") else {
            unreachable!()
        };
        unreadable.unreadable = true;
        let path = dir.catalog(vec![
            image(key, "offline.jpg"),
            Change::Upsert(unreadable),
            image(key, "missing.jpg"),
            Change::SetMissing {
                volume_key: key.into(),
                folder: "photos".into(),
                file_name: "missing.jpg".into(),
                missing: true,
            },
            Change::BeginImport { number: 1 },
            Change::AddToLastImport {
                number: 1,
                volume_key: key.into(),
                folder: "photos".into(),
                file_name: "offline.jpg".into(),
            },
        ]);
        let offline = offline_image_path(key, "photos", "offline.jpg");
        for (kind, listed) in [
            (CatalogKind::Search, true),
            (CatalogKind::AllPhotos, true),
            (
                CatalogKind::Month {
                    year: 2024,
                    month: 3,
                },
                true,
            ),
            (CatalogKind::Undated, true),
            (
                CatalogKind::Folder {
                    volume_key: key.into(),
                    folder: "photos".into(),
                    name: "Photos".into(),
                },
                true,
            ),
            (CatalogKind::LastImport, true),
            (CatalogKind::Missing, false),
            (CatalogKind::Unreadable, false),
        ] {
            let mut request = request(path.clone(), 1, 1);
            request.kind = kind.clone();
            let CatalogAnswer::Query(answer) = run_request(CatalogRequest::Query(request)) else {
                panic!("expected a query answer");
            };
            let (files, _, _) = answer.result.unwrap();
            assert_eq!(files.files.is_offline(&offline), listed, "{kind:?}");
            assert_eq!(files.files.is_empty(), !listed, "{kind:?}");
        }
    }

    #[test]
    fn query_names_only_disks_with_offline_hits() {
        let dir = TestDir::new();
        let root = |key: &str, label: Option<&str>, letter| Change::AddRoot {
            volume_key: key.into(),
            label: label.map(str::to_owned),
            letter: Some(letter),
            path: "photos".into(),
        };
        let path = dir.catalog(vec![
            root("connected", Some("Online"), 'E'),
            root("empty", Some("Empty"), 'F'),
            root("duplicate", Some("Archive"), 'G'),
            root("letter-only", None, 'H'),
            image("connected", "online.jpg"),
            image("duplicate", "conflict.jpg"),
            image("letter-only", "offline.jpg"),
            image("rootless", "rootless.jpg"),
        ]);
        let reader = Reader::open(&path).unwrap();
        let request = request(path, 1, 1);
        let drives = [
            drive('E', "connected"),
            drive('G', "duplicate"),
            drive('I', "duplicate"),
        ];
        let (files, _, _) = run_query_with(&reader, &request, &drives, true).unwrap();
        assert_eq!(
            files.disk_names,
            [
                ("duplicate".into(), "Archive".into()),
                ("letter-only".into(), "H:".into()),
                ("rootless".into(), "rootless".into()),
            ]
            .into()
        );
    }

    #[test]
    fn query_reports_conflict_even_when_the_disk_has_no_hits() {
        let dir = TestDir::new();
        let path = dir.catalog(vec![image("unique", "connected.jpg")]);
        let reader = Reader::open(&path).unwrap();
        let request = request(path, 1, 1);
        let drives = [
            drive('E', "unique"),
            drive('F', "duplicate"),
            drive('G', "duplicate"),
        ];
        let (files, _, _) = run_query_with(&reader, &request, &drives, true).unwrap();
        assert_eq!(files.files.len(), 1);
        assert!(files.files.offline_paths().next().is_none());
        assert_eq!(files.not_unique, ["duplicate".to_owned()].into());
    }

    #[test]
    fn a_query_over_12000_hits_lists_all_12000() {
        use crate::tab_files::FileList;

        const COUNT: usize = 12_000;
        let dir = TestDir::new();
        let path = dir.catalog(
            (0..COUNT)
                .map(|index| image("online", &format!("{index:05}.jpg")))
                .collect(),
        );
        let reader = Reader::open(&path).unwrap();
        let request = request(path, 1, 1);
        let drives = [drive('E', "online")];
        let folder = folder_on_letter('E', "photos");
        for list_offline in [false, true] {
            let (files, not_connected, missing) =
                run_query_with(&reader, &request, &drives, list_offline).unwrap();
            assert_eq!(files.files.len(), COUNT, "{list_offline}");
            assert_eq!(
                files.files.path(0),
                Some(folder.join("00000.jpg")),
                "{list_offline}"
            );
            assert_eq!(
                files.files.path(COUNT - 1),
                Some(folder.join("11999.jpg")),
                "{list_offline}"
            );
            assert_eq!((not_connected, missing), (0, 0), "{list_offline}");
        }
    }

    #[test]
    fn missing_and_unreadable_keep_their_connected_only_results_with_listing_enabled() {
        let dir = TestDir::new();
        let mut changes = Vec::new();
        for disk in ["online", "offline"] {
            let Change::Upsert(mut unreadable) = image(disk, "unreadable.jpg") else {
                unreachable!()
            };
            unreadable.unreadable = true;
            changes.extend([
                Change::Upsert(unreadable),
                image(disk, "missing.jpg"),
                Change::SetMissing {
                    volume_key: disk.into(),
                    folder: "photos".into(),
                    file_name: "missing.jpg".into(),
                    missing: true,
                },
            ]);
        }
        let path = dir.catalog(changes);
        let reader = Reader::open(&path).unwrap();
        let mut request = request(path, 1, 1);
        for (kind, name) in [
            (CatalogKind::Missing, "missing.jpg"),
            (CatalogKind::Unreadable, "unreadable.jpg"),
        ] {
            request.kind = kind;
            for drives in [vec![drive('E', "online")], vec![]] {
                let (files, not_connected, _) =
                    run_query_with(&reader, &request, &drives, true).unwrap();
                let (previous, previous_not_connected, _) =
                    run_query_with(&reader, &request, &drives, false).unwrap();
                assert!(files.files.offline_paths().next().is_none());
                assert_eq!(
                    files.files.to_vec(),
                    drives
                        .iter()
                        .map(|_| folder_on_letter('E', "photos").join(name))
                        .collect::<Vec<_>>()
                );
                assert_eq!(files.files.len(), previous.files.len());
                assert_eq!(not_connected, previous_not_connected);
                assert_eq!(not_connected, 2 - drives.len() as u64);
            }
        }
    }

    #[test]
    fn worker_answers_with_tab_and_number_and_wakes_after_releasing_the_reader() {
        let dir = TestDir::new();
        let path = dir.catalog(Vec::new());
        let (wake, woke) = mpsc::channel();
        let queries = CatalogQueries::start(Box::new(move || wake.send(()).unwrap())).unwrap();
        queries.send(query(path.clone(), 42, 17));
        woke.recv_timeout(TIMEOUT).unwrap();
        let answer = query_answer(&queries);
        assert_eq!((answer.tab, answer.number), (42, 17));
        assert!(answer.result.is_ok());

        #[cfg(any(windows, unix))]
        {
            use rawstride_catalog::{CatalogIdentity, set_aside};
            let identity = CatalogIdentity::read(&path).unwrap();
            assert!(set_aside(&path, "2026-12-08", &identity).unwrap().exists());
        }
    }

    #[test]
    fn worker_replaces_the_waiting_request_with_the_latest() {
        let dir = TestDir::new();
        let path = dir.catalog(Vec::new());
        let (wake, woke) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (started, active) = mpsc::channel();
        let (queries, thread) =
            CatalogQueries::start_gated(Box::new(move || wake.send(()).unwrap()), gate, started);

        queries.send(query(path.clone(), 1, 10));
        active.recv_timeout(TIMEOUT).unwrap();
        queries.send(query(path.clone(), 2, 20));
        queries.send(query(path, 3, 30));

        for expected in [(1, 10), (3, 30)] {
            release.send(()).unwrap();
            woke.recv_timeout(TIMEOUT).unwrap();
            let answer = query_answer(&queries);
            assert_eq!((answer.tab, answer.number), expected);
            assert!(answer.result.is_ok());
        }
        active.recv_timeout(TIMEOUT).unwrap();
        assert!(matches!(
            active.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        drop(queries);
        join_worker(thread);
        assert!(woke.try_recv().is_err());
    }

    fn answered_search() -> CatalogSearch {
        CatalogSearch {
            id: 5,
            request: 3,
            answered: 3,
            ..CatalogSearch::default()
        }
    }

    const INTERVAL: Duration = Duration::from_secs(2);

    #[test]
    fn a_follow_is_due_only_after_a_change_and_not_while_one_is_in_flight() {
        let now = Instant::now();
        let mut search = answered_search();
        assert_eq!(search.follow_wait(now, INTERVAL), None);
        search.follow_changed();
        assert_eq!(search.follow_wait(now, INTERVAL), Some(Duration::ZERO));
        search.follow_sending();
        assert_eq!(search.follow_wait(now, INTERVAL), None);
        // A change while the follow runs makes the next one due, sent only after its answer.
        search.follow_changed();
        assert_eq!(search.follow_wait(now, INTERVAL), None);
        search.follow_came(now, false);
        assert_eq!(search.follow_wait(now, INTERVAL), Some(INTERVAL));
    }

    #[test]
    fn a_follow_waits_the_interval_after_the_tabs_answer() {
        let answered = Instant::now();
        let mut search = answered_search();
        search.query_came(answered);
        search.follow_changed();
        let wait = |at: Duration| search.follow_wait(answered + at, INTERVAL);
        assert_eq!(wait(Duration::ZERO), Some(INTERVAL));
        assert_eq!(
            wait(Duration::from_millis(500)),
            Some(Duration::from_millis(1500))
        );
        assert_eq!(wait(INTERVAL), Some(Duration::ZERO));
        assert_eq!(wait(Duration::from_secs(10)), Some(Duration::ZERO));
        // An interval of 0 (the test fixture's) sends at once.
        assert_eq!(
            search.follow_wait(answered, Duration::ZERO),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn a_users_query_replaces_a_due_follow_and_none_goes_until_it_answers() {
        let now = Instant::now();
        let mut search = answered_search();
        search.follow_changed();
        // The user's query raises the request number and replaces the due follow.
        search.request += 1;
        search.follow_replaced();
        assert_eq!(search.follow_wait(now, INTERVAL), None);
        // A change while the user's query runs waits for its answer.
        search.follow_changed();
        assert_eq!(search.follow_wait(now, INTERVAL), None);
        search.answered = search.request;
        search.query_came(now);
        assert_eq!(search.follow_wait(now, INTERVAL), Some(INTERVAL));
        // A follow the worker dropped for the user's query is no longer in flight.
        search.follow_sending();
        search.follow_dropped();
        search.follow_changed();
        assert_eq!(
            search.follow_wait(now + INTERVAL, INTERVAL),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn after_an_error_answer_the_follow_is_due_again_after_the_interval() {
        let now = Instant::now();
        let mut search = answered_search();
        search.follow_changed();
        search.follow_sending();
        search.follow_came(now, true);
        assert_eq!(search.follow_wait(now, INTERVAL), Some(INTERVAL));
        assert_eq!(
            search.follow_wait(now + INTERVAL, INTERVAL),
            Some(Duration::ZERO)
        );
        // A good answer leaves nothing due.
        search.follow_sending();
        search.follow_came(now, false);
        assert_eq!(search.follow_wait(now + INTERVAL, INTERVAL), None);
    }

    #[test]
    fn after_a_drop_the_answer_on_its_way_is_thrown_away_and_the_follow_is_due_again() {
        let now = Instant::now();
        let mut search = answered_search();
        // A drop with no follow in flight: one is due, nothing is thrown away.
        search.follow_after_drop();
        assert_eq!(search.follow_wait(now, INTERVAL), Some(Duration::ZERO));
        search.follow_sending();
        // A drop while the follow is on its way: its answer is thrown away when it comes.
        search.follow_after_drop();
        assert_eq!(search.follow_wait(now, INTERVAL), None);
        assert!(search.follow_thrown_away(now));
        assert!(!search.follow_sent);
        assert_eq!(search.follow_wait(now, INTERVAL), Some(INTERVAL));
        assert_eq!(
            search.follow_wait(now + INTERVAL, INTERVAL),
            Some(Duration::ZERO)
        );
        // The next answer is kept.
        search.follow_sending();
        assert!(!search.follow_thrown_away(now));
        search.follow_came(now, false);
        assert_eq!(search.follow_wait(now + INTERVAL, INTERVAL), None);
        // A follow the worker dropped for a user's query leaves nothing to throw away.
        search.follow_sending();
        search.follow_after_drop();
        search.follow_dropped();
        assert!(!search.follow_thrown_away(now));
    }

    fn follow(path: PathBuf, tab: u64, number: u64, keys: CatalogKeys) -> CatalogRequest {
        CatalogRequest::Query(QueryRequest {
            follow: Some(keys),
            ..request(path, tab, number)
        })
    }

    #[test]
    fn a_users_query_replaces_the_waiting_follow_of_its_tab_in_the_worker() {
        let dir = TestDir::new();
        let path = dir.catalog(Vec::new());
        let (wake, woke) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (started, active) = mpsc::channel();
        let (queries, thread) =
            CatalogQueries::start_gated(Box::new(move || wake.send(()).unwrap()), gate, started);
        queries.send(query(path.clone(), 9, 1));
        active
            .recv_timeout(TIMEOUT)
            .expect("the first query starts");
        queries.send(follow(path.clone(), 1, 4, CatalogKeys::default()));
        queries.send(follow(path.clone(), 2, 6, CatalogKeys::default()));
        assert!(queries.cancel_follow(1));
        assert!(!queries.cancel_follow(1));
        queries.send(query(path, 1, 5));
        let mut answers = Vec::new();
        for _ in 0..3 {
            release.send(()).unwrap();
            woke.recv_timeout(TIMEOUT)
                .unwrap_or_else(|error| panic!("an answer after {answers:?}: {error}"));
            let answer = query_answer(&queries);
            assert!(answer.result.is_ok());
            answers.push((answer.tab, answer.number, answer.follow));
        }
        assert_eq!(answers, [(9, 1, false), (1, 5, false), (2, 6, true)]);
        drop(queries);
        join_worker(thread);
    }

    #[test]
    fn a_follow_answer_names_the_left_out_images_that_are_missing() {
        let dir = TestDir::new();
        let path = dir.catalog(vec![
            image("disk", "listed.jpg"),
            image("disk", "missing.jpg"),
            Change::SetMissing {
                volume_key: "disk".into(),
                folder: "photos".into(),
                file_name: "missing.jpg".into(),
                missing: true,
            },
        ]);
        let row = |name| ("disk", "photos", name, CatalogEntry::default());
        let tab = crate::catalog_tab::catalog_files_for_test(&[
            row("missing.jpg"),
            row("gone.jpg"),
            row("listed.jpg"),
        ]);
        let (wake, woke) = mpsc::channel();
        let queries = CatalogQueries::start(Box::new(move || wake.send(()).unwrap())).unwrap();
        queries.send(CatalogRequest::Query(QueryRequest {
            kind: CatalogKind::AllPhotos,
            follow: Some(tab.catalog_keys()),
            ..request(path, 3, 7)
        }));
        woke.recv_timeout(TIMEOUT).expect("the follow answer");
        let answer = query_answer(&queries);
        assert!(answer.follow);
        let (files, _, _) = answer.result.unwrap();
        let listed: Vec<_> = (0..files.files.len())
            .filter_map(|index| Some(files.files.catalog_identity(index)?.file_name.to_owned()))
            .collect();
        assert_eq!(listed, ["listed.jpg"]);
        let kept: Vec<_> = answer
            .kept_missing
            .iter()
            .map(|key| key.file_name.as_str())
            .collect();
        assert_eq!(kept, ["missing.jpg"]);
    }

    #[test]
    fn details_answer_the_requested_keys_in_order_including_a_removed_image() {
        let dir = TestDir::new();
        let path = dir.catalog(vec![image("disk", "a.jpg"), image("disk", "b.jpg")]);
        let key = |name: &str| HitKey {
            volume_key: "disk".into(),
            folder: "photos".into(),
            file_name: name.into(),
        };
        let keys = vec![key("b.jpg"), key("a.jpg"), key("b.jpg")];
        let writer = Writer::start(&path).unwrap();
        let removed = key("a.jpg");
        writer
            .write(vec![Change::Remove {
                volume_key: removed.volume_key,
                folder: removed.folder,
                file_name: removed.file_name,
            }])
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        writer.close().unwrap();
        let (wake, woke) = mpsc::channel();
        let queries = CatalogQueries::start(Box::new(move || wake.send(()).unwrap())).unwrap();
        queries.send(CatalogRequest::Details {
            path,
            tab: 4,
            number: 12,
            keys: keys.clone(),
        });
        woke.recv_timeout(TIMEOUT)
            .expect("details answer for the requested keys");
        let Some(CatalogAnswer::Details {
            tab,
            number,
            result,
        }) = queries.try_recv()
        else {
            panic!("expected a details answer");
        };
        assert_eq!((tab, number), (4, 12));
        let (answered, details): (Vec<_>, Vec<_>) = result.unwrap().into_iter().unzip();
        assert_eq!(answered, keys);
        assert!(details[0].is_some());
        assert_eq!(details[0], details[2]);
        assert!(details[1].is_none());
    }

    #[test]
    fn details_from_an_older_query_no_longer_match_the_tab() {
        let mut search = CatalogSearch {
            id: 8,
            request: 12,
            answered: 12,
            ..Default::default()
        };
        assert!(details_match(&search, 8, 12));
        search.request = 13;
        assert!(!details_match(&search, 8, 12));
        search.answered = 13;
        assert!(!details_match(&search, 8, 12));
        assert!(details_match(&search, 8, 13));
    }

    #[test]
    fn newer_waiting_details_replace_the_same_tabs_request_behind_the_query() {
        let dir = TestDir::new();
        let path = dir.catalog(Vec::new());
        let (wake, woke) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (started, active) = mpsc::channel();
        let (queries, thread) =
            CatalogQueries::start_gated(Box::new(move || wake.send(()).unwrap()), gate, started);
        queries.send(query(path.clone(), 1, 1));
        active.recv_timeout(TIMEOUT).expect("initial query starts");
        for (tab, number) in [(2, 1), (3, 5), (2, 2)] {
            queries.send(CatalogRequest::Details {
                path: path.clone(),
                tab,
                number,
                keys: vec![],
            });
        }
        queries.send(query(path, 1, 2));
        for number in [1, 2] {
            release.send(()).unwrap();
            woke.recv_timeout(TIMEOUT)
                .expect("query answers before waiting details");
            assert_eq!(query_answer(&queries).number, number);
        }
        for expected in [(2, 2), (3, 5)] {
            release.send(()).unwrap();
            woke.recv_timeout(TIMEOUT).expect("waiting details answer");
            let answer = queries.try_recv();
            assert!(
                matches!(answer, Some(CatalogAnswer::Details { tab, number, result: Ok(_) })
                if (tab, number) == expected),
                "{answer:?}"
            );
        }
        drop(queries);
        join_worker(thread);
    }

    #[test]
    fn worker_answers_with_an_error_when_the_file_is_not_a_catalog() {
        let dir = TestDir::new();
        let path = dir.0.join("unrelated.txt");
        fs::write(&path, "This is not a catalog.\n".repeat(100)).unwrap();
        let (wake, woke) = mpsc::channel();
        let queries = CatalogQueries::start(Box::new(move || wake.send(()).unwrap())).unwrap();
        queries.send(query(path, 8, 2));
        woke.recv_timeout(TIMEOUT).unwrap();
        let answer = query_answer(&queries);
        assert_eq!((answer.tab, answer.number), (8, 2));
        assert!(answer.result.is_err());
    }

    #[test]
    fn value_count_requests_are_all_answered_with_their_fields_after_a_waiting_query() {
        let dir = TestDir::new();
        let path = dir.catalog(vec![
            image_with_keywords("unique", "a.jpg", &["Fiskgjuse"]),
            image_with_keywords("absent", "b.jpg", &["fiskgjuse", "Örn"]),
        ]);
        let (wake, woke) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (started, active) = mpsc::channel();
        let (queries, thread) =
            CatalogQueries::start_gated(Box::new(move || wake.send(()).unwrap()), gate, started);

        queries.send(query(path.clone(), 1, 10));
        active.recv_timeout(TIMEOUT).unwrap();
        for (field, number) in [(Field::Keywords, 1), (Field::City, 2)] {
            queries.send(CatalogRequest::ValueCounts {
                field,
                path: path.clone(),
                kind: CatalogKind::AllPhotos,
                number,
            });
        }
        queries.send(query(path.clone(), 2, 20));

        let order = receive(&queries, &release, &woke, 4);
        assert_eq!(
            order,
            [
                Err(10),
                Err(20),
                Ok((
                    Field::Keywords,
                    1,
                    vec![("Fiskgjuse".to_owned(), 2), ("Örn".to_owned(), 1)]
                )),
                Ok((Field::City, 2, Vec::new())),
            ]
        );
        drop(queries);
        drop(release);
        join_worker(thread);
    }

    #[test]
    fn a_value_count_request_already_waiting_takes_the_newer_number() {
        let dir = TestDir::new();
        let path = dir.catalog(vec![image_with_keywords("unique", "a.jpg", &["Fiskgjuse"])]);
        let other_dir = TestDir::new();
        let other = other_dir.catalog(Vec::new());
        let (wake, woke) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (started, active) = mpsc::channel();
        let (queries, thread) =
            CatalogQueries::start_gated(Box::new(move || wake.send(()).unwrap()), gate, started);

        queries.send(query(path.clone(), 1, 10));
        active.recv_timeout(TIMEOUT).unwrap();
        for (field, path, number) in [
            (Field::Keywords, &path, 1),
            (Field::Keywords, &path, 2),
            // Another catalog's request for the same field is its own.
            (Field::Keywords, &other, 3),
        ] {
            queries.send(CatalogRequest::ValueCounts {
                field,
                path: path.clone(),
                kind: CatalogKind::AllPhotos,
                number,
            });
        }

        let order = receive(&queries, &release, &woke, 3);
        assert_eq!(
            order,
            [
                Err(10),
                Ok((Field::Keywords, 2, vec![("Fiskgjuse".to_owned(), 1)])),
                Ok((Field::Keywords, 3, Vec::new())),
            ]
        );
        // The two later requests started; no fourth one waits.
        for _ in 0..2 {
            active.recv_timeout(TIMEOUT).unwrap();
        }
        assert!(matches!(
            active.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        drop(queries);
        drop(release);
        join_worker(thread);
    }

    #[test]
    fn dropping_waiting_counts_keeps_the_running_query_and_allows_new_counts() {
        let dir = TestDir::new();
        let Change::Upsert(mut other_folder) = image_with_keywords("disk", "b.jpg", &["Owl"])
        else {
            panic!("expected an image record");
        };
        other_folder.folder = "photos2".into();
        let path = dir.catalog(vec![
            image_with_keywords("disk", "a.jpg", &["Hawk"]),
            Change::Upsert(other_folder),
        ]);
        let (wake, woke) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (started, active) = mpsc::channel();
        let (queries, thread) =
            CatalogQueries::start_gated(Box::new(move || wake.send(()).unwrap()), gate, started);
        let folder_kind = |folder: &str| CatalogKind::Folder {
            volume_key: "disk".into(),
            folder: folder.into(),
            name: folder.into(),
        };

        queries.send(query(path.clone(), 1, 10));
        active.recv_timeout(TIMEOUT).unwrap();
        for (field, number) in [(Field::Keywords, 1), (Field::City, 2)] {
            queries.send(CatalogRequest::ValueCounts {
                field,
                path: path.clone(),
                kind: folder_kind("photos"),
                number,
            });
        }
        queries.drop_waiting_counts();
        queries.send(query(path.clone(), 2, 20));
        queries.send(CatalogRequest::ValueCounts {
            field: Field::Keywords,
            path,
            kind: folder_kind("photos2"),
            number: 3,
        });

        assert_eq!(
            receive(&queries, &release, &woke, 3),
            [
                Err(10),
                Err(20),
                Ok((Field::Keywords, 3, vec![("Owl".into(), 1)])),
            ]
        );
        for _ in 0..2 {
            active.recv_timeout(TIMEOUT).unwrap();
        }
        assert!(matches!(
            active.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        drop(queries);
        drop(release);
        join_worker(thread);
    }

    #[test]
    fn value_count_requests_for_different_folders_wait_separately() {
        let dir = TestDir::new();
        let Change::Upsert(mut other_folder) = image_with_keywords("disk", "b.jpg", &["Owl"])
        else {
            panic!("expected an image record");
        };
        other_folder.folder = "photos2".into();
        let path = dir.catalog(vec![
            image_with_keywords("disk", "a.jpg", &["Hawk"]),
            Change::Upsert(other_folder),
        ]);
        let (wake, woke) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (started, active) = mpsc::channel();
        let (queries, thread) =
            CatalogQueries::start_gated(Box::new(move || wake.send(()).unwrap()), gate, started);

        queries.send(query(path.clone(), 1, 10));
        active.recv_timeout(TIMEOUT).unwrap();
        for (folder, number) in [("photos", 1), ("photos2", 2)] {
            queries.send(CatalogRequest::ValueCounts {
                field: Field::Keywords,
                path: path.clone(),
                kind: CatalogKind::Folder {
                    volume_key: "disk".into(),
                    folder: folder.into(),
                    name: folder.into(),
                },
                number,
            });
        }

        assert_eq!(
            receive(&queries, &release, &woke, 3),
            [
                Err(10),
                Ok((Field::Keywords, 1, vec![("Hawk".into(), 1)])),
                Ok((Field::Keywords, 2, vec![("Owl".into(), 1)])),
            ]
        );
        drop(queries);
        drop(release);
        join_worker(thread);
    }

    #[test]
    fn a_month_value_count_request_counts_only_that_month() {
        let dir = TestDir::new();
        let path = dir.catalog(
            [
                ("march.jpg", "Hawk", 1_709_251_200),
                ("april.jpg", "Owl", 1_711_929_600),
            ]
            .map(|(name, keyword, seconds)| {
                let Change::Upsert(mut image) = image_with_keywords("disk", name, &[keyword])
                else {
                    panic!("expected an image record");
                };
                image.capture_time = Some(seconds);
                Change::Upsert(image)
            })
            .into(),
        );
        let answer = run_request(CatalogRequest::ValueCounts {
            field: Field::Keywords,
            path,
            kind: CatalogKind::Month {
                year: 2024,
                month: 3,
            },
            number: 1,
        });
        let CatalogAnswer::ValueCounts {
            field,
            number,
            result,
        } = answer
        else {
            panic!("expected value counts");
        };
        assert_eq!((field, number), (Field::Keywords, 1));
        assert_eq!(result.unwrap(), [("Hawk".into(), 1)]);
    }

    #[test]
    fn library_refresh_coalesces_in_its_own_slot_behind_queries_and_counts() {
        let dir = TestDir::new();
        let path = dir.catalog(Vec::new());
        let (wake, woke) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (started, active) = mpsc::channel();
        let (queries, thread) =
            CatalogQueries::start_gated(Box::new(move || wake.send(()).unwrap()), gate, started);

        queries.send(query(path.clone(), 1, 10));
        active.recv_timeout(TIMEOUT).unwrap();
        queries.send(CatalogRequest::Library {
            path: path.clone(),
            number: 1,
        });
        queries.send(CatalogRequest::ValueCounts {
            field: Field::City,
            path: path.clone(),
            kind: CatalogKind::AllPhotos,
            number: 2,
        });
        queries.send(query(path.clone(), 2, 20));
        queries.send(CatalogRequest::Library { path, number: 3 });

        assert_eq!(
            receive(&queries, &release, &woke, 3),
            [Err(10), Err(20), Ok((Field::City, 2, Vec::new()))]
        );
        release.send(()).unwrap();
        woke.recv_timeout(TIMEOUT).unwrap();
        let Some(CatalogAnswer::Library { number, result }) = queries.try_recv() else {
            panic!("expected the library answer");
        };
        assert_eq!(number, 3);
        assert_eq!(result.unwrap()[0].text, "All Photos");
        for _ in 0..3 {
            active.recv_timeout(TIMEOUT).unwrap();
        }
        assert!(matches!(
            active.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        drop(queries);
        drop(release);
        join_worker(thread);
    }

    type Received = Result<(Field, u64, Vec<(String, u64)>), u64>;

    /// Releases the gated worker `count` times and lists its answers: a query by its number,
    /// value counts by field, number and counts.
    fn receive(
        queries: &CatalogQueries,
        release: &Sender<()>,
        woke: &Receiver<()>,
        count: usize,
    ) -> Vec<Received> {
        (0..count)
            .map(|_| {
                release.send(()).unwrap();
                woke.recv_timeout(TIMEOUT).unwrap();
                match queries.try_recv().unwrap() {
                    CatalogAnswer::Query(answer) => {
                        assert!(answer.result.is_ok());
                        Err(answer.number)
                    }
                    CatalogAnswer::ValueCounts {
                        field,
                        number,
                        result,
                    } => Ok((field, number, result.unwrap())),
                    other => panic!("unexpected answer: {other:?}"),
                }
            })
            .collect()
    }

    fn collection_count(number: u64) -> CollectionCount {
        use rawstride_core::rating_filter::{StarCondition, StarFilter};
        use rawstride_core::smart_collection::{Match, Rule, RuleSet};

        let rule = Rule::Rating(StarFilter::Stars(5), StarCondition::Exactly);
        CollectionCount {
            number,
            sets: [RuleSet::new(Match::None, vec![rule]).unwrap()].into(),
            programs: Vec::new(),
            show_exports: false,
        }
    }

    #[test]
    fn a_collections_number_waits_behind_every_request_and_is_not_among_the_value_counts() {
        let dir = TestDir::new();
        let path = dir.catalog(vec![image("disk", "a.jpg"), image("disk", "b.jpg")]);
        let (wake, woke) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (started, active) = mpsc::channel();
        let (queries, thread) =
            CatalogQueries::start_gated(Box::new(move || wake.send(()).unwrap()), gate, started);
        queries.send(query(path.clone(), 1, 1));
        active
            .recv_timeout(TIMEOUT)
            .expect("the first query starts");
        // Sent before all the others.
        queries.send(CatalogRequest::CollectionNumber {
            path: path.clone(),
            count: collection_count(7),
        });
        queries.send(CatalogRequest::Library {
            path: path.clone(),
            number: 2,
        });
        let values = || CatalogRequest::ValueCounts {
            field: Field::City,
            path: path.clone(),
            kind: CatalogKind::AllPhotos,
            number: 3,
        };
        queries.send(values());
        queries.drop_waiting_counts();
        queries.send(values());
        queries.send(follow(path.clone(), 4, 4, CatalogKeys::default()));
        queries.send(CatalogRequest::Details {
            path: path.clone(),
            tab: 5,
            number: 5,
            keys: Vec::new(),
        });
        queries.send(query(path.clone(), 6, 6));

        let mut order = Vec::new();
        for _ in 0..7 {
            release.send(()).unwrap();
            woke.recv_timeout(TIMEOUT)
                .unwrap_or_else(|error| panic!("an answer after {order:?}: {error}"));
            order.push(match queries.try_recv().unwrap() {
                CatalogAnswer::Query(answer) if answer.follow => "follow",
                CatalogAnswer::Query(_) => "query",
                CatalogAnswer::Details { .. } => "details",
                CatalogAnswer::ValueCounts { .. } => "values",
                CatalogAnswer::Library { .. } => "library",
                CatalogAnswer::CollectionNumber { number, result } => {
                    assert_eq!((number, result.unwrap()), (7, 2));
                    "collection"
                }
                other => panic!("unexpected answer: {other:?}"),
            });
        }
        assert_eq!(
            order,
            [
                "query",
                "query",
                "details",
                "follow",
                "values",
                "library",
                "collection"
            ]
        );
        drop(queries);
        drop(release);
        join_worker(thread);
    }

    #[test]
    fn a_dropped_collection_count_tells_whether_it_was_waiting() {
        let dir = TestDir::new();
        let path = dir.catalog(Vec::new());
        let (wake, woke) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (started, active) = mpsc::channel();
        let (queries, thread) =
            CatalogQueries::start_gated(Box::new(move || wake.send(()).unwrap()), gate, started);
        let send = |number| {
            queries.send(CatalogRequest::CollectionNumber {
                path: path.clone(),
                count: collection_count(number),
            });
        };
        assert!(!queries.drop_waiting_collection());
        send(1);
        active.recv_timeout(TIMEOUT).expect("the first count runs");
        // The running one is not dropped and still answers.
        assert!(!queries.drop_waiting_collection());
        send(2);
        assert!(queries.drop_waiting_collection());
        assert!(!queries.drop_waiting_collection());
        send(3);
        for expected in [1, 3] {
            release.send(()).unwrap();
            woke.recv_timeout(TIMEOUT)
                .unwrap_or_else(|error| panic!("the answer to count {expected}: {error}"));
            let answer = queries.try_recv();
            assert!(
                matches!(answer, Some(CatalogAnswer::CollectionNumber { number, result: Ok(0) })
                    if number == expected),
                "{answer:?}"
            );
        }
        drop(queries);
        drop(release);
        join_worker(thread);
    }

    /// Runs a request that nothing stops.
    fn run_request(request: CatalogRequest) -> CatalogAnswer {
        super::run_request(request, &ReadStop::default(), &Inbox::default(), |_| {})
            .expect("only a stopped count gets no answer")
    }

    /// A worker that the test holds in each count, once its file is open, until `go_on`. With
    /// `held_before` it is held before each request too, until `next`.
    struct HeldWorker {
        queries: CatalogQueries,
        thread: JoinHandle<()>,
        begun: Receiver<()>,
        go_on: Sender<()>,
        next: Sender<()>,
    }

    impl HeldWorker {
        fn start(held_before: bool) -> Self {
            let (begin, begun) = mpsc::channel();
            let (go_on, may_go_on) = mpsc::channel::<()>();
            let (next, may_begin) = mpsc::channel::<()>();
            let (queries, thread) = CatalogQueries::spawn(
                Box::new(|| {}),
                move || !held_before || may_begin.recv().is_ok(),
                move |_| {
                    let _ = begin.send(());
                    let _ = may_go_on.recv();
                },
            )
            .unwrap();
            Self {
                queries,
                thread,
                begun,
                go_on,
                next,
            }
        }

        fn send_count(&self, path: &Path, number: u64) {
            self.queries.send(CatalogRequest::CollectionNumber {
                path: path.into(),
                count: count_with_export(number),
            });
        }

        /// Waits until a count has the file open.
        fn wait_begun(&self) {
            self.begun.recv_timeout(TIMEOUT).unwrap_or_else(|error| {
                panic!("a count opens its file: {error}; {:?}", self.queries.inbox)
            });
        }

        fn wait_pending(&self, what: &str, is_so: impl Fn(&Pending) -> bool) {
            let deadline = Instant::now() + TIMEOUT;
            while !is_so(&self.queries.inbox.pending.lock().unwrap()) {
                assert!(
                    Instant::now() < deadline,
                    "waited for {what}; {:?}",
                    self.queries.inbox
                );
                thread::yield_now();
            }
        }

        fn answer(&self, what: &str) -> CatalogAnswer {
            self.queries
                .answers
                .recv_timeout(TIMEOUT)
                .unwrap_or_else(|error| {
                    panic!("the answer to {what}: {error}; {:?}", self.queries.inbox)
                })
        }

        fn assert_count(&self, expected: u64, images: &Result<u64, CatalogError>) {
            let answer = self.answer("the count");
            assert!(
                matches!(&answer, CatalogAnswer::CollectionNumber { number, result }
                    if *number == expected && result == images),
                "count {expected} with {images:?}, not {answer:?}"
            );
        }

        /// Nothing more was to come: the answer to a request sent now is the next one.
        fn assert_no_more_answers(&self, path: &Path) {
            self.queries.send(library(path));
            assert_right(&self.answer("the library"), "library");
        }

        fn end(self) {
            drop(self.queries);
            drop(self.go_on);
            drop(self.next);
            join_worker(self.thread);
        }
    }

    /// Three images: a.jpg, its confirmed export b.jpg, which the number leaves out, and c.jpg.
    fn catalog_with_export(dir: &TestDir) -> PathBuf {
        dir.catalog(vec![
            image_with_keywords("disk", "a.jpg", &["Hawk"]),
            image("disk", "b.jpg"),
            image("disk", "c.jpg"),
            Change::SetLinks {
                volume_key: "disk".into(),
                folder: "photos".into(),
                file_name: "a.jpg".into(),
                links: vec![rawstride_catalog::EditorLink {
                    position: 0,
                    program: "Editor".into(),
                    edit_file: None,
                    edit_mtime_ns: None,
                    export_file: Some("b.jpg".into()),
                    export_mtime_ns: Some(1),
                }],
            },
            Change::SetPreservedName {
                volume_key: "disk".into(),
                folder: "photos".into(),
                file_name: "b.jpg".into(),
                name: "a.jpg".into(),
            },
        ])
    }

    /// Counts the images of `catalog_with_export` with more than one statement.
    fn count_with_export(number: u64) -> CollectionCount {
        CollectionCount {
            programs: vec![crate::settings::ExternalProgram {
                name: "Editor".into(),
                path: "editor.exe".into(),
                profile: crate::editor_profile::dxo_photolab_profile(),
            }],
            ..collection_count(number)
        }
    }

    fn library(path: &Path) -> CatalogRequest {
        CatalogRequest::Library {
            path: path.into(),
            number: 1,
        }
    }

    /// Each kind of request that the user makes, with the name `assert_right` knows it by.
    fn users_requests(path: &Path) -> [(&'static str, CatalogRequest); 5] {
        let keys = vec![HitKey {
            volume_key: "disk".into(),
            folder: "photos".into(),
            file_name: "a.jpg".into(),
        }];
        [
            ("query", query(path.into(), 1, 1)),
            (
                "details",
                CatalogRequest::Details {
                    path: path.into(),
                    tab: 1,
                    number: 1,
                    keys: keys.clone(),
                },
            ),
            (
                "partners",
                CatalogRequest::Partners {
                    path: path.into(),
                    number: 1,
                    keys,
                },
            ),
            (
                "values",
                CatalogRequest::ValueCounts {
                    field: Field::Keywords,
                    path: path.into(),
                    kind: CatalogKind::AllPhotos,
                    number: 1,
                },
            ),
            (
                "folder",
                CatalogRequest::FolderImages {
                    path: path.into(),
                    volume_key: "disk".into(),
                    folder: "photos".into(),
                },
            ),
        ]
    }

    /// The answer to the request `name`, right for `catalog_with_export`.
    fn assert_right(answer: &CatalogAnswer, name: &str) {
        let right = match answer {
            CatalogAnswer::Query(answer) => {
                name == if answer.follow { "follow" } else { "query" }
                    && matches!(&answer.result, Ok((files, 0, 0)) if files.files.len() == 3)
            }
            CatalogAnswer::Details { result, .. } => {
                name == "details" && matches!(result.as_deref(), Ok([(_, Some(_))]))
            }
            CatalogAnswer::Partners { result, .. } => {
                name == "partners" && matches!(result.as_deref(), Ok([(_, Some(_))]))
            }
            CatalogAnswer::ValueCounts { result, .. } => {
                name == "values" && *result == Ok(vec![("Hawk".into(), 1)])
            }
            CatalogAnswer::FolderImages { result, .. } => name == "folder" && *result == Ok(3),
            CatalogAnswer::Library { result, .. } => {
                name == "library"
                    && matches!(result.as_deref(), Ok([first, ..]) if first.text == "All Photos")
            }
            CatalogAnswer::CollectionNumber { .. } => false,
        };
        assert!(right, "expected the right answer to {name}, got {answer:?}");
    }

    #[test]
    fn a_running_count_gives_way_to_each_of_the_users_requests() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let worker = HeldWorker::start(false);
        for (number, (name, request)) in (1..).zip(users_requests(&path)) {
            worker.send_count(&path, number);
            worker.wait_begun();
            worker.queries.send(request);
            worker.go_on.send(()).unwrap();
            assert_right(&worker.answer(name), name);
            worker.wait_begun();
            worker.go_on.send(()).unwrap();
            worker.assert_count(number, &Ok(2));
            worker.assert_no_more_answers(&path);
        }
        worker.end();
    }

    /// c.jpg is found by two of the rules, and b.jpg, found by another than a.jpg, is its export.
    #[test]
    fn a_groups_count_gives_way_to_a_search_and_counts_each_image_once() {
        use rawstride_core::smart_collection::{Match, Rule, RuleSet};

        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let set = |mode, texts: &[&str]| {
            let rules = texts.iter().map(|text| Rule::AnyText((*text).into()));
            RuleSet::new(mode, rules.collect()).unwrap()
        };
        let sets = [
            set(Match::All, &["a.jpg"]),
            set(Match::Any, &["b.jpg", "c.jpg"]),
            set(Match::All, &["c.jpg"]),
        ];
        let worker = HeldWorker::start(false);
        for (number, (sets, images)) in (1..).zip([(&sets[..], 2), (&sets[1..], 2), (&[], 0)]) {
            worker.queries.send(CatalogRequest::CollectionNumber {
                path: path.clone(),
                count: CollectionCount {
                    sets: sets.into(),
                    ..count_with_export(number)
                },
            });
            worker.wait_begun();
            worker.queries.send(query(path.clone(), 1, 1));
            worker.go_on.send(()).unwrap();
            assert_right(&worker.answer("the query"), "query");
            worker.wait_begun();
            worker.go_on.send(()).unwrap();
            worker.assert_count(number, &Ok(images));
            worker.assert_no_more_answers(&path);
        }
        worker.end();
    }

    #[test]
    fn a_search_ends_a_count_that_would_read_on_and_goes_before_it() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let (begin, begun) = mpsc::channel();
        let resting = Arc::new(AtomicBool::new(false));
        let user_rests = Arc::clone(&resting);
        let (queries, thread) = CatalogQueries::spawn(
            Box::new(|| {}),
            || true,
            move |reader| {
                let _ = begin.send(());
                // Until it is stopped, or the user rests.
                while !user_rests.load(Ordering::SeqCst) && reader.image_count().is_ok() {}
            },
        )
        .unwrap();
        let answer = |what: &str| {
            queries
                .answers
                .recv_timeout(TIMEOUT)
                .unwrap_or_else(|error| panic!("{what}: {error}; {:?}", queries.inbox))
        };
        queries.send(CatalogRequest::CollectionNumber {
            path: path.clone(),
            count: count_with_export(1),
        });
        for round in 0..50 {
            begun
                .recv_timeout(TIMEOUT)
                .unwrap_or_else(|error| panic!("the count begins in round {round}: {error}"));
            queries.send(query(path.clone(), 1, round));
            assert_right(&answer("the query"), "query");
        }
        resting.store(true, Ordering::SeqCst);
        let answer = answer("the count");
        assert!(
            matches!(
                answer,
                CatalogAnswer::CollectionNumber {
                    number: 1,
                    result: Ok(2)
                }
            ),
            "{answer:?}"
        );
        drop(queries);
        join_worker(thread);
    }

    #[test]
    fn a_search_never_waits_beside_a_count_that_is_not_stopped() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let worker = HeldWorker::start(false);
        let inbox = Arc::clone(&worker.queries.inbox);
        let sent = Arc::new(AtomicBool::new(false));
        let all_sent = Arc::clone(&sent);
        // Looks into the inbox whenever its lock is free.
        let watcher = thread::spawn(move || {
            let mut beside = false;
            while !all_sent.load(Ordering::SeqCst) {
                let pending = inbox.pending.lock().unwrap();
                beside |= pending.query.is_some()
                    && (pending.running.as_ref()).is_some_and(|running| !running.stop.is_asked());
                drop(pending);
                thread::yield_now();
            }
            beside
        });
        for number in 1..=20 {
            worker.send_count(&path, number);
            worker.wait_begun();
            worker.queries.send(query(path.clone(), 1, 1));
            worker.go_on.send(()).unwrap();
            assert_right(&worker.answer("the query"), "query");
            worker.wait_begun();
            worker.go_on.send(()).unwrap();
            worker.assert_count(number, &Ok(2));
        }
        sent.store(true, Ordering::SeqCst);
        assert!(!watcher.join().unwrap());
        worker.end();
    }

    #[test]
    fn a_follow_query_and_a_library_refresh_do_not_stop_a_count() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let worker = HeldWorker::start(false);
        worker.send_count(&path, 1);
        worker.wait_begun();
        worker
            .queries
            .send(follow(path.clone(), 1, 1, CatalogKeys::default()));
        worker.queries.send(library(&path));
        worker.go_on.send(()).unwrap();
        worker.assert_count(1, &Ok(2));
        assert_right(&worker.answer("the follow query"), "follow");
        assert_right(&worker.answer("the library"), "library");
        assert!(worker.begun.try_recv().is_err(), "the count ran once");
        worker.end();
    }

    #[test]
    fn a_count_stopped_again_and_again_is_answered_once_when_the_user_rests() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let worker = HeldWorker::start(false);
        worker.send_count(&path, 1);
        for _ in 0..5 {
            worker.wait_begun();
            // Two stops of one count.
            for (_, request) in users_requests(&path).into_iter().take(2) {
                worker.queries.send(request);
            }
            worker.go_on.send(()).unwrap();
            assert_right(&worker.answer("the query"), "query");
            assert_right(&worker.answer("the details"), "details");
        }
        worker.wait_begun();
        worker.go_on.send(()).unwrap();
        worker.assert_count(1, &Ok(2));
        worker.assert_no_more_answers(&path);
        worker.end();
    }

    #[test]
    fn a_count_dropped_around_a_stop_does_not_open_the_file_again() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let worker = HeldWorker::start(false);
        let stopped = Err(CatalogError::Stopped);
        for (number, dropped_first) in [(1, true), (2, false)] {
            worker.send_count(&path, number);
            worker.wait_begun();
            if dropped_first {
                assert!(!worker.queries.drop_waiting_collection());
            }
            worker.queries.send(query(path.clone(), 1, 1));
            if !dropped_first {
                assert!(!worker.queries.drop_waiting_collection());
            }
            worker.go_on.send(()).unwrap();
            worker.assert_count(number, &stopped);
            assert_right(&worker.answer("the query"), "query");
            worker.assert_no_more_answers(&path);
            assert!(worker.begun.try_recv().is_err(), "count {number} ran once");
        }
        worker.send_count(&path, 3);
        worker.wait_begun();
        assert!(!worker.queries.drop_waiting_collection());
        worker.go_on.send(()).unwrap();
        worker.assert_count(3, &Ok(2));
        worker.end();
    }

    #[test]
    fn a_stopped_count_dropped_while_it_waits_again_gets_no_answer() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let worker = HeldWorker::start(true);
        worker.send_count(&path, 1);
        worker.next.send(()).unwrap();
        worker.wait_begun();
        worker.queries.send(query(path.clone(), 1, 1));
        worker.go_on.send(()).unwrap();
        // The worker is held before the query.
        worker.wait_pending("the stopped count to wait again", |pending| {
            pending.collection.is_some()
        });
        assert!(worker.queries.drop_waiting_collection());
        assert!(!worker.queries.drop_waiting_collection());
        worker.next.send(()).unwrap();
        assert_right(&worker.answer("the query"), "query");
        worker.next.send(()).unwrap();
        worker.assert_no_more_answers(&path);
        assert!(worker.begun.try_recv().is_err(), "the count ran once");
        worker.end();
    }

    #[test]
    fn a_stopped_count_waits_again_only_when_its_file_is_closed() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let renamed = dir.0.join("renamed.sqlite");
        let worker = HeldWorker::start(true);
        for number in 1..=20 {
            worker.send_count(&path, number);
            worker.next.send(()).unwrap();
            worker.wait_begun();
            worker.queries.send(query(path.clone(), 1, 1));
            worker.go_on.send(()).unwrap();
            worker.wait_pending("the stopped count to wait again", |pending| {
                pending.collection.is_some()
            });
            // Windows does not rename a file that SQLite has open.
            fs::rename(&path, &renamed).unwrap();
            fs::rename(&renamed, &path).unwrap();
            assert!(worker.queries.drop_waiting_collection());
            worker.next.send(()).unwrap();
            assert_right(&worker.answer("the query"), "query");
        }
        worker.end();
    }

    #[test]
    fn closing_the_worker_stops_a_count_and_does_not_wait_for_it() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let send = |queries: &CatalogQueries| {
            queries.send(CatalogRequest::CollectionNumber {
                path: path.clone(),
                count: count_with_export(1),
            });
        };

        // This count reads until it is stopped.
        let (begin, begun) = mpsc::channel();
        let (queries, thread) = CatalogQueries::spawn(
            Box::new(|| {}),
            || true,
            move |reader| {
                let _ = begin.send(());
                while reader.image_count().is_ok() {}
            },
        )
        .unwrap();
        send(&queries);
        begun.recv_timeout(TIMEOUT).expect("the count begins");
        let inbox = Arc::clone(&queries.inbox);
        drop(queries);
        join_worker(thread);
        assert!(inbox.pending.lock().unwrap().collection.is_none());

        // This one is held until the handle is gone.
        let HeldWorker {
            queries,
            thread,
            begun,
            go_on,
            next: _next,
        } = HeldWorker::start(false);
        send(&queries);
        begun.recv_timeout(TIMEOUT).expect("the held count begins");
        let (gone, closed) = mpsc::channel();
        let closing = thread::spawn(move || {
            drop(queries);
            let _ = gone.send(());
        });
        closed
            .recv_timeout(TIMEOUT)
            .expect("the handle is dropped while the count is held");
        closing.join().unwrap();
        go_on.send(()).unwrap();
        join_worker(thread);
    }

    #[test]
    fn a_stop_with_no_count_running_reaches_no_later_request() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let worker = HeldWorker::start(false);
        let own = [
            ("follow", follow(path.clone(), 1, 1, CatalogKeys::default())),
            ("library", library(&path)),
        ];
        let count = |number| {
            worker.send_count(&path, number);
            worker.wait_begun();
            worker.go_on.send(()).unwrap();
            worker.assert_count(number, &Ok(2));
        };
        // Before the first count, and after a count has ended.
        for (number, (name, request)) in (1..).zip(users_requests(&path).into_iter().chain(own)) {
            worker.queries.send(query(path.clone(), 1, 1));
            assert_right(&worker.answer("the query"), "query");
            worker.queries.send(request);
            assert_right(&worker.answer(name), name);
            count(number);
        }
        worker.queries.send(query(path.clone(), 1, 1));
        assert_right(&worker.answer("the query"), "query");
        count(100);
        worker.assert_no_more_answers(&path);
        worker.end();
    }

    #[test]
    fn a_count_stopped_at_any_moment_leaves_a_right_search_and_gets_its_number() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let (begin, begun) = mpsc::channel();
        let (queries, thread) = CatalogQueries::spawn(
            Box::new(|| {}),
            || true,
            move |_| {
                let _ = begin.send(());
            },
        )
        .unwrap();
        for number in 0..300_u64 {
            queries.send(CatalogRequest::CollectionNumber {
                path: path.clone(),
                count: count_with_export(number),
            });
            // Half of the stops come while the file is opened, the others while it is read.
            if number % 2 == 0 {
                begun.recv_timeout(TIMEOUT).expect("the count begins");
            }
            for _ in 0..number * 200 {
                std::hint::spin_loop();
            }
            queries.send(query(path.clone(), 1, number));
            let mut names = [(); 2].map(|()| {
                let answer = queries
                    .answers
                    .recv_timeout(TIMEOUT)
                    .unwrap_or_else(|error| {
                        panic!(
                            "two answers in round {number}: {error}; {:?}",
                            queries.inbox
                        )
                    });
                match answer {
                    CatalogAnswer::CollectionNumber {
                        number: counted,
                        result,
                    } => {
                        assert_eq!((counted, result), (number, Ok(2)));
                        "count"
                    }
                    answer => {
                        assert_right(&answer, "query");
                        "query"
                    }
                }
            });
            names.sort_unstable();
            assert_eq!(names, ["count", "query"], "round {number}");
            // Both have ended, so every beginning of this count is told.
            begun.try_iter().for_each(drop);
        }
        drop(queries);
        join_worker(thread);
    }

    #[test]
    fn a_stopped_count_is_told_apart_from_one_of_a_damaged_or_missing_file() {
        let dir = TestDir::new();
        let path = catalog_with_export(&dir);
        let damaged = dir.0.join("damaged.sqlite");
        fs::write(&damaged, vec![b'x'; 8192]).unwrap();
        let missing = dir.0.join("missing.sqlite");
        let worker = HeldWorker::start(true);
        // Each stop comes before the file is opened.
        for (number, file) in [(1, &damaged), (2, &missing), (3, &path)] {
            worker.send_count(file, number);
            worker.wait_pending("the count to be taken", |pending| pending.running.is_some());
            worker.queries.send(query(path.clone(), 1, 1));
            worker.next.send(()).unwrap();
            worker.next.send(()).unwrap();
            if number < 3 {
                let answer = worker.answer("the count that fails");
                let CatalogAnswer::CollectionNumber { result, .. } = &answer else {
                    panic!("expected the count's error, got {answer:?}");
                };
                match result {
                    Err(CatalogError::Damaged(_)) => assert_eq!(number, 1),
                    Err(CatalogError::Sqlite(_)) => assert_eq!(number, 2),
                    other => panic!("count {number}: {other:?}"),
                }
            }
            assert_right(&worker.answer("the query"), "query");
        }
        worker.next.send(()).unwrap();
        worker.go_on.send(()).unwrap();
        worker.wait_begun();
        worker.assert_count(3, &Ok(2));
        worker.end();
    }

    #[test]
    fn a_count_waits_again_only_when_its_own_stop_ended_it() {
        const STOPPED: Result<u64, CatalogError> = Err(CatalogError::Stopped);
        let path = PathBuf::from("catalog.sqlite");
        // Whether it is stopped, its result, what happens while it runs; whether it waits again.
        type Meanwhile = fn(&mut Pending);
        let nothing: Meanwhile = |_| {};
        let closed: Meanwhile = |pending| pending.closed = true;
        let newer: Meanwhile = |pending| {
            pending.collection = Some((PathBuf::new(), collection_count(2)));
        };
        let damaged = || Err(CatalogError::Damaged("a page".into()));
        for (index, (stopped, result, meanwhile, again)) in [
            (true, STOPPED, nothing, true),
            (true, Ok(3), nothing, false),
            (true, damaged(), nothing, false),
            (false, STOPPED, nothing, false),
            (true, STOPPED, closed, false),
            (true, STOPPED, newer, false),
        ]
        .into_iter()
        .enumerate()
        {
            let inbox = Inbox::default();
            inbox.pending.lock().unwrap().collection = Some((path.clone(), collection_count(1)));
            let Some((CatalogRequest::CollectionNumber { path, count }, stop)) = inbox.recv()
            else {
                panic!("the count is taken");
            };
            if stopped {
                stop.ask();
            }
            meanwhile(&mut inbox.pending.lock().unwrap());
            let had_newer = inbox.pending.lock().unwrap().collection.is_some();
            let answer = inbox.count_ended(path, count, result.clone());
            let pending = inbox.pending.lock().unwrap();
            assert!(pending.running.is_none(), "case {index}");
            let waiting = pending.collection.as_ref().map(|(_, count)| count.number);
            if again {
                assert!(answer.is_none(), "case {index}: {answer:?}");
                assert_eq!(waiting, Some(1), "case {index}");
            } else {
                assert!(
                    matches!(&answer, Some(CatalogAnswer::CollectionNumber { number: 1, result: given })
                        if *given == result),
                    "case {index}: {answer:?}"
                );
                assert_eq!(waiting, had_newer.then_some(2), "case {index}");
            }
        }
    }

    #[test]
    fn dropping_queries_stops_the_worker() {
        let (queries, thread) = CatalogQueries::spawn(Box::new(|| {}), || true, |_| {}).unwrap();
        drop(queries);
        join_worker(thread);
    }

    fn join_worker(thread: JoinHandle<()>) {
        let deadline = Instant::now() + TIMEOUT;
        while !thread.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(thread.is_finished(), "catalog query worker did not stop");
        thread.join().unwrap();
    }
}
