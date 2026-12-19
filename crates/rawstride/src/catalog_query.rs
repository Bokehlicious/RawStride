//! Catalog searches run on one worker, with only the newest waiting query kept; value counts
//! for catalog tabs are queued behind it.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use rawstride_catalog::{CatalogError, HitDetails, HitKey, Query, Reader, Scope, SortBy};

use crate::catalog_tab::{
    CatalogFiles, CatalogKind, CatalogSearch, catalog_files, month_capture_range,
};
use crate::catalog_volumes::{RootState, root_state};
use crate::filter::Filter;
use crate::library::{Drive, read_drives};
use crate::library_catalog::{CatalogRow, catalog_rows, disk_name};
use crate::library_text::catalog_library_disk_name;
use crate::meta_filter::{Field, Filter as MetaFilter};

/// Maximum number of hits listed in a catalog tab (ADR 0030 K-Q59).
pub const CATALOG_HIT_LIMIT: usize = 10_000;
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
    pub limit: usize,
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
        limit: Some(request.limit),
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
}

pub type DetailsResult = Result<Vec<(HitKey, Option<HitDetails>)>, CatalogError>;

pub fn details_match(search: &CatalogSearch, tab: u64, number: u64) -> bool {
    search.id == tab && search.request == number && search.answered == number
}

/// An answer from the catalog worker.
#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // Keep the worker's query result by value.
pub enum CatalogAnswer {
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
}

#[derive(Debug)]
struct WaitingCounts {
    field: Field,
    path: PathBuf,
    kind: CatalogKind,
    number: u64,
}

#[derive(Debug, Default)]
struct Pending {
    query: Option<QueryRequest>,
    value_counts: VecDeque<WaitingCounts>,
    details: VecDeque<CatalogRequest>,
    library: Option<(PathBuf, u64)>,
    closed: bool,
}

#[derive(Debug, Default)]
struct Inbox {
    pending: Mutex<Pending>,
    changed: Condvar,
}

impl Inbox {
    /// The waiting query first, then details, value counts and the library.
    fn recv(&self) -> Option<CatalogRequest> {
        let pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let mut pending = self
            .changed
            .wait_while(pending, |pending| {
                !pending.closed
                    && pending.query.is_none()
                    && pending.value_counts.is_empty()
                    && pending.details.is_empty()
                    && pending.library.is_none()
            })
            .unwrap_or_else(PoisonError::into_inner);
        if pending.closed {
            return None;
        }
        pending
            .query
            .take()
            .map(CatalogRequest::Query)
            .or_else(|| pending.details.pop_front())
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
    }
}

fn run_request(request: CatalogRequest) -> CatalogAnswer {
    // Release the reader before posting the answer, so the file can be set aside.
    match request {
        CatalogRequest::Query(request) => {
            let drives = read_drives();
            let result = Reader::open(&request.path)
                .and_then(|reader| run_query(&reader, &request, &drives));
            CatalogAnswer::Query(QueryAnswer {
                tab: request.tab,
                number: request.number,
                result,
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
                Ok(catalog_rows(summary, roots, &read_drives(), Path::is_dir))
            })(),
        },
    }
}

/// One worker for the catalog tabs. Dropping this handle discards the waiting requests
/// and lets the worker exit without making the caller wait for disk I/O.
#[derive(Debug)]
pub struct CatalogQueries {
    inbox: Arc<Inbox>,
    answers: Receiver<CatalogAnswer>,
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
                    if sender.send(run_request(request)).is_err() {
                        break;
                    }
                    wake();
                }
            })?;
        Ok((Self { inbox, answers }, thread))
    }

    /// Queues a request. A query replaces the waiting query, leaving one already running to
    /// finish; value counts are queued behind the earlier ones, and one for the same field,
    /// catalog path and shown kind only gives the waiting request its number.
    pub fn send(&self, request: CatalogRequest) {
        let mut pending = self
            .inbox
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match request {
            CatalogRequest::Query(request) => pending.query = Some(request),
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
        pending.value_counts.clear();
        pending.library = None;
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

    use crate::catalog_tab::offline_image_path;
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
            kind: CatalogKind::Search,
            path,
            tab,
            number,
            meta_filter: MetaFilter::default(),
            filter: Filter::default(),
            sort: SortBy::Name,
            descending: false,
            limit: CATALOG_HIT_LIMIT,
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
        assert_eq!((files.listed, files.found), (1, 1));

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
        assert_eq!(
            (files.listed, files.found, not_connected, missing),
            (3, 3, 0, 1)
        );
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
    fn run_query_caps_connected_hits_but_keeps_their_total() {
        let dir = TestDir::new();
        let path = dir.catalog(vec![
            image("online", "b.jpg"),
            image("offline", "a.jpg"),
            image("online", "c.jpg"),
        ]);
        let reader = Reader::open(&path).unwrap();
        let mut request = request(path, 1, 1);
        let drives = [drive('E', "online")];
        let folder = folder_on_letter('E', "photos");

        request.limit = 1;
        let (files, not_connected, _) = run_query_with(&reader, &request, &drives, false).unwrap();
        assert_eq!(files.files.to_vec(), [folder.join("b.jpg")]);
        assert_eq!((files.listed, files.found, not_connected), (1, 2, 1));

        request.limit = 2;
        let (files, not_connected, _) = run_query_with(&reader, &request, &drives, false).unwrap();
        assert_eq!(
            files.files.to_vec(),
            [folder.join("b.jpg"), folder.join("c.jpg")]
        );
        assert_eq!((files.listed, files.found, not_connected), (2, 2, 1));
    }

    #[test]
    fn run_query_caps_the_newest_hits_across_disks_and_in_an_offline_whole_disk_folder() {
        let dir = TestDir::new();
        let dated = |disk, name, capture| {
            let Change::Upsert(mut image) = image(disk, name) else {
                unreachable!()
            };
            image.capture_time = Some(capture);
            Change::Upsert(image)
        };
        let path = dir.catalog(vec![
            dated("online", "b.jpg", 2),
            dated("offline", "z.jpg", 3),
            dated("offline", "a.jpg", 1),
        ]);
        let reader = Reader::open(&path).unwrap();
        let mut request = request(path, 1, 1);
        let drives = [drive('E', "online")];
        let newest = offline_image_path("offline", "photos", "z.jpg");
        let b = folder_on_letter('E', "photos").join("b.jpg");

        let (files, not_connected, _) = run_query_with(&reader, &request, &drives, true).unwrap();
        assert_eq!(
            files.files.to_vec(),
            [
                offline_image_path("offline", "photos", "a.jpg"),
                b.clone(),
                newest.clone()
            ]
        );
        assert_eq!((files.listed, files.found, not_connected), (3, 3, 0));

        request.limit = 2;
        let (files, not_connected, _) = run_query_with(&reader, &request, &drives, true).unwrap();
        assert_eq!(files.files.to_vec(), [b, newest.clone()]);
        assert_eq!((files.listed, files.found, not_connected), (2, 3, 0));

        request.kind = CatalogKind::Folder {
            volume_key: "offline".into(),
            folder: String::new(),
            name: "Archive".into(),
        };
        request.limit = 1;
        let (files, not_connected, _) = run_query_with(&reader, &request, &drives, true).unwrap();
        assert_eq!(files.files.to_vec(), [newest]);
        assert_eq!((files.listed, files.found, not_connected), (1, 2, 0));
        assert!(files.folder_disconnected);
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
                assert_eq!(files.found, previous.found);
                assert_eq!(files.found, drives.len() as u64);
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
