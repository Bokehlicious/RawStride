//! Catalog searches run on one worker, with only the newest waiting request kept.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use rawstride_catalog::{CatalogError, Query, Reader, SortBy};

use crate::catalog_tab::{CatalogFiles, catalog_files};
use crate::catalog_volumes::{RootState, root_state};
use crate::filter::Filter;
use crate::library::{Drive, read_drives};
use crate::meta_filter::Filter as MetaFilter;

#[derive(Debug)]
pub struct QueryRequest {
    pub path: PathBuf,
    pub tab: u64,
    pub number: u64,
    pub meta_filter: MetaFilter,
    pub filter: Filter,
    pub sort: SortBy,
    pub descending: bool,
}

#[derive(Debug)]
pub struct QueryAnswer {
    pub tab: u64,
    pub number: u64,
    pub result: Result<(CatalogFiles, u64, u64), CatalogError>,
}

pub fn run_query(
    reader: &Reader,
    request: &QueryRequest,
    drives: &[Drive],
) -> Result<(CatalogFiles, u64, u64), CatalogError> {
    let letters: HashMap<_, _> = drives
        .iter()
        .filter_map(|drive| {
            let key = drive.volume_key.as_ref()?;
            // Only resolve the drive here. Missing files are accounted for by the catalog.
            match root_state(key, "", drives, |_| true) {
                RootState::Connected(letter) => Some((key.clone(), letter)),
                _ => None,
            }
        })
        .collect();
    let connected = letters.keys().cloned().collect::<Vec<_>>();
    let hits = reader.query(&Query {
        filter: &request.meta_filter,
        rating: &request.filter,
        sort: request.sort,
        descending: request.descending,
        connected: &connected,
    })?;
    let files = catalog_files(hits.hits, &letters);
    let not_connected = hits.not_connected + files.not_connected;
    Ok((files, not_connected, hits.missing))
}

#[derive(Debug, Default)]
struct Pending {
    request: Option<QueryRequest>,
    closed: bool,
}

#[derive(Debug, Default)]
struct Inbox {
    pending: Mutex<Pending>,
    changed: Condvar,
}

impl Inbox {
    fn recv(&self) -> Option<QueryRequest> {
        let pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let mut pending = self
            .changed
            .wait_while(pending, |pending| {
                !pending.closed && pending.request.is_none()
            })
            .unwrap_or_else(PoisonError::into_inner);
        pending.request.take()
    }
}

/// One worker for the catalog tabs. Dropping this handle discards the waiting request
/// and lets the worker exit without making the caller wait for disk I/O.
#[derive(Debug)]
pub struct CatalogQueries {
    inbox: Arc<Inbox>,
    answers: Receiver<QueryAnswer>,
}

impl CatalogQueries {
    /// Starts the worker. After posting an answer, the worker calls `wake`.
    pub fn start(wake: Box<dyn Fn() + Send>) -> io::Result<Self> {
        Self::spawn(wake, || true).map(|(queries, _thread)| queries)
    }

    fn spawn(
        wake: Box<dyn Fn() + Send>,
        mut before_query: impl FnMut() -> bool + Send + 'static,
    ) -> io::Result<(Self, JoinHandle<()>)> {
        let inbox = Arc::new(Inbox::default());
        let worker_inbox = Arc::clone(&inbox);
        let (sender, answers) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("rawstride-catalog-query".into())
            .spawn(move || {
                while let Some(request) = worker_inbox.recv() {
                    if !before_query() {
                        break;
                    }
                    let drives = read_drives();
                    // Release the reader before posting the answer, so the file can be set aside.
                    let result = Reader::open(&request.path)
                        .and_then(|reader| run_query(&reader, &request, &drives));
                    let answer = QueryAnswer {
                        tab: request.tab,
                        number: request.number,
                        result,
                    };
                    if sender.send(answer).is_err() {
                        break;
                    }
                    wake();
                }
            })?;
        Ok((Self { inbox, answers }, thread))
    }

    /// Replaces the waiting request, leaving a query already running to finish.
    pub fn send(&self, request: QueryRequest) {
        let mut pending = self
            .inbox
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        pending.request = Some(request);
        self.inbox.changed.notify_one();
    }

    pub fn try_recv(&self) -> Option<QueryAnswer> {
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
        pending.request = None;
        self.inbox.changed.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::Sender;
    use std::time::{Duration, Instant};

    use rawstride_catalog::{Change, ImageRecord, Writer};

    use crate::catalog_volumes::folder_on_letter;
    use crate::library::DriveKind;

    const TIMEOUT: Duration = Duration::from_secs(5);

    impl CatalogQueries {
        fn start_gated(
            wake: Box<dyn Fn() + Send>,
            gate: Receiver<()>,
            started: Sender<()>,
        ) -> (Self, JoinHandle<()>) {
            Self::spawn(wake, move || {
                started.send(()).is_ok() && gate.recv().is_ok()
            })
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
            path,
            tab,
            number,
            meta_filter: MetaFilter::default(),
            filter: Filter::default(),
            sort: SortBy::Name,
            descending: false,
        }
    }

    fn image(volume_key: &str, file_name: &str) -> Change {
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
            keywords: Vec::new(),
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
        let (files, not_connected, missing) = run_query(&reader, &request, &drives).unwrap();
        assert_eq!(
            files.paths,
            [folder_on_letter('E', "photos").join("connected.jpg")]
        );
        assert_eq!(not_connected, 2);
        assert_eq!(missing, 1);
    }

    #[test]
    fn worker_answers_with_tab_and_number_and_wakes_after_releasing_the_reader() {
        let dir = TestDir::new();
        let path = dir.catalog(Vec::new());
        let (wake, woke) = mpsc::channel();
        let queries = CatalogQueries::start(Box::new(move || wake.send(()).unwrap())).unwrap();
        queries.send(request(path.clone(), 42, 17));
        woke.recv_timeout(TIMEOUT).unwrap();
        let answer = queries.try_recv().unwrap();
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

        queries.send(request(path.clone(), 1, 10));
        active.recv_timeout(TIMEOUT).unwrap();
        queries.send(request(path.clone(), 2, 20));
        queries.send(request(path, 3, 30));

        for expected in [(1, 10), (3, 30)] {
            release.send(()).unwrap();
            woke.recv_timeout(TIMEOUT).unwrap();
            let answer = queries.try_recv().unwrap();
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

    #[test]
    fn worker_answers_with_an_error_when_the_file_is_not_a_catalog() {
        let dir = TestDir::new();
        let path = dir.0.join("unrelated.txt");
        fs::write(&path, "This is not a catalog.\n".repeat(100)).unwrap();
        let (wake, woke) = mpsc::channel();
        let queries = CatalogQueries::start(Box::new(move || wake.send(()).unwrap())).unwrap();
        queries.send(request(path, 8, 2));
        woke.recv_timeout(TIMEOUT).unwrap();
        let answer = queries.try_recv().unwrap();
        assert_eq!((answer.tab, answer.number), (8, 2));
        assert!(answer.result.is_err());
    }

    #[test]
    fn dropping_queries_stops_the_worker() {
        let (queries, thread) = CatalogQueries::spawn(Box::new(|| {}), || true).unwrap();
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
