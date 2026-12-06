//! Background indexing of connected catalog folders (ADR 0030 K3d).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread;
use std::time::{Duration, Instant};

use rawstride_catalog::{CatalogError, Change, ImageRecord, LanguageField, Reader};
use rawstride_metadata::{
    CatalogValues, MetadataWorker, WorkerEvent, sidecar_path, supports_sidecar,
};

use crate::catalog_scan::{self, ListedImage};
use crate::catalog_shell::{CatalogShell, CatalogState};
use crate::catalog_volumes::{catalog_place, folder_on_letter, lies_under};
use crate::filter_values::{exif_summary, exif_values_with_capture};
use crate::meta_filter::{Field, Value};
use crate::sort::CaptureTime;

const READ_CHUNK: usize = 20;
const WRITE_BATCH: usize = 200;
const WAIT: Duration = Duration::from_millis(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexRoot {
    pub volume_key: String,
    pub label: Option<String>,
    pub letter: char,
    pub path: String,
}

type ImageReads = Vec<(PathBuf, Result<CatalogValues, String>)>;
type ReadsFactory = dyn Fn() -> Result<Box<dyn CatalogReads>, String> + Send + Sync;
type VolumeCheck = dyn Fn(&IndexRoot) -> bool + Send + Sync;

fn volume_matches(root: &IndexRoot) -> bool {
    catalog_place(&folder_on_letter(root.letter, ""))
        .is_ok_and(|place| place.volume_key == root.volume_key)
}

fn local_metadata(path: &Path) -> io::Result<Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() {
        return Err(ErrorKind::InvalidInput.into());
    }
    Ok(metadata)
}

// Inspect the directory chain from the drive root down. Looking at just the final
// component would follow a junction in an ancestor before checking its metadata.
fn local_dir(path: &Path) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut current = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => current.push(component),
            Component::Normal(_) => {
                current.push(component);
                if !local_metadata(&current)?.is_dir() {
                    return Err(ErrorKind::NotADirectory.into());
                }
            }
            Component::CurDir | Component::ParentDir => return Err(ErrorKind::InvalidInput.into()),
        }
    }
    Ok(())
}

fn same_local_dir(actual: &Path, stored: &Path) -> bool {
    if actual == stored {
        return true;
    }
    // The import can use a different spelling of the same Windows directory.
    // Check both paths before canonicalizing so an alias through a junction cannot match.
    local_dir(actual).is_ok()
        && local_dir(stored).is_ok()
        && fs::canonicalize(actual)
            .is_ok_and(|actual| fs::canonicalize(stored).is_ok_and(|stored| actual == stored))
}

fn local_file(path: &Path) -> bool {
    if !path
        .parent()
        .is_some_and(|parent| local_dir(parent).is_ok())
        || !local_metadata(path).is_ok_and(|metadata| metadata.is_file())
    {
        return false;
    }
    if supports_sidecar(path) {
        return match local_metadata(&sidecar_path(path)) {
            Ok(metadata) => metadata.is_file(),
            Err(error) => error.kind() == ErrorKind::NotFound,
        };
    }
    true
}

// Ask the filesystem which name the lookup resolved to. Folding case here would
// merge distinct files in case-sensitive directories.
fn disk_file_name(path: &Path) -> io::Result<OsString> {
    fs::canonicalize(path)?
        .file_name()
        .map(ToOwned::to_owned)
        .ok_or_else(|| ErrorKind::InvalidInput.into())
}

fn exact_local_file(path: &Path) -> bool {
    local_file(path)
        && disk_file_name(path).is_ok_and(|name| Some(name.as_os_str()) == path.file_name())
}

fn local_stamp(path: &Path, folder: &str) -> Option<ListedImage> {
    if !exact_local_file(path) {
        return None;
    }
    catalog_scan::stamp_file(path, folder).ok()
}

pub trait CatalogReads: Send {
    /// An outer error failed the request. An inner error applies only to its image.
    fn read(&mut self, images: &[PathBuf], stop: &AtomicBool) -> Result<ImageReads, String>;
}

#[derive(Debug)]
pub struct WorkerReads {
    worker: MetadataWorker,
    timeout: Duration,
}

impl WorkerReads {
    pub fn start() -> Result<Self, String> {
        let worker = MetadataWorker::start_low_priority().map_err(|error| error.to_string())?;
        Ok(Self::new(worker, Duration::from_secs(120)))
    }

    pub fn new(worker: MetadataWorker, timeout: Duration) -> Self {
        Self { worker, timeout }
    }
}

impl CatalogReads for WorkerReads {
    fn read(&mut self, images: &[PathBuf], stop: &AtomicBool) -> Result<ImageReads, String> {
        if stop.load(Relaxed) {
            return Err("The catalog read was stopped.".into());
        }
        let id = self
            .worker
            .read_catalog_values(images.to_vec())
            .map_err(|error| format!("The catalog read could not be queued ({error:?})."))?;
        let started = Instant::now();
        loop {
            if stop.load(Relaxed) {
                self.worker
                    .interrupt_low_priority()
                    .map_err(|error| error.to_string())?;
                return Err("The catalog read was stopped.".into());
            }
            if started.elapsed() >= self.timeout {
                self.worker
                    .interrupt_low_priority()
                    .map_err(|error| error.to_string())?;
                return Err("The catalog read timed out.".into());
            }
            match self.worker.try_recv() {
                Ok(WorkerEvent::CatalogValuesRead { id: reply, values }) if reply == id => {
                    return values;
                }
                Ok(_) => {}
                Err(TryRecvError::Empty) => thread::sleep(WAIT),
                Err(TryRecvError::Disconnected) => {
                    return Err("The metadata worker disconnected.".into());
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum IndexNotice {
    RootNotFound {
        root: IndexRoot,
    },
    UnreadableFolders {
        root: IndexRoot,
        folders: Vec<String>,
    },
    DiskGone {
        root: IndexRoot,
    },
    ListingFailed {
        root: IndexRoot,
        error: String,
    },
    ReadsFailed {
        root: IndexRoot,
        error: String,
    },
    Unreadable {
        paths: Vec<PathBuf>,
    },
    WriteFailed(CatalogError),
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexProgress {
    pub done: u64,
    pub total: u64,
    pub disks: Vec<String>,
    pub paused: bool,
}

// Each item has a unique shared identity that stays with its in-flight messages.
// Forgetting an item invalidates that identity even if the same root is queued again.
type ItemId = Arc<ItemState>;

#[derive(Default)]
struct ItemState {
    forgotten: AtomicBool,
    remaining: Mutex<u64>,
}

#[derive(Default)]
struct Counts {
    done: u64,
    total: u64,
}

struct Item {
    id: ItemId,
    root: IndexRoot,
    work: Work,
}

enum Work {
    Root { full: bool },
    Files(Vec<(String, PathBuf)>),
}

fn import_path(root: &IndexRoot, folder: &str, source: &Path) -> Option<PathBuf> {
    let name = source.file_name()?;
    lies_under(folder, &root.path).then(|| folder_on_letter(root.letter, folder).join(name))
}

fn verified_import_path(root: &IndexRoot, folder: &str, source: &Path) -> Option<PathBuf> {
    let path = import_path(root, folder, source)?;
    let parent = path.parent()?;
    if !source
        .parent()
        .is_some_and(|actual| same_local_dir(actual, parent))
        || local_dir(parent).is_err()
        || !local_metadata(&path).is_ok_and(|metadata| metadata.is_file())
    {
        return None;
    }
    Some(path.with_file_name(disk_file_name(&path).ok()?))
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Item>,
    active_path: Option<String>,
    active_root: Option<String>,
    active_files: HashSet<PathBuf>,
    chunk: HashSet<PathBuf>,
}

struct Disk {
    key: String,
    queue: Arc<Mutex<Queue>>,
    active: bool,
}

enum Batch {
    Marks(Vec<Mark>),
    Records(Vec<(PathBuf, ListedImage, ImageRecord)>),
}

enum Mark {
    Missing { folder: String, file_name: String },
    Found(ListedImage),
}

impl Mark {
    fn revalidate(self, root: &IndexRoot) -> Option<Change> {
        let (folder, file_name, missing) = match self {
            Self::Missing { folder, file_name } => {
                let directory = folder_on_letter(root.letter, &folder);
                let path = directory.join(&file_name);
                let observed = local_dir(&directory).and_then(|()| {
                    if local_metadata(&path)?.is_file() {
                        Ok(disk_file_name(&path)? == file_name.as_str())
                    } else {
                        Ok(false)
                    }
                });
                let absent = match observed {
                    Ok(exact_file) => !exact_file,
                    Err(error) => error.kind() == ErrorKind::NotFound,
                };
                if !absent {
                    return None;
                }
                (folder, file_name, true)
            }
            Self::Found(stamp) => {
                let path = folder_on_letter(root.letter, &stamp.folder).join(&stamp.file_name);
                if local_stamp(&path, &stamp.folder).as_ref() != Some(&stamp) {
                    return None;
                }
                (stamp.folder, stamp.file_name, false)
            }
        };
        Some(Change::SetMissing {
            volume_key: root.volume_key.clone(),
            folder,
            file_name,
            missing,
        })
    }
}

struct DeferredMarks {
    id: ItemId,
    root: IndexRoot,
    marks: Vec<Mark>,
}

struct PendingBatch {
    id: ItemId,
    root: IndexRoot,
    gone: Arc<AtomicBool>,
    batch: Batch,
}

fn can_write(
    root: &IndexRoot,
    volume_check: &VolumeCheck,
    gone: &AtomicBool,
    notices: &mut Vec<IndexNotice>,
) -> bool {
    if gone.load(Relaxed) {
        return false;
    }
    if !volume_check(root) {
        if !gone.swap(true, Relaxed) {
            notices.push(IndexNotice::DiskGone { root: root.clone() });
        }
        return false;
    }
    if local_dir(&folder_on_letter(root.letter, &root.path)).is_err() {
        notices.push(IndexNotice::RootNotFound { root: root.clone() });
        return false;
    }
    true
}

enum Message {
    Notice(ItemId, IndexNotice),
    Ended(String),
}

struct Shared {
    stop: AtomicBool,
    paused: Arc<AtomicBool>,
    yielding: Arc<Mutex<HashMap<char, Instant>>>,
    counts: Mutex<Counts>,
    volume_check: Arc<VolumeCheck>,
    notices: Sender<Message>,
    batches: SyncSender<PendingBatch>,
}

impl Shared {
    fn add(&self, id: &ItemState, amount: u64) {
        let mut remaining = lock(&id.remaining);
        if !id.forgotten.load(Relaxed) {
            *remaining += amount;
            lock(&self.counts).total += amount;
        }
    }

    fn read(&self, id: &ItemState, amount: u64) {
        let mut remaining = lock(&id.remaining);
        let amount = amount.min(*remaining);
        *remaining -= amount;
        lock(&self.counts).done += amount;
    }

    fn discard(&self, id: &ItemState, forget: bool) {
        let mut remaining = lock(&id.remaining);
        if forget {
            id.forgotten.store(true, Relaxed);
        }
        lock(&self.counts).total -= std::mem::take(&mut *remaining);
    }

    fn subtract(&self, id: &ItemState, amount: u64) {
        let mut remaining = lock(&id.remaining);
        let amount = amount.min(*remaining);
        *remaining -= amount;
        lock(&self.counts).total -= amount;
    }

    fn discard_queue(&self, queue: &Mutex<Queue>) {
        let waiting = std::mem::take(&mut lock(queue).waiting);
        for item in waiting {
            self.discard(&item.id, false);
        }
    }
}

struct IndexWrite {
    id: ItemId,
    receipt: Receiver<()>,
    images: Vec<(PathBuf, bool)>,
}

struct Run {
    shared: Arc<Shared>,
    notices: Receiver<Message>,
    batches: Receiver<PendingBatch>,
    disks: Vec<Disk>,
    started: Vec<(String, String)>,
    items: HashMap<(String, String), Vec<Weak<ItemState>>>,
    writes: VecDeque<IndexWrite>,
    unreadable: BTreeMap<PathBuf, ItemId>,
}

impl Run {
    fn new(
        paused: Arc<AtomicBool>,
        volume_check: Arc<VolumeCheck>,
        yielding: Arc<Mutex<HashMap<char, Instant>>>,
    ) -> Self {
        let (notice_tx, notices) = mpsc::channel();
        let (batch_tx, batches) = mpsc::sync_channel(1);
        Self {
            shared: Arc::new(Shared {
                stop: AtomicBool::new(false),
                paused,
                yielding,
                counts: Mutex::default(),
                volume_check,
                notices: notice_tx,
                batches: batch_tx,
            }),
            notices,
            batches,
            disks: Vec::new(),
            started: Vec::new(),
            items: HashMap::new(),
            writes: VecDeque::new(),
            unreadable: BTreeMap::new(),
        }
    }

    fn collect_writes(&mut self) {
        while let Some(write) = self.writes.front() {
            let result = write.receipt.try_recv();
            if result == Err(TryRecvError::Empty) {
                break;
            }
            if let Some(write) = self.writes.pop_front()
                && result.is_ok()
            {
                for (path, unreadable) in write.images {
                    if unreadable {
                        self.unreadable.insert(path, write.id.clone());
                    } else {
                        self.unreadable.remove(&path);
                    }
                }
            }
        }
    }

    fn enqueue(&mut self, root: IndexRoot, mut work: Work) {
        let disk = match self
            .disks
            .iter_mut()
            .find(|disk| disk.key == root.volume_key)
        {
            Some(disk) => disk,
            None => {
                self.disks.push(Disk {
                    key: root.volume_key.clone(),
                    queue: Arc::default(),
                    active: false,
                });
                let Some(disk) = self.disks.last_mut() else {
                    return;
                };
                disk
            }
        };
        let mut queue = lock(&disk.queue);
        match &mut work {
            Work::Root { .. } => {
                if queue.active_root.as_ref() == Some(&root.path)
                    || queue.waiting.iter().any(|item| {
                        item.root.path == root.path && matches!(item.work, Work::Root { .. })
                    })
                {
                    return;
                }
            }
            Work::Files(files) => {
                let mut inputs = HashSet::new();
                for item in &queue.waiting {
                    if let Work::Files(files) = &item.work {
                        inputs.extend(
                            files
                                .iter()
                                .filter(|(folder, _)| lies_under(folder, &item.root.path))
                                .map(|(folder, source)| {
                                    (item.root.letter, folder.clone(), source.clone())
                                }),
                        );
                    }
                }
                files.retain(|(folder, source)| {
                    if (!queue.active_files.is_empty() || !queue.chunk.is_empty())
                        && import_path(&root, folder, source).is_some_and(|path| {
                            queue.active_files.contains(&path) || queue.chunk.contains(&path)
                        })
                    {
                        return false;
                    }
                    // Pending paths are still unverified. Keep differently spelled inputs
                    // until a worker can establish which ones actually name the stored file.
                    lies_under(folder, &root.path)
                        && inputs.insert((root.letter, folder.clone(), source.clone()))
                });
                if files.is_empty() {
                    return;
                }
            }
        }
        let id = Arc::new(ItemState::default());
        if let Work::Files(files) = &work {
            self.shared.add(&id, files.len() as u64);
        }
        let items = self
            .items
            .entry((root.volume_key.clone(), root.path.clone()))
            .or_default();
        items.retain(|id| id.strong_count() != 0);
        items.push(Arc::downgrade(&id));
        queue.waiting.push_back(Item { id, root, work });
    }
}

/// Drives background indexing through nonblocking polls on the catalog's owning thread.
pub struct CatalogIndex {
    catalog_path: Option<PathBuf>,
    reads: Arc<ReadsFactory>,
    volume_check: Arc<VolumeCheck>,
    paused: Arc<AtomicBool>,
    yielding: Arc<Mutex<HashMap<char, Instant>>>,
    live: Arc<Mutex<HashSet<String>>>,
    run: Option<Run>,
    #[cfg(test)]
    upsert_batches: Vec<usize>,
}

impl fmt::Debug for CatalogIndex {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CatalogIndex")
            .field("catalog_path", &self.catalog_path)
            .field("paused", &self.paused())
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl CatalogIndex {
    pub fn new(catalog_path: Option<PathBuf>, reads: Arc<ReadsFactory>) -> Self {
        Self {
            catalog_path,
            reads,
            volume_check: Arc::new(volume_matches),
            paused: Arc::default(),
            yielding: Arc::default(),
            live: Arc::default(),
            run: None,
            #[cfg(test)]
            upsert_batches: Vec::new(),
        }
    }

    pub fn start(&mut self, roots: Vec<IndexRoot>, full: bool) {
        let Some(path) = &self.catalog_path else {
            return;
        };
        if roots.is_empty() {
            return;
        }
        let run = self.run.get_or_insert_with(|| {
            Run::new(
                self.paused.clone(),
                self.volume_check.clone(),
                self.yielding.clone(),
            )
        });
        for root in roots {
            run.enqueue(root, Work::Root { full });
        }
        start_disks(run, path, &self.reads, &self.live);
    }

    pub fn add_files(&mut self, root: IndexRoot, files: Vec<(String, PathBuf)>) {
        if !files.is_empty() {
            self.enqueue(root, Work::Files(files));
        }
    }

    fn enqueue(&mut self, root: IndexRoot, work: Work) {
        let Some(path) = &self.catalog_path else {
            return;
        };
        let run = self.run.get_or_insert_with(|| {
            Run::new(
                self.paused.clone(),
                self.volume_check.clone(),
                self.yielding.clone(),
            )
        });
        run.enqueue(root, work);
        start_disks(run, path, &self.reads, &self.live);
    }

    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    pub fn progress(&self) -> Option<IndexProgress> {
        let run = self.run.as_ref()?;
        let counts = lock(&run.shared.counts);
        let live = lock(&self.live);
        Some(IndexProgress {
            done: counts.done,
            total: counts.total,
            disks: run
                .started
                .iter()
                .filter(|(key, _)| live.contains(key))
                .map(|(_, label)| label.clone())
                .collect(),
            paused: self.paused(),
        })
    }

    pub fn pause(&mut self) {
        self.paused.store(true, Relaxed);
    }

    pub fn resume(&mut self) {
        self.paused.store(false, Relaxed);
    }

    pub fn paused(&self) -> bool {
        self.paused.load(Relaxed)
    }

    /// Delay new reads on each drive until its deadline, including across index runs.
    pub fn give_way(&mut self, until: HashMap<char, Instant>) {
        let mut deadlines = HashMap::new();
        for (letter, end) in until {
            deadlines
                .entry(letter.to_ascii_uppercase())
                .and_modify(|previous| *previous = end.max(*previous))
                .or_insert(end);
        }
        *lock(&self.yielding) = deadlines;
    }

    pub fn stop(&mut self) {
        if let Some(run) = self.run.take() {
            run.shared.stop.store(true, Relaxed);
            for disk in run.disks {
                lock(&disk.queue).waiting.clear();
            }
        }
    }

    pub fn forget_root(&mut self, volume_key: &str, path: &str) {
        let Some(run) = &mut self.run else { return };
        if let Some(ids) = run.items.remove(&(volume_key.to_owned(), path.to_owned())) {
            for id in ids.into_iter().filter_map(|id| id.upgrade()) {
                run.shared.discard(&id, true);
            }
        }
        if let Some(disk) = run.disks.iter().find(|disk| disk.key == volume_key) {
            let mut queue = lock(&disk.queue);
            queue.waiting.retain(|item| item.root.path != path);
            if queue.active_path.as_deref() == Some(path) {
                queue.active_root = None;
                queue.active_files.clear();
                queue.chunk.clear();
            }
        }
    }

    pub fn stop_if_catalog_failed(&mut self, catalog: &CatalogShell) {
        if catalog.state() != &CatalogState::Open {
            self.stop();
        }
    }

    /// The caller polls the catalog first so that answered writes free their slots.
    pub fn poll(&mut self, catalog: &mut CatalogShell) -> Vec<IndexNotice> {
        let (Some(run), Some(path)) = (&mut self.run, &self.catalog_path) else {
            return Vec::new();
        };
        let mut notices = Vec::new();
        while let Ok(message) = run.notices.try_recv() {
            match message {
                Message::Notice(id, notice) if !id.forgotten.load(Relaxed) => notices.push(notice),
                Message::Ended(key) => {
                    if let Some(disk) = run.disks.iter_mut().find(|disk| disk.key == key) {
                        disk.active = false;
                    }
                    run.started.retain(|(volume, _)| *volume != key);
                }
                Message::Notice(..) => {}
            }
        }
        run.collect_writes();
        start_disks(run, path, &self.reads, &self.live);
        let disks_finished = run
            .disks
            .iter()
            .all(|disk| !disk.active && lock(&disk.queue).waiting.is_empty());
        while catalog.pending_writes() < 2 {
            let Ok(PendingBatch {
                id,
                root,
                gone,
                batch,
            }) = run.batches.try_recv()
            else {
                if disks_finished && run.writes.is_empty() {
                    let paths: Vec<_> = std::mem::take(&mut run.unreadable)
                        .into_iter()
                        .filter_map(|(path, id)| (!id.forgotten.load(Relaxed)).then_some(path))
                        .collect();
                    if !paths.is_empty() {
                        notices.push(IndexNotice::Unreadable { paths });
                    }
                    notices.push(IndexNotice::Finished);
                    self.run = None;
                }
                break;
            };
            let volume_check = run.shared.volume_check.as_ref();
            if id.forgotten.load(Relaxed) || !can_write(&root, volume_check, &gone, &mut notices) {
                continue;
            }
            #[cfg(test)]
            let is_upsert = matches!(batch, Batch::Records(_));
            let mut images = Vec::new();
            let changes = match batch {
                Batch::Marks(marks) => marks
                    .into_iter()
                    .filter_map(|mark| mark.revalidate(&root))
                    .collect::<Vec<_>>(),
                Batch::Records(records) => records
                    .into_iter()
                    .filter_map(|(path, stamp, record)| {
                        if local_stamp(&path, &stamp.folder).as_ref() != Some(&stamp) {
                            return None;
                        }
                        images.push((path, record.unreadable));
                        Some(Change::Upsert(record))
                    })
                    .collect(),
            };
            if changes.is_empty() || !can_write(&root, volume_check, &gone, &mut notices) {
                continue;
            }
            #[cfg(test)]
            let size = changes.len();
            let result = if images.is_empty() {
                catalog.write(changes)
            } else {
                catalog.write_with_receipt(changes).map(|receipt| {
                    run.writes.push_back(IndexWrite {
                        id,
                        receipt,
                        images,
                    });
                })
            };
            if let Err(error) = result {
                notices.push(IndexNotice::WriteFailed(error));
                self.stop();
                break;
            }
            #[cfg(test)]
            if is_upsert {
                self.upsert_batches.push(size);
            }
        }
        notices
    }
}

impl Drop for CatalogIndex {
    fn drop(&mut self) {
        self.stop();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct Slot {
    live: Arc<Mutex<HashSet<String>>>,
    key: String,
}

impl Slot {
    fn reserve(live: &Arc<Mutex<HashSet<String>>>, key: &str) -> Option<Self> {
        let mut disks = lock(live);
        if disks.len() >= 2 || !disks.insert(key.to_owned()) {
            return None;
        }
        Some(Self {
            live: live.clone(),
            key: key.to_owned(),
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        lock(&self.live).remove(&self.key);
    }
}

fn start_disks(
    run: &mut Run,
    path: &Path,
    reads: &Arc<ReadsFactory>,
    live: &Arc<Mutex<HashSet<String>>>,
) {
    for disk in &mut run.disks {
        if disk.active {
            continue;
        }
        let Some((id, root)) = lock(&disk.queue)
            .waiting
            .front()
            .map(|item| (item.id.clone(), item.root.clone()))
        else {
            continue;
        };
        let Some(slot) = Slot::reserve(live, &disk.key) else {
            continue;
        };
        let context = DiskThread {
            path: path.to_owned(),
            queue: disk.queue.clone(),
            shared: run.shared.clone(),
            reads: reads.clone(),
            gone: Arc::default(),
        };
        let key = disk.key.clone();
        let result = thread::Builder::new()
            .name("catalog index".into())
            .spawn(move || {
                background_priority();
                context.run();
                drop(slot);
                let _ = context.shared.notices.send(Message::Ended(key));
            });
        if let Err(error) = result {
            run.shared.discard_queue(&disk.queue);
            let notice = IndexNotice::ReadsFailed {
                root,
                error: error.to_string(),
            };
            let _ = run.shared.notices.send(Message::Notice(id, notice));
            let _ = run.shared.notices.send(Message::Ended(disk.key.clone()));
            disk.active = true;
        } else {
            disk.active = true;
            run.started.push((
                disk.key.clone(),
                root.label.unwrap_or_else(|| format!("{}:", root.letter)),
            ));
        }
    }
}

#[cfg(windows)]
fn background_priority() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32;
    }
    const THREAD_MODE_BACKGROUND_BEGIN: i32 = 0x0001_0000;
    // SAFETY: the pseudo-handle refers to this thread and the priority is a documented constant.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
}

#[cfg(not(windows))]
fn background_priority() {}

struct DiskThread {
    path: PathBuf,
    queue: Arc<Mutex<Queue>>,
    shared: Arc<Shared>,
    reads: Arc<ReadsFactory>,
    gone: Arc<AtomicBool>,
}

enum ReadFailure {
    Stopped,
    DiskGone,
    RootNotFound,
    Tool(String),
    Start(String),
}

impl DiskThread {
    fn run(&self) {
        let mut reader = None;
        // A later root can discover that the disk went away. Keep all mark observations
        // until the disk's queue has drained successfully.
        let mut deferred = Vec::new();
        let mut success = true;
        while let Some(item) = self.next_item() {
            if self.gone.load(Relaxed) {
                success = false;
            } else if self.ready(&item) {
                success = self.process(&item, &mut reader, &mut deferred);
            }
            self.shared.discard(&item.id, false);
            if !success {
                self.shared.discard_queue(&self.queue);
                break;
            }
        }
        if success {
            for marks in deferred {
                self.flush_marks(marks);
            }
        }
        let mut queue = lock(&self.queue);
        queue.active_path = None;
        queue.active_root = None;
        queue.active_files.clear();
        queue.chunk.clear();
    }

    fn flush_marks(&self, marks: DeferredMarks) {
        let DeferredMarks { id, root, marks } = marks;
        let mut marks = marks.into_iter();
        loop {
            let batch: Vec<_> = marks.by_ref().take(WRITE_BATCH).collect();
            if batch.is_empty() || !self.send(&id, &root, Batch::Marks(batch)) {
                return;
            }
        }
    }

    fn next_item(&self) -> Option<Item> {
        let mut queue = lock(&self.queue);
        queue.active_path = None;
        queue.active_root = None;
        queue.active_files.clear();
        queue.chunk.clear();
        let item = queue.waiting.pop_front()?;
        queue.active_path = Some(item.root.path.clone());
        if matches!(item.work, Work::Root { .. }) {
            queue.active_root = Some(item.root.path.clone());
        }
        Some(item)
    }

    fn publish_import_paths(&self, item: &Item, paths: HashSet<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        {
            let mut queue = lock(&self.queue);
            if self.cancelled(item) {
                return;
            }
            queue.active_files.clone_from(&paths);
        }
        self.prune_imports(item, &paths, false);
    }

    fn prune_imports(&self, item: &Item, paths: &HashSet<PathBuf>, chunk_complete: bool) {
        let folders: HashSet<_> = paths.iter().filter_map(|path| path.parent()).collect();
        let candidates: Vec<_> = {
            let mut queue = lock(&self.queue);
            if chunk_complete {
                queue.chunk.clear();
            }
            queue
                .waiting
                .iter()
                .filter_map(|waiting| match &waiting.work {
                    Work::Files(files) => Some((waiting, files)),
                    Work::Root { .. } => None,
                })
                .flat_map(|(waiting, files)| {
                    files.iter().filter_map(|(folder, source)| {
                        let directory = folder_on_letter(waiting.root.letter, folder);
                        folders.contains(directory.as_path()).then(|| {
                            (
                                waiting.id.clone(),
                                waiting.root.clone(),
                                (folder.clone(), source.clone()),
                            )
                        })
                    })
                })
                .collect()
        };
        let mut duplicates = HashMap::<_, HashSet<_>>::new();
        for (id, root, (folder, source)) in &candidates {
            if self.cancelled(item) {
                return;
            }
            if verified_import_path(root, folder, source).is_some_and(|path| paths.contains(&path))
            {
                duplicates
                    .entry(Arc::as_ptr(id))
                    .or_default()
                    .insert((folder, source));
            }
        }
        if duplicates.is_empty() {
            return;
        }
        let mut queue = lock(&self.queue);
        if self.cancelled(item) {
            return;
        }
        queue.waiting.retain_mut(|waiting| {
            let (Work::Files(files), Some(duplicates)) =
                (&mut waiting.work, duplicates.get(&Arc::as_ptr(&waiting.id)))
            else {
                return true;
            };
            let before = files.len();
            files.retain(|(folder, source)| !duplicates.contains(&(folder, source)));
            if before != files.len() {
                self.shared
                    .subtract(&waiting.id, (before - files.len()) as u64);
            }
            !files.is_empty()
        });
    }

    fn cancelled(&self, item: &Item) -> bool {
        self.shared.stop.load(Relaxed) || item.id.forgotten.load(Relaxed)
    }

    fn ready(&self, item: &Item) -> bool {
        let letter = item.root.letter.to_ascii_uppercase();
        while !self.cancelled(item) && !self.gone.load(Relaxed) {
            if !self.shared.paused.load(Relaxed)
                && !lock(&self.shared.yielding)
                    .get(&letter)
                    .is_some_and(|&end| Instant::now() < end)
            {
                return !self.cancelled(item) && !self.gone.load(Relaxed);
            }
            thread::sleep(WAIT);
        }
        false
    }

    fn notice(&self, item: &Item, notice: IndexNotice) {
        let _ = self
            .shared
            .notices
            .send(Message::Notice(item.id.clone(), notice));
    }

    fn send(&self, id: &ItemId, root: &IndexRoot, batch: Batch) -> bool {
        let mut message = PendingBatch {
            id: id.clone(),
            root: root.clone(),
            gone: self.gone.clone(),
            batch,
        };
        while !self.shared.stop.load(Relaxed)
            && !id.forgotten.load(Relaxed)
            && !self.gone.load(Relaxed)
        {
            match self.shared.batches.try_send(message) {
                Ok(()) => return true,
                Err(TrySendError::Full(returned)) => {
                    message = returned;
                    thread::sleep(WAIT);
                }
                Err(TrySendError::Disconnected(_)) => return false,
            }
        }
        false
    }

    fn disk_gone(&self, id: &ItemId, root: &IndexRoot) {
        if !self.gone.swap(true, Relaxed) {
            let _ = self.shared.notices.send(Message::Notice(
                id.clone(),
                IndexNotice::DiskGone { root: root.clone() },
            ));
        }
    }

    fn process(
        &self,
        item: &Item,
        reader: &mut Option<Box<dyn CatalogReads>>,
        deferred: &mut Vec<DeferredMarks>,
    ) -> bool {
        if self.gone.load(Relaxed) || !(self.shared.volume_check)(&item.root) {
            self.disk_gone(&item.id, &item.root);
            return false;
        }
        if reader.is_none() {
            match (self.reads)() {
                Ok(reads) => *reader = Some(reads),
                Err(error) => {
                    self.notice(
                        item,
                        IndexNotice::ReadsFailed {
                            root: item.root.clone(),
                            error,
                        },
                    );
                    return false;
                }
            }
        }
        let root_dir = folder_on_letter(item.root.letter, &item.root.path);
        if local_dir(&root_dir).is_err() {
            self.root_not_found(item);
            return true;
        }
        let mut folders = BTreeMap::<_, Vec<_>>::new();
        let marks;
        match &item.work {
            Work::Root { full } => {
                let plan = self.plan(item, &root_dir, *full);
                if self.cancelled(item) {
                    return true;
                }
                if !(self.shared.volume_check)(&item.root) {
                    self.disk_gone(&item.id, &item.root);
                    return false;
                }
                let Some((images, planned_marks)) = plan else {
                    return true;
                };
                if local_dir(&root_dir).is_err() {
                    self.root_not_found(item);
                    return true;
                }
                marks = planned_marks;
                self.shared.add(&item.id, images.len() as u64);
                for stamp in images {
                    let folder = folder_on_letter(item.root.letter, &stamp.folder);
                    let path = folder.join(&stamp.file_name);
                    folders.entry(folder).or_default().push((path, stamp));
                }
            }
            Work::Files(files) => {
                marks = Vec::new();
                let mut verified = HashSet::new();
                for (folder, source) in files {
                    if self.cancelled(item) {
                        return true;
                    }
                    let Some(path) = verified_import_path(&item.root, folder, source) else {
                        continue;
                    };
                    if let Some(parent) = path.parent()
                        && !verified.contains(&path)
                        && let Some(stamp) = local_stamp(&path, folder)
                    {
                        verified.insert(path.clone());
                        folders
                            .entry(parent.to_owned())
                            .or_default()
                            .push((path, stamp));
                    }
                }
                self.shared
                    .subtract(&item.id, (files.len() - verified.len()) as u64);
                self.publish_import_paths(item, verified);
            }
        }

        let mut records = Vec::with_capacity(WRITE_BATCH);
        let mut keep_disk = true;
        'folders: for images in folders.values() {
            for chunk in images.chunks(READ_CHUNK) {
                {
                    let mut queue = lock(&self.queue);
                    if self.cancelled(item) {
                        return true;
                    }
                    queue
                        .chunk
                        .extend(chunk.iter().map(|(path, _)| path.clone()));
                    for (path, _) in chunk {
                        queue.active_files.remove(path);
                    }
                }
                if !self.ready(item) {
                    return true;
                }
                if self.gone.load(Relaxed) || !(self.shared.volume_check)(&item.root) {
                    self.disk_gone(&item.id, &item.root);
                    return false;
                }
                if local_dir(&root_dir).is_err() {
                    self.root_not_found(item);
                    return true;
                }
                let paths: Vec<_> = chunk
                    .iter()
                    .filter(|(path, _)| exact_local_file(path))
                    .map(|(path, _)| path.clone())
                    .collect();
                let summaries: Vec<_> = paths
                    .iter()
                    .map(|path| rawstride_raw::inspect(path).ok().as_ref().map(exif_summary))
                    .collect();
                let (results, failure) = self.read_chunk(item, &root_dir, reader, &paths);
                self.prune_imports(
                    item,
                    &results.iter().map(|(path, _)| path.clone()).collect(),
                    true,
                );
                if self.cancelled(item) {
                    return true;
                }
                self.shared.read(&item.id, results.len() as u64);
                let mut results: HashMap<_, _> = results.into_iter().collect();
                if let Some(failure) = failure {
                    match failure {
                        ReadFailure::Stopped => return true,
                        ReadFailure::RootNotFound => {
                            self.root_not_found(item);
                            return true;
                        }
                        ReadFailure::DiskGone => self.disk_gone(&item.id, &item.root),
                        ReadFailure::Tool(error) | ReadFailure::Start(error) => self.notice(
                            item,
                            IndexNotice::ReadsFailed {
                                root: item.root.clone(),
                                error,
                            },
                        ),
                    }
                    keep_disk = false;
                }
                let mut summaries: HashMap<_, _> = paths.iter().zip(summaries).collect();
                for (path, stamp) in chunk {
                    if let Some(result) = results.remove(path) {
                        let summary = summaries.remove(path).flatten();
                        let record = image_record(item, path, stamp, summary.as_ref(), result.ok());
                        records.push((path.clone(), stamp.clone(), record));
                        if records.len() == WRITE_BATCH
                            && !self.send(
                                &item.id,
                                &item.root,
                                Batch::Records(std::mem::take(&mut records)),
                            )
                        {
                            return !self.gone.load(Relaxed);
                        }
                    }
                }
                if !keep_disk {
                    break 'folders;
                }
            }
        }
        if !records.is_empty() {
            self.send(&item.id, &item.root, Batch::Records(records));
        }
        if keep_disk && !marks.is_empty() {
            deferred.push(DeferredMarks {
                id: item.id.clone(),
                root: item.root.clone(),
                marks,
            });
        }
        keep_disk && !self.gone.load(Relaxed)
    }

    fn root_not_found(&self, item: &Item) {
        self.notice(
            item,
            IndexNotice::RootNotFound {
                root: item.root.clone(),
            },
        );
    }

    fn plan(
        &self,
        item: &Item,
        root_dir: &Path,
        full: bool,
    ) -> Option<(Vec<ListedImage>, Vec<Mark>)> {
        let root = &item.root;
        let listing = match catalog_scan::list_root(root_dir, &root.path, &self.shared.stop) {
            Ok(listing) => listing,
            Err(error) => {
                if error.kind() != std::io::ErrorKind::Interrupted {
                    self.notice(
                        item,
                        IndexNotice::ListingFailed {
                            root: root.clone(),
                            error: error.to_string(),
                        },
                    );
                }
                return None;
            }
        };
        let folders: Vec<_> = listing
            .unreadable_folders
            .iter()
            .chain(&listing.invalid_name_folders)
            .cloned()
            .collect();
        if !folders.is_empty() {
            self.notice(
                item,
                IndexNotice::UnreadableFolders {
                    root: root.clone(),
                    folders,
                },
            );
        }
        let stamps =
            Reader::open(&self.path).and_then(|reader| reader.stamps(&root.volume_key, &root.path));
        match stamps {
            Ok(stamps) => {
                let plan = catalog_scan::plan(
                    &listing,
                    &stamps,
                    catalog_scan::is_fat(&root.volume_key),
                    full,
                );
                let mut marks: Vec<_> = plan
                    .missing
                    .into_iter()
                    .map(|(folder, file_name)| Mark::Missing { folder, file_name })
                    .collect();
                // Both lists are sorted by (folder, file name). Preserve the exact listing
                // stamp, even on volumes where planning tolerates rounded timestamps.
                let mut found = plan.found.iter().peekable();
                for stamp in listing.images {
                    if found.peek().is_some_and(|(folder, file_name)| {
                        *folder == stamp.folder && *file_name == stamp.file_name
                    }) {
                        found.next();
                        marks.push(Mark::Found(stamp));
                    }
                }
                Some((plan.read, marks))
            }
            Err(error) => {
                self.notice(
                    item,
                    IndexNotice::ListingFailed {
                        root: root.clone(),
                        error: error.to_string(),
                    },
                );
                None
            }
        }
    }

    fn read_chunk(
        &self,
        item: &Item,
        root_dir: &Path,
        reader: &mut Option<Box<dyn CatalogReads>>,
        paths: &[PathBuf],
    ) -> (ImageReads, Option<ReadFailure>) {
        match self.read(item, root_dir, reader, paths) {
            Ok(values) => return (values, None),
            Err(ReadFailure::Tool(_)) => {}
            Err(failure) => return (Vec::new(), Some(failure)),
        }
        let mut values = Vec::new();
        let mut failed = None;
        for path in paths {
            if !self.ready(item) {
                return (Vec::new(), Some(ReadFailure::Stopped));
            }
            match self.read(item, root_dir, reader, std::slice::from_ref(path)) {
                Ok(read) => {
                    values.extend(failed.take());
                    values.extend(read);
                }
                Err(ReadFailure::Tool(error)) => {
                    if failed.is_some() {
                        return (values, Some(ReadFailure::Tool(error)));
                    }
                    failed = Some((path.clone(), Err(error)));
                }
                Err(failure @ ReadFailure::Start(_)) => return (values, Some(failure)),
                Err(failure) => return (Vec::new(), Some(failure)),
            }
        }
        values.extend(failed);
        (values, None)
    }

    fn read(
        &self,
        item: &Item,
        root_dir: &Path,
        reader: &mut Option<Box<dyn CatalogReads>>,
        paths: &[PathBuf],
    ) -> Result<ImageReads, ReadFailure> {
        if self.cancelled(item) {
            return Err(ReadFailure::Stopped);
        }
        if self.gone.load(Relaxed) || !(self.shared.volume_check)(&item.root) {
            return Err(ReadFailure::DiskGone);
        }
        if local_dir(root_dir).is_err() {
            return Err(ReadFailure::RootNotFound);
        }
        let paths: Vec<_> = paths
            .iter()
            .filter(|path| local_file(path))
            .cloned()
            .collect();
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        if reader.is_none() {
            *reader = Some((self.reads)().map_err(ReadFailure::Start)?);
        }
        let result = reader
            .as_mut()
            .ok_or_else(|| ReadFailure::Tool("No metadata reader.".into()))?
            .read(&paths, &self.shared.stop);
        if result.is_err() {
            *reader = None;
        }
        if self.cancelled(item) {
            return Err(ReadFailure::Stopped);
        }
        if self.gone.load(Relaxed) || !(self.shared.volume_check)(&item.root) {
            return Err(ReadFailure::DiskGone);
        }
        if local_dir(root_dir).is_err() {
            return Err(ReadFailure::RootNotFound);
        }
        result
            .map(|mut values| {
                values.retain(|(path, _)| local_file(path));
                values
            })
            .map_err(ReadFailure::Tool)
    }
}

fn image_record(
    item: &Item,
    path: &Path,
    stamp: &ListedImage,
    summary: Option<&crate::filter_values::ExifSummary>,
    values: Option<CatalogValues>,
) -> ImageRecord {
    let mut record = ImageRecord {
        volume_key: item.root.volume_key.clone(),
        folder: stamp.folder.clone(),
        file_name: stamp.file_name.clone(),
        size: stamp.size,
        mtime_ns: stamp.mtime_ns,
        sidecar_size: stamp.sidecar.map(|(size, _)| size),
        sidecar_mtime_ns: stamp.sidecar.map(|(_, mtime)| mtime),
        unreadable: values.is_none(),
        file_type: None,
        stars: None,
        label: None,
        capture_time: None,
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
    };
    if let Some(values) = values {
        let capture = values
            .xmp_capture_time
            .as_deref()
            .and_then(CaptureTime::parse);
        for (field, value) in exif_values_with_capture(path, summary, capture.as_ref()) {
            match (field, value) {
                (Field::FileType, Value::Text(value)) => record.file_type = Some(value),
                (Field::Camera, Value::Text(value)) => record.camera = Some(value),
                (Field::Lens, Value::Text(value)) => record.lens = Some(value),
                (Field::FocalLength, Value::Number(value)) => record.focal_length = Some(value),
                (Field::Aperture, Value::Number(value)) => record.aperture = Some(value),
                (Field::ExposureTime, Value::Number(value)) => record.exposure_time = Some(value),
                (Field::Iso, Value::Number(value)) => record.iso = Some(value),
                (Field::CaptureDate, Value::Date(value)) => record.capture_time = Some(value),
                _ => {}
            }
        }
        record.stars = values.rating.stars;
        record.label = values.rating.label;
        record.title = values.title.shown;
        record.description = values.description.shown;
        record.copyright_notice = values.copyright_notice.shown;
        record.headline = values.headline;
        record.city = values.city;
        record.country = values.country;
        record.location = values.location;
        record.keywords = values.keywords;
        record.person_shown = values.person_shown;
        record.creators = values.creators;
        if let Some((latitude, longitude)) = values.position {
            record.latitude = Some(latitude);
            record.longitude = Some(longitude);
        }
        for (field, texts) in [
            (LanguageField::Title, values.title.others),
            (LanguageField::Description, values.description.others),
            (
                LanguageField::CopyrightNotice,
                values.copyright_notice.others,
            ),
        ] {
            record
                .other_languages
                .extend(texts.into_iter().map(|text| (field, text)));
        }
    }
    record.clear_invalid();
    record
}

// Keep the real catalog and filesystem in these tests. Only the metadata reads are faked.
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::catalog_volumes::relative_path;
    use rawstride_metadata::{LanguageTexts, Rating};
    use std::fs::{self, File};
    use std::sync::atomic::AtomicUsize;

    const LIMIT: Duration = Duration::from_secs(10);

    fn until(mut condition: impl FnMut() -> bool) {
        let start = Instant::now();
        while !condition() {
            assert!(start.elapsed() < LIMIT, "timed out waiting for the catalog");
            thread::sleep(WAIT);
        }
    }

    fn values() -> CatalogValues {
        CatalogValues {
            rating: Rating {
                stars: Some(3),
                label: Some("Green".into()),
            },
            xmp_capture_time: Some("2024:02:03 04:05:06".into()),
            title: LanguageTexts {
                shown: Some("Title".into()),
                others: vec!["Titre".into()],
            },
            description: LanguageTexts {
                shown: Some("Description".into()),
                others: vec!["Beschreibung".into()],
            },
            copyright_notice: LanguageTexts {
                shown: Some("Copyright".into()),
                others: vec!["Droits".into()],
            },
            headline: Some("Headline".into()),
            city: Some("City".into()),
            country: Some("Country".into()),
            location: Some("Location".into()),
            keywords: vec!["Keyword".into()],
            person_shown: vec!["Person".into()],
            creators: vec!["Creator".into()],
            position: Some((55.0, 12.0)),
        }
    }

    type Behavior = dyn Fn(&[PathBuf]) -> Result<ImageReads, String> + Send + Sync;

    struct Fake {
        calls: Mutex<Vec<Vec<PathBuf>>>,
        blocked: AtomicBool,
        active: AtomicUsize,
        peak: AtomicUsize,
        behavior: Mutex<Arc<Behavior>>,
    }

    impl Fake {
        fn set(
            &self,
            behavior: impl Fn(&[PathBuf]) -> Result<ImageReads, String> + Send + Sync + 'static,
        ) {
            *lock(&self.behavior) = Arc::new(behavior);
        }

        fn calls(&self) -> Vec<Vec<PathBuf>> {
            std::mem::take(&mut *lock(&self.calls))
        }
    }

    fn answers(paths: &[PathBuf]) -> ImageReads {
        paths
            .iter()
            .map(|path| (path.clone(), Ok(values())))
            .collect()
    }

    struct FakeReads(Arc<Fake>);

    impl CatalogReads for FakeReads {
        fn read(&mut self, images: &[PathBuf], _: &AtomicBool) -> Result<ImageReads, String> {
            let active = self.0.active.fetch_add(1, Relaxed) + 1;
            self.0.peak.fetch_max(active, Relaxed);
            lock(&self.0.calls).push(images.to_vec());
            // Intentionally ignore stop here to exercise an uncooperative reader.
            until(|| !self.0.blocked.load(Relaxed));
            let behavior = lock(&self.0.behavior).clone();
            let result = behavior(images);
            self.0.active.fetch_sub(1, Relaxed);
            result
        }
    }

    struct Fixture {
        dir: PathBuf,
        catalog: CatalogShell,
        index: CatalogIndex,
        fake: Arc<Fake>,
    }

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "rawstride-index-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            let path = dir.join("catalog.sqlite");
            let mut catalog = CatalogShell::new(Some(path.clone()));
            catalog.turn_on();
            assert_eq!(catalog.state(), &CatalogState::Open);
            let fake = Arc::new(Fake {
                calls: Mutex::default(),
                blocked: AtomicBool::new(false),
                active: AtomicUsize::new(0),
                peak: AtomicUsize::new(0),
                behavior: Mutex::new(Arc::new(|paths| Ok(answers(paths)))),
            });
            let reader = fake.clone();
            let mut index = CatalogIndex::new(
                Some(path),
                Arc::new(move || Ok(Box::new(FakeReads(reader.clone())))),
            );
            index.volume_check = Arc::new(|_| true);
            Self {
                dir,
                catalog,
                index,
                fake,
            }
        }

        fn root(&self, name: &str, disk: &str) -> IndexRoot {
            let path = self.dir.join(name);
            fs::create_dir_all(&path).unwrap();
            let path = path.to_str().unwrap();
            let letter = path.chars().next().unwrap();
            IndexRoot {
                volume_key: disk.into(),
                label: Some(disk.into()),
                letter,
                path: relative_path(&format!("{letter}:\\"), path).unwrap(),
            }
        }

        fn path(root: &IndexRoot, name: &str) -> PathBuf {
            folder_on_letter(root.letter, &root.path).join(name)
        }

        fn put(root: &IndexRoot, name: &str) -> PathBuf {
            let path = Self::path(root, name);
            fs::write(&path, b"synthetic image").unwrap();
            path
        }

        fn reader(&self) -> Reader {
            Reader::open(self.catalog.path().unwrap()).unwrap()
        }

        fn image(&self, root: &IndexRoot, name: &str) -> Option<ImageRecord> {
            self.reader()
                .image(&root.volume_key, &root.path, name)
                .unwrap()
        }

        fn missing(&self, root: &IndexRoot, name: &str) -> bool {
            self.reader()
                .stamps(&root.volume_key, &root.path)
                .unwrap()
                .into_iter()
                .find(|stamp| stamp.file_name == name)
                .unwrap()
                .missing
        }

        fn poll(&mut self) -> Vec<IndexNotice> {
            assert_eq!(self.catalog.poll(), []);
            let notices = self.index.poll(&mut self.catalog);
            assert!(self.catalog.pending_writes() <= 2);
            notices
        }

        fn finish(&mut self) -> Vec<IndexNotice> {
            let mut notices = Vec::new();
            until(|| {
                notices.extend(self.poll());
                !self.index.running() && self.catalog.pending_writes() == 0
            });
            notices
        }

        fn scan(&mut self, root: &IndexRoot, full: bool) -> Vec<IndexNotice> {
            self.index.start(vec![root.clone()], full);
            self.finish()
        }

        fn block(&self) {
            self.fake.blocked.store(true, Relaxed);
        }

        fn release(&self) {
            self.fake.blocked.store(false, Relaxed);
        }

        fn wait_for_reads(&mut self, count: usize) {
            until(|| {
                self.poll();
                self.fake.active.load(Relaxed) == count
            });
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            self.index.stop();
            self.release();
            self.catalog.turn_off();
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn touch(path: &Path) {
        let file = File::options().write(true).open(path).unwrap();
        let old = file.metadata().unwrap().modified().unwrap();
        file.set_modified(old + Duration::from_secs(5)).unwrap();
    }

    fn rename_case(path: &Path, name: &str) -> PathBuf {
        let renamed = path.with_file_name(name);
        let intermediate = path.with_file_name("case-rename-tmp");
        fs::rename(path, &intermediate).unwrap();
        fs::rename(intermediate, &renamed).unwrap();
        renamed
    }

    struct Junction(PathBuf);

    impl Junction {
        fn new(path: PathBuf, target: &Path) -> Self {
            let output = std::process::Command::new("cmd.exe")
                .args(["/d", "/c", "mklink", "/j"])
                .arg(&path)
                .arg(target)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(path.is_dir());
            Self(path)
        }
    }

    impl Drop for Junction {
        fn drop(&mut self) {
            fs::remove_dir(&self.0).unwrap();
        }
    }

    #[test]
    fn skips_listing_when_a_root_or_its_ancestor_is_a_junction() {
        for root_is_junction in [true, false] {
            let mut fixture = Fixture::new();
            let root = fixture.root(r"parent\photos", "one");
            let sibling = fixture.root("sibling", "one");
            Fixture::put(&root, "old.jpg");
            fixture.scan(&root, false);
            fixture.fake.calls();
            let root_dir = folder_on_letter(root.letter, &root.path);
            let redirect = if root_is_junction {
                root_dir
            } else {
                root_dir.parent().unwrap().to_owned()
            };
            fs::rename(&redirect, fixture.dir.join("original")).unwrap();
            let target = fixture.dir.join("target");
            let target_root = if root_is_junction {
                target.clone()
            } else {
                target.join("photos")
            };
            fs::create_dir_all(&target_root).unwrap();
            fs::write(target_root.join("redirected.jpg"), b"redirected").unwrap();
            let _junction = Junction::new(redirect, &target);
            let sibling_image = Fixture::put(&sibling, "new.jpg");
            fixture
                .index
                .start(vec![root.clone(), sibling.clone()], false);
            assert_eq!(
                fixture.finish(),
                [
                    IndexNotice::RootNotFound { root: root.clone() },
                    IndexNotice::Finished,
                ]
            );
            assert_eq!(fixture.fake.calls(), [vec![sibling_image]]);
            assert!(!fixture.missing(&root, "old.jpg"));
            assert!(fixture.image(&root, "redirected.jpg").is_none());
            assert!(fixture.image(&sibling, "new.jpg").is_some());
        }
    }

    #[test]
    fn skips_a_subfolder_redirected_after_listing_and_before_reading() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let first = fixture.root(r"photos\a", "one");
        let second = fixture.root(r"photos\b", "one");
        let first_image = Fixture::put(&first, "first.jpg");
        Fixture::put(&second, "second.jpg");
        fixture.block();
        fixture.index.start(vec![root], false);
        fixture.wait_for_reads(1);
        let target = fixture.dir.join("moved");
        let folder = folder_on_letter(second.letter, &second.path);
        fs::rename(&folder, &target).unwrap();
        let _junction = Junction::new(folder, &target);
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![first_image]]);
        assert!(fixture.image(&first, "first.jpg").is_some());
        assert!(fixture.image(&second, "second.jpg").is_none());
    }

    #[test]
    fn skips_redirected_import_files_and_reads_local_files() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let redirected = fixture.root(r"photos\sub", "one");
        let import = Fixture::put(&redirected, "import.jpg");
        let local = Fixture::put(&root, "local.jpg");
        let target = fixture.dir.join("moved");
        let folder = folder_on_letter(redirected.letter, &redirected.path);
        fs::rename(&folder, &target).unwrap();
        let _junction = Junction::new(folder, &target);
        fixture.index.add_files(
            root.clone(),
            vec![
                (redirected.path.clone(), import),
                (root.path.clone(), local.clone()),
            ],
        );
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![local]]);
        assert!(fixture.image(&root, "local.jpg").is_some());
        assert!(fixture.image(&redirected, "import.jpg").is_none());
    }

    #[test]
    fn indexes_imports_with_different_directory_case_using_the_stored_spelling() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        let image = Fixture::put(&root, "import.jpg");
        let photos = image.parent().unwrap();
        let different_case = fixture.dir.join("photos").join("import.jpg");
        assert_ne!(different_case, image);
        assert!(different_case.is_file());
        Fixture::put(&root, "through-link.jpg");
        let alias = fixture.dir.join("alias");
        let _junction = Junction::new(alias.clone(), photos);
        let other = fixture.root("other", "one");
        let unrelated = Fixture::put(&other, "unrelated.jpg");
        Fixture::put(&root, "unrelated.jpg");

        fixture.index.add_files(
            root.clone(),
            vec![
                (root.path.clone(), different_case),
                (root.path.clone(), alias.join("through-link.jpg")),
                (root.path.clone(), unrelated),
            ],
        );
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![image]]);
        assert_eq!(
            fixture.image(&root, "import.jpg").unwrap().folder,
            root.path
        );
        assert!(fixture.image(&root, "through-link.jpg").is_none());
        assert!(fixture.image(&root, "unrelated.jpg").is_none());
    }

    #[test]
    fn rejects_a_prepared_record_whose_subfolder_is_redirected() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let subfolder = fixture.root(r"photos\sub", "one");
        Fixture::put(&subfolder, "new.jpg");
        fixture.index.start(vec![root], false);
        until(|| lock(&fixture.index.live).is_empty());
        let target = fixture.dir.join("moved");
        let folder = folder_on_letter(subfolder.letter, &subfolder.path);
        fs::rename(&folder, &target).unwrap();
        // The junction resolves to the same file with exactly the prepared stamp.
        let _junction = Junction::new(folder, &target);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.image(&subfolder, "new.jpg").is_none());
    }

    #[test]
    fn rejects_prepared_missing_and_found_marks_whose_subfolder_is_redirected() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let subfolder = fixture.root(r"photos\sub", "one");
        let missing = Fixture::put(&subfolder, "missing.jpg");
        let found = Fixture::put(&subfolder, "found.jpg");
        let backup = fixture.dir.join("backup.jpg");
        fixture.scan(&root, false);
        fs::rename(&found, &backup).unwrap();
        fixture.scan(&root, false);
        assert!(fixture.missing(&subfolder, "found.jpg"));
        assert!(!fixture.missing(&subfolder, "missing.jpg"));

        fs::rename(&backup, &found).unwrap();
        fs::remove_file(missing).unwrap();
        fixture.index.start(vec![root.clone()], false);
        until(|| lock(&fixture.index.live).is_empty());
        let target = fixture.dir.join("moved");
        let folder = folder_on_letter(subfolder.letter, &subfolder.path);
        fs::rename(&folder, &target).unwrap();
        let _junction = Junction::new(folder, &target);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.missing(&subfolder, "found.jpg"));
        assert!(!fixture.missing(&subfolder, "missing.jpg"));
    }

    #[test]
    fn maps_metadata_and_stamps_in_folder_chunks() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let nested = fixture.root("photos/child", "one");
        let jpeg = Fixture::path(&root, "real.jpg");
        fs::write(
            &jpeg,
            include_bytes!("../../rawstride-metadata/tests/golden/full.jpg"),
        )
        .unwrap();
        let raw = Fixture::put(&root, "raw.arw");
        fs::write(raw.with_extension("xmp"), b"sidecar").unwrap();
        let other = Fixture::put(&root, "other.tif");
        let child = Fixture::put(&nested, "child.jpg");
        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        let calls = fixture.fake.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].len(), 3);
        assert_eq!(calls[1], std::slice::from_ref(&child));

        for (root, path) in [
            (&root, jpeg),
            (&root, raw),
            (&root, other),
            (&nested, child),
        ] {
            let stamp = catalog_scan::stamp_file(&path, &root.path).unwrap();
            let image = fixture.image(root, &stamp.file_name).unwrap();
            let expected = values();
            assert_eq!(image.volume_key, root.volume_key);
            assert_eq!(image.folder, root.path);
            assert_eq!((image.size, image.mtime_ns), (stamp.size, stamp.mtime_ns));
            assert_eq!(
                image.sidecar_size.zip(image.sidecar_mtime_ns),
                stamp.sidecar
            );
            assert_eq!(image.stars, expected.rating.stars);
            assert_eq!(image.label, expected.rating.label);
            assert_eq!(image.title, expected.title.shown);
            assert_eq!(image.description, expected.description.shown);
            assert_eq!(image.copyright_notice, expected.copyright_notice.shown);
            assert_eq!(image.headline, expected.headline);
            assert_eq!(image.city, expected.city);
            assert_eq!(image.country, expected.country);
            assert_eq!(image.location, expected.location);
            assert_eq!(image.keywords, expected.keywords);
            assert_eq!(image.person_shown, expected.person_shown);
            assert_eq!(image.creators, expected.creators);
            assert_eq!(image.latitude.zip(image.longitude), expected.position);
            assert_eq!(
                image.other_languages,
                [
                    (LanguageField::Title, "Titre".into()),
                    (LanguageField::Description, "Beschreibung".into()),
                    (LanguageField::CopyrightNotice, "Droits".into()),
                ]
            );
            assert!(!image.unreadable);
            let summary = rawstride_raw::inspect(&path)
                .ok()
                .as_ref()
                .map(exif_summary);
            let capture = expected
                .xmp_capture_time
                .as_deref()
                .and_then(CaptureTime::parse);
            let mut actual = Vec::new();
            for (field, value) in [
                (Field::FileType, image.file_type.map(Value::Text)),
                (Field::Camera, image.camera.map(Value::Text)),
                (Field::Lens, image.lens.map(Value::Text)),
                (Field::FocalLength, image.focal_length.map(Value::Number)),
                (Field::Aperture, image.aperture.map(Value::Number)),
                (Field::ExposureTime, image.exposure_time.map(Value::Number)),
                (Field::Iso, image.iso.map(Value::Number)),
                (Field::CaptureDate, image.capture_time.map(Value::Date)),
            ] {
                actual.extend(value.map(|value| (field, value)));
            }
            assert_eq!(
                actual,
                exif_values_with_capture(&path, summary.as_ref(), capture.as_ref())
            );
        }
    }

    #[test]
    fn reads_only_changed_images_on_a_change_check() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let changed = Fixture::put(&root, "changed.jpg");
        Fixture::put(&root, "same.jpg");
        fixture.scan(&root, false);
        assert_eq!(fixture.fake.calls()[0].len(), 2);
        fixture.scan(&root, false);
        assert!(fixture.fake.calls().is_empty());
        touch(&changed);
        fixture.scan(&root, false);
        assert_eq!(fixture.fake.calls(), [vec![changed]]);
    }

    #[test]
    fn marks_missing_and_clears_the_mark_when_the_same_file_returns() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "back.jpg");
        fixture.scan(&root, false);
        fixture.fake.calls();
        let elsewhere = fixture.dir.join("elsewhere.jpg");
        fs::rename(&path, &elsewhere).unwrap();
        fixture.scan(&root, false);
        assert!(fixture.missing(&root, "back.jpg"));
        fs::rename(elsewhere, path).unwrap();
        fixture.scan(&root, false);
        assert!(!fixture.missing(&root, "back.jpg"));
        assert!(fixture.fake.calls().is_empty());
    }

    #[test]
    fn remembers_an_unreadable_file_until_its_stamp_changes() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "unreadable.jpg");
        fixture.fake.set(|paths| {
            Ok(paths
                .iter()
                .map(|path| (path.clone(), Err("bad image".into())))
                .collect())
        });
        assert_eq!(
            fixture.scan(&root, false),
            [
                IndexNotice::Unreadable {
                    paths: vec![path.clone()]
                },
                IndexNotice::Finished,
            ]
        );
        let image = fixture.image(&root, "unreadable.jpg").unwrap();
        assert!(image.unreadable);
        assert!(image.title.is_none() && image.file_type.is_none());
        fixture.fake.calls();
        fixture.scan(&root, false);
        assert!(fixture.fake.calls().is_empty());
        touch(&path);
        fixture.fake.set(|paths| Ok(answers(paths)));
        fixture.scan(&root, false);
        assert_eq!(fixture.fake.calls(), [vec![path]]);
        assert!(!fixture.image(&root, "unreadable.jpg").unwrap().unreadable);
    }

    #[test]
    fn a_failed_tool_leaves_the_chunk_for_the_next_check() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        for name in ["a.jpg", "b.jpg", "c.jpg"] {
            Fixture::put(&root, name);
        }
        fixture.fake.set(|_| Err("broken tool".into()));
        assert_eq!(
            fixture.scan(&root, false),
            [
                IndexNotice::ReadsFailed {
                    root: root.clone(),
                    error: "broken tool".into()
                },
                IndexNotice::Finished,
            ]
        );
        assert_eq!(fixture.reader().image_count().unwrap(), 0);
        assert_eq!(
            fixture
                .fake
                .calls()
                .iter()
                .map(Vec::len)
                .collect::<Vec<_>>(),
            [3, 1, 1]
        );
        fixture.fake.set(|paths| Ok(answers(paths)));
        fixture.scan(&root, false);
        assert_eq!(fixture.reader().image_count().unwrap(), 3);
    }

    #[test]
    fn isolates_a_crashing_image_and_continues_the_disk_queue() {
        let mut fixture = Fixture::new();
        let first = fixture.root("first", "one");
        let next = fixture.root("next", "one");
        Fixture::put(&first, "a.jpg");
        let crashing = Fixture::put(&first, "b.jpg");
        Fixture::put(&first, "c.jpg");
        Fixture::put(&next, "d.jpg");
        let bad = crashing.clone();
        fixture.fake.set(move |paths| {
            if paths.contains(&bad) {
                Err("bad input".into())
            } else {
                Ok(answers(paths))
            }
        });
        fixture
            .index
            .start(vec![first.clone(), next.clone()], false);
        assert_eq!(
            fixture.finish(),
            [
                IndexNotice::Unreadable {
                    paths: vec![crashing]
                },
                IndexNotice::Finished,
            ]
        );
        assert!(fixture.image(&first, "b.jpg").unwrap().unreadable);
        for (root, name) in [(&first, "a.jpg"), (&first, "c.jpg"), (&next, "d.jpg")] {
            assert_eq!(
                fixture.image(root, name).unwrap().title,
                values().title.shown
            );
        }
        assert_eq!(
            fixture
                .fake
                .calls()
                .iter()
                .map(Vec::len)
                .collect::<Vec<_>>(),
            [3, 1, 1, 1, 1]
        );
    }

    #[test]
    fn clears_invalid_position() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "position.jpg");
        fixture.fake.set(|paths| {
            let mut answer = values();
            answer.position = Some((95.0, 12.0));
            Ok(paths
                .iter()
                .map(|path| (path.clone(), Ok(answer.clone())))
                .collect())
        });
        fixture.scan(&root, false);
        let image = fixture.image(&root, "position.jpg").unwrap();
        assert_eq!((image.latitude, image.longitude), (None, None));
    }

    #[test]
    fn bounds_read_chunks_and_pending_write_batches() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        for i in 0..450 {
            Fixture::put(&root, &format!("{i:03}.jpg"));
        }
        fixture.scan(&root, false);
        assert_eq!(fixture.index.upsert_batches, [200, 200, 50]);
        let calls = fixture.fake.calls();
        assert_eq!(calls.iter().map(Vec::len).sum::<usize>(), 450);
        assert!(calls.iter().all(|chunk| chunk.len() <= READ_CHUNK));
        assert_eq!(fixture.reader().image_count().unwrap(), 450);
    }

    #[test]
    fn drops_a_record_if_the_file_changes_during_its_read() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "changed.jpg");
        fixture.fake.set(|paths| {
            let answer = answers(paths);
            touch(&paths[0]);
            Ok(answer)
        });
        fixture.scan(&root, false);
        assert!(fixture.image(&root, "changed.jpg").is_none());
        fixture.fake.calls();
        fixture.fake.set(|paths| Ok(answers(paths)));
        fixture.scan(&root, false);
        assert_eq!(fixture.fake.calls(), [vec![path]]);
        assert!(fixture.image(&root, "changed.jpg").is_some());
    }

    #[test]
    fn pause_before_start_holds_reads_until_resume() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "paused.jpg");
        let imports = fixture.root("imports", "one");
        let imported = Fixture::put(&imports, "import.jpg");
        fixture.index.pause();
        fixture.index.start(vec![root.clone()], false);
        fixture.index.add_files(
            imports.clone(),
            vec![(imports.path.clone(), imported.clone())],
        );
        for _ in 0..5 {
            fixture.poll();
            thread::sleep(WAIT);
        }
        let progress = fixture.index.progress().unwrap();
        assert!(progress.paused);
        assert_eq!((progress.done, progress.total), (0, 1));
        assert!(fixture.fake.calls().is_empty());
        fixture.index.resume();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![path], vec![imported]]);
        assert!(fixture.image(&root, "paused.jpg").is_some());
    }

    #[test]
    fn give_way_before_start_holds_reads_until_cleared() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "photo.jpg");
        fixture.index.give_way(HashMap::from([(
            root.letter.to_ascii_lowercase(),
            Instant::now() + Duration::from_secs(3600),
        )]));
        fixture.index.start(vec![root.clone()], false);
        for _ in 0..5 {
            fixture.poll();
            thread::sleep(WAIT);
        }
        let progress = fixture.index.progress().unwrap();
        assert!(!fixture.index.paused());
        assert!(!progress.paused);
        assert_eq!((progress.done, progress.total), (0, 0));
        assert!(fixture.fake.calls().is_empty());
        fixture.index.give_way(HashMap::new());
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![path]]);
        assert!(fixture.image(&root, "photo.jpg").is_some());
    }

    #[test]
    fn an_expired_deadline_and_another_drive_do_not_hold_reads() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "photo.jpg");
        let letter = root.letter.to_ascii_uppercase();
        let other = if letter == 'Z' { 'Y' } else { 'Z' };
        let now = Instant::now();
        fixture.index.give_way(HashMap::from([
            (letter, now - Duration::from_secs(1)),
            (other, now + Duration::from_secs(3600)),
        ]));
        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![path]]);
        assert!(fixture.image(&root, "photo.jpg").is_some());
    }

    #[test]
    fn stop_releases_a_worker_giving_way() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "photo.jpg");
        fixture.index.give_way(HashMap::from([(
            root.letter,
            Instant::now() + Duration::from_secs(3600),
        )]));
        fixture.index.start(vec![root.clone()], false);
        let queue = fixture.index.run.as_ref().unwrap().disks[0].queue.clone();
        until(|| lock(&queue).active_path.as_deref() == Some(root.path.as_str()));
        fixture.index.stop();
        assert!(!fixture.index.running());
        until(|| !lock(&fixture.index.live).contains(&root.volume_key));
        assert!(fixture.fake.calls().is_empty());
    }

    #[test]
    fn forgetting_a_root_releases_its_worker_and_drops_its_reads() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "photo.jpg");
        fixture.index.give_way(HashMap::from([(
            root.letter,
            Instant::now() + Duration::from_secs(3600),
        )]));
        fixture.index.start(vec![root.clone()], false);
        let queue = fixture.index.run.as_ref().unwrap().disks[0].queue.clone();
        until(|| lock(&queue).active_path.as_deref() == Some(root.path.as_str()));
        fixture.index.forget_root(&root.volume_key, &root.path);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.fake.calls().is_empty());
        assert!(fixture.image(&root, "photo.jpg").is_none());
    }

    #[test]
    fn stop_returns_with_blocked_threads_and_retains_their_slots() {
        let mut fixture = Fixture::new();
        let one = fixture.root("one", "one");
        let two = fixture.root("two", "two");
        let three = fixture.root("three", "three");
        Fixture::put(&one, "old.jpg");
        Fixture::put(&two, "old.jpg");
        let new = Fixture::put(&three, "new.jpg");
        fixture.block();
        fixture.index.start(vec![one.clone(), two.clone()], false);
        fixture.wait_for_reads(2);
        let start = Instant::now();
        fixture.index.stop();
        assert!(start.elapsed() < Duration::from_secs(1));
        assert!(!fixture.index.running());
        fixture.index.start(vec![three.clone()], false);
        for _ in 0..5 {
            fixture.poll();
            thread::sleep(WAIT);
        }
        assert_eq!(fixture.fake.calls().len(), 2);
        assert!(fixture.index.progress().unwrap().disks.is_empty());
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![new]]);
        assert_eq!(fixture.reader().image_count().unwrap(), 1);
    }

    #[test]
    fn forgetting_then_readding_a_root_drops_only_the_old_item() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "photo.jpg");
        fixture.block();
        fixture.fake.set(|paths| {
            Ok(paths
                .iter()
                .map(|path| (path.clone(), Err("old read".into())))
                .collect())
        });
        fixture.index.start(vec![root.clone()], false);
        fixture.wait_for_reads(1);
        fixture.index.forget_root(&root.volume_key, &root.path);
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.image(&root, "photo.jpg").is_none());

        fixture.block();
        fixture.index.start(vec![root.clone()], false);
        fixture.wait_for_reads(1);
        fixture.index.forget_root(&root.volume_key, &root.path);
        fixture.index.start(vec![root.clone()], false);
        fixture.fake.set(|paths| Ok(answers(paths)));
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(
            fixture.fake.calls(),
            [vec![path.clone()], vec![path.clone()], vec![path]]
        );
        assert!(!fixture.image(&root, "photo.jpg").unwrap().unreadable);
    }

    #[test]
    fn stop_releases_paused_workers_without_resuming() {
        let mut fixture = Fixture::new();
        let one = fixture.root("one", "one");
        let two = fixture.root("two", "two");
        let three = fixture.root("three", "three");
        for root in [&one, &two, &three] {
            Fixture::put(root, "photo.jpg");
        }
        fixture.index.pause();
        fixture.index.start(vec![one, two], false);
        assert_eq!(fixture.index.progress().unwrap().disks, ["one", "two"]);
        fixture.index.stop();
        fixture.index.start(vec![three], false);
        until(|| {
            fixture.poll();
            fixture.index.progress().unwrap().disks == ["three"]
        });
        assert!(fixture.index.paused());
        assert!(fixture.fake.calls().is_empty());
        fixture.index.resume();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
    }

    #[test]
    fn disk_removed_during_read_discards_missing_changes_from_all_its_roots() {
        let mut fixture = Fixture::new();
        let first = fixture.root("first", "one");
        let second = fixture.root("second", "one");
        let old_first = Fixture::put(&first, "old.jpg");
        let old_second = Fixture::put(&second, "old.jpg");
        fixture
            .index
            .start(vec![first.clone(), second.clone()], false);
        fixture.finish();
        fs::remove_file(old_first).unwrap();
        fs::remove_file(old_second).unwrap();
        Fixture::put(&second, "new.jpg");
        let connected = Arc::new(AtomicBool::new(true));
        let volume_check = connected.clone();
        fixture.index.volume_check = Arc::new(move |_| volume_check.load(Relaxed));
        fixture.fake.set(|_| Err("disk disconnected".into()));
        fixture.block();
        fixture
            .index
            .start(vec![first.clone(), second.clone()], false);
        fixture.wait_for_reads(1);
        for _ in 0..5 {
            assert!(fixture.poll().is_empty());
            thread::sleep(WAIT);
        }
        assert!(!fixture.missing(&first, "old.jpg"));
        assert!(!fixture.missing(&second, "old.jpg"));
        connected.store(false, Relaxed);
        for root in [&first, &second] {
            fs::remove_dir_all(folder_on_letter(root.letter, &root.path)).unwrap();
        }
        fixture.release();
        assert_eq!(
            fixture.finish(),
            [
                IndexNotice::DiskGone {
                    root: second.clone()
                },
                IndexNotice::Finished
            ]
        );
        assert!(fixture.image(&second, "new.jpg").is_none());
        assert!(!fixture.missing(&first, "old.jpg"));
        assert!(!fixture.missing(&second, "old.jpg"));
    }

    #[test]
    fn a_prepared_missing_mark_is_dropped_when_the_file_returns_before_poll() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let image = Fixture::put(&root, "old.jpg");
        fixture.scan(&root, false);
        let backup = fixture.dir.join("backup.jpg");
        fs::rename(&image, &backup).unwrap();
        fixture.index.start(vec![root.clone()], false);
        // A single mark batch fits in the channel without polling.
        until(|| lock(&fixture.index.live).is_empty());
        fs::rename(backup, image).unwrap();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(!fixture.missing(&root, "old.jpg"));
    }

    #[test]
    fn a_found_mark_is_dropped_if_the_restored_image_or_sidecar_changes() {
        for change_before_poll in [false, true] {
            let mut fixture = Fixture::new();
            let root = fixture.root("photos", "one");
            let sibling = fixture.root("sibling", "one");
            let image = Fixture::put(&root, "old.arw");
            let sidecar = Fixture::put(&root, "old.xmp");
            fixture.scan(&root, false);
            let backup = fixture.dir.join("backup.arw");
            fs::rename(&image, &backup).unwrap();
            fixture.scan(&root, false);
            assert!(fixture.missing(&root, "old.arw"));
            fs::rename(backup, &image).unwrap();
            fixture.fake.calls();
            let new_image = Fixture::put(&sibling, "new.jpg");

            if change_before_poll {
                fixture.index.start(vec![root.clone()], false);
                until(|| lock(&fixture.index.live).is_empty());
                touch(&image);
            } else {
                fixture.block();
                fixture.index.start(vec![root.clone(), sibling], false);
                fixture.wait_for_reads(1);
                assert_eq!(fixture.fake.calls(), [vec![new_image]]);
                fs::write(sidecar, b"changed sidecar").unwrap();
                fixture.release();
            }
            assert_eq!(fixture.finish(), [IndexNotice::Finished]);
            assert!(fixture.missing(&root, "old.arw"));
            fixture.fake.calls();
            fixture.scan(&root, false);
            assert_eq!(fixture.fake.calls(), [vec![image]]);
            assert!(!fixture.missing(&root, "old.arw"));
        }
    }

    #[test]
    fn a_renamed_root_does_not_discard_prepared_records_from_a_sibling() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let sibling = fixture.root("sibling", "one");
        Fixture::put(&root, "new.jpg");
        Fixture::put(&sibling, "new.jpg");
        fixture
            .index
            .start(vec![root.clone(), sibling.clone()], false);
        // The root's prepared records fill the channel while the sibling reads.
        until(|| lock(&fixture.fake.calls).len() == 2);
        fs::rename(
            folder_on_letter(root.letter, &root.path),
            fixture.dir.join("renamed"),
        )
        .unwrap();
        assert_eq!(
            fixture.finish(),
            [
                IndexNotice::RootNotFound { root: root.clone() },
                IndexNotice::Finished,
            ]
        );
        assert!(fixture.image(&root, "new.jpg").is_none());
        assert!(fixture.image(&sibling, "new.jpg").is_some());
    }

    #[test]
    fn a_renamed_root_does_not_discard_deferred_marks_from_a_sibling() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let sibling = fixture.root("sibling", "one");
        let old = Fixture::put(&root, "old.jpg");
        let sibling_old = Fixture::put(&sibling, "old.jpg");
        fixture
            .index
            .start(vec![root.clone(), sibling.clone()], false);
        fixture.finish();
        fs::remove_file(old).unwrap();
        fs::remove_file(sibling_old).unwrap();
        Fixture::put(&sibling, "new.jpg");
        fixture.block();
        fixture
            .index
            .start(vec![root.clone(), sibling.clone()], false);
        fixture.wait_for_reads(1);
        fs::rename(
            folder_on_letter(root.letter, &root.path),
            fixture.dir.join("renamed"),
        )
        .unwrap();
        fixture.release();
        assert_eq!(
            fixture.finish(),
            [
                IndexNotice::RootNotFound { root: root.clone() },
                IndexNotice::Finished,
            ]
        );
        assert!(!fixture.missing(&root, "old.jpg"));
        assert!(fixture.missing(&sibling, "old.jpg"));
        assert!(fixture.image(&sibling, "new.jpg").is_some());
    }

    #[test]
    fn a_root_renamed_during_a_failed_read_leaves_the_sibling_queued() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let sibling = fixture.root("sibling", "one");
        let renamed_image = Fixture::put(&root, "new.jpg");
        Fixture::put(&sibling, "new.jpg");
        fixture.fake.set(move |paths| {
            if paths.contains(&renamed_image) {
                Err("root renamed".into())
            } else {
                Ok(answers(paths))
            }
        });
        fixture.block();
        fixture
            .index
            .start(vec![root.clone(), sibling.clone()], false);
        fixture.wait_for_reads(1);
        fs::rename(
            folder_on_letter(root.letter, &root.path),
            fixture.dir.join("renamed"),
        )
        .unwrap();
        fixture.release();
        assert_eq!(
            fixture.finish(),
            [
                IndexNotice::RootNotFound { root: root.clone() },
                IndexNotice::Finished,
            ]
        );
        assert!(fixture.image(&root, "new.jpg").is_none());
        assert!(fixture.image(&sibling, "new.jpg").is_some());
        assert_eq!(fixture.fake.calls().len(), 2);
    }

    #[test]
    fn rejects_a_replacement_volume_before_using_a_queued_root() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "original");
        let old = Fixture::put(&root, "old.jpg");
        fixture.scan(&root, false);
        fixture.fake.calls();
        fs::remove_file(old).unwrap();
        Fixture::put(&root, "replacement.jpg");
        let original_present = Arc::new(AtomicBool::new(true));
        let present = original_present.clone();
        fixture.index.volume_check = Arc::new(move |_| present.load(Relaxed));
        fixture.index.pause();
        fixture.index.start(vec![root.clone()], false);
        original_present.store(false, Relaxed);
        fixture.index.resume();
        assert_eq!(
            fixture.finish(),
            [
                IndexNotice::DiskGone { root: root.clone() },
                IndexNotice::Finished,
            ]
        );
        assert!(fixture.fake.calls().is_empty());
        assert!(!fixture.missing(&root, "old.jpg"));
        assert!(fixture.image(&root, "replacement.jpg").is_none());
    }

    #[test]
    fn rejects_prepared_records_and_missing_updates_after_a_letter_is_reused() {
        for missing in [false, true] {
            let mut fixture = Fixture::new();
            let root = fixture.root("photos", "original");
            let old = Fixture::put(&root, "old.jpg");
            fixture.scan(&root, false);
            if missing {
                fs::remove_file(old).unwrap();
            } else {
                Fixture::put(&root, "new.jpg");
            }
            let original_present = Arc::new(AtomicBool::new(true));
            let present = original_present.clone();
            fixture.index.volume_check = Arc::new(move |_| present.load(Relaxed));
            fixture.index.start(vec![root.clone()], false);
            // Leave the worker's one batch in the channel until the drive letter changes.
            until(|| lock(&fixture.index.live).is_empty());
            original_present.store(false, Relaxed);
            assert_eq!(
                fixture.finish(),
                [
                    IndexNotice::DiskGone { root: root.clone() },
                    IndexNotice::Finished,
                ]
            );
            assert!(!fixture.missing(&root, "old.jpg"));
            assert!(fixture.image(&root, "new.jpg").is_none());
        }
    }

    #[test]
    fn forgetting_queued_imports_subtracts_their_progress_while_another_disk_reads() {
        let mut fixture = Fixture::new();
        let active = fixture.root("active", "one");
        let forgotten = fixture.root("forgotten", "two");
        Fixture::put(&active, "active.jpg");
        let a = Fixture::put(&forgotten, "a.jpg");
        let b = Fixture::put(&forgotten, "b.jpg");
        fixture.block();
        fixture.index.start(vec![active], false);
        fixture.wait_for_reads(1);
        fixture.index.pause();
        fixture.index.add_files(
            forgotten.clone(),
            vec![(forgotten.path.clone(), a), (forgotten.path.clone(), b)],
        );
        assert_eq!(fixture.index.progress().unwrap().total, 3);
        fixture
            .index
            .forget_root(&forgotten.volume_key, &forgotten.path);
        fixture.index.resume();
        let progress = fixture.index.progress().unwrap();
        assert_eq!((progress.done, progress.total), (0, 1));
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
    }

    #[test]
    fn a_failed_disk_subtracts_discarded_reads_while_another_disk_is_active() {
        let mut fixture = Fixture::new();
        let failed = fixture.root("failed", "one");
        let next = fixture.root("queued", "one");
        let active = fixture.root("active", "two");
        let pending = Fixture::put(&next, "pending.jpg");
        let active_path = Fixture::put(&active, "active.jpg");
        Fixture::put(&failed, "a.jpg");
        Fixture::put(&failed, "b.jpg");
        let keep_reading = Arc::new(AtomicBool::new(true));
        let blocked = keep_reading.clone();
        fixture.fake.set(move |paths| {
            if paths.contains(&active_path) {
                until(|| !blocked.load(Relaxed));
                Ok(answers(paths))
            } else {
                Err("broken tool".into())
            }
        });
        fixture.block();
        fixture.index.start(vec![failed.clone(), active], false);
        fixture.wait_for_reads(2);
        fixture
            .index
            .add_files(next.clone(), vec![(next.path.clone(), pending)]);
        assert_eq!(fixture.index.progress().unwrap().total, 4);
        fixture.release();
        let mut notices = Vec::new();
        until(|| {
            notices.extend(fixture.poll());
            !notices.is_empty() && fixture.index.progress().unwrap().disks == ["two"]
        });
        let progress = fixture.index.progress().unwrap();
        keep_reading.store(false, Relaxed);
        assert_eq!((progress.done, progress.total), (0, 1));
        assert_eq!(
            notices,
            [IndexNotice::ReadsFailed {
                root: failed,
                error: "broken tool".into()
            }]
        );
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.image(&next, "pending.jpg").is_none());
    }

    #[test]
    fn absent_root_does_not_mark_its_images_missing() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "existing.jpg");
        fixture.scan(&root, false);
        fs::remove_dir_all(folder_on_letter(root.letter, &root.path)).unwrap();
        assert_eq!(
            fixture.scan(&root, false),
            [
                IndexNotice::RootNotFound { root: root.clone() },
                IndexNotice::Finished
            ]
        );
        assert!(!fixture.missing(&root, "existing.jpg"));
    }

    #[test]
    fn runs_three_disks_at_most_two_at_a_time() {
        let mut fixture = Fixture::new();
        let roots: Vec<_> = ["one", "two", "three"]
            .into_iter()
            .map(|name| fixture.root(name, name))
            .collect();
        for root in &roots {
            Fixture::put(root, "photo.jpg");
        }
        fixture.block();
        fixture.index.start(roots, false);
        fixture.wait_for_reads(2);
        let progress = fixture.index.progress().unwrap();
        assert_eq!(progress.disks, ["one", "two"]);
        assert_eq!((progress.done, progress.total), (0, 2));
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.peak.load(Relaxed), 2);
        assert_eq!(fixture.reader().image_count().unwrap(), 3);
    }

    #[test]
    fn full_index_reads_unchanged_files() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "a.jpg");
        Fixture::put(&root, "b.jpg");
        fixture.scan(&root, false);
        let initial = fixture.fake.calls();
        fixture.scan(&root, true);
        assert_eq!(fixture.fake.calls(), initial);
    }

    #[test]
    fn queues_new_roots_on_an_active_disk_without_duplicates() {
        let mut fixture = Fixture::new();
        let first = fixture.root("first", "one");
        let second = fixture.root("second", "one");
        let a = Fixture::put(&first, "a.jpg");
        let b = Fixture::put(&second, "b.jpg");
        fixture.block();
        fixture.index.start(vec![first.clone()], true);
        fixture.wait_for_reads(1);
        fixture
            .index
            .start(vec![first, second.clone(), second], true);
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![a], vec![b]]);
        assert_eq!(fixture.reader().image_count().unwrap(), 2);
    }

    #[test]
    fn adds_only_imported_files_without_duplicate_reads_or_missing_marks() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let previously = Fixture::put(&root, "previous.jpg");
        fixture.scan(&root, false);
        fs::remove_file(previously).unwrap();
        fixture.fake.calls();
        let a = Fixture::put(&root, "a.jpg");
        let b = Fixture::put(&root, "b.jpg");
        Fixture::put(&root, "other.jpg");
        let entry = |path: &Path| (root.path.clone(), path.to_owned());
        fixture.index.pause();
        fixture
            .index
            .add_files(root.clone(), vec![entry(&a), entry(&b)]);
        fixture.index.add_files(root.clone(), vec![entry(&a)]);
        fixture.index.resume();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![a.clone(), b.clone()]]);
        assert!(fixture.image(&root, "a.jpg").is_some());
        assert!(fixture.image(&root, "b.jpg").is_some());
        assert!(fixture.image(&root, "other.jpg").is_none());
        assert!(!fixture.missing(&root, "previous.jpg"));

        fixture.block();
        fixture.index.start(vec![root.clone()], true);
        fixture.wait_for_reads(1);
        let added = Fixture::put(&root, "new.jpg");
        fixture
            .index
            .add_files(root.clone(), vec![entry(&a), entry(&added)]);
        fixture.release();
        fixture.finish();
        let calls = fixture.fake.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1], [added]);
        assert!(fixture.image(&root, "new.jpg").is_some());
    }

    #[test]
    fn deduplicates_mixed_case_imports_within_and_across_paused_items() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        let a = Fixture::put(&root, "a.jpg");
        let b = Fixture::put(&root, "b.jpg");
        let alias = fixture.dir.join("alias");
        let _junction = Junction::new(alias.clone(), a.parent().unwrap());
        let alternate = fixture.dir.join("photos");
        let entry = |path| (root.path.clone(), path);

        fixture.index.pause();
        // A rejected alias with the same proposed key must not hide a valid import.
        fixture
            .index
            .add_files(root.clone(), vec![entry(alias.join("a.jpg"))]);
        fixture.index.add_files(
            root.clone(),
            vec![
                entry(alternate.join("A.JPG")),
                entry(a.clone()),
                entry(b.clone()),
            ],
        );
        fixture
            .index
            .add_files(root.clone(), vec![entry(alternate.join("B.JPG"))]);
        fixture.block();
        fixture.index.resume();
        fixture.wait_for_reads(1);
        assert_eq!(fixture.index.progress().unwrap().total, 2);
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![a, b]]);
        assert!(fixture.image(&root, "a.jpg").is_some());
        assert!(fixture.image(&root, "b.jpg").is_some());
    }

    #[test]
    fn deduplicates_mixed_case_imports_against_active_files_and_root_chunks() {
        for root_work in [false, true] {
            let mut fixture = Fixture::new();
            let root = fixture.root("Photos", "one");
            let a = Fixture::put(&root, "a.jpg");
            let later = fixture.root(r"Photos\later", "one");
            let alternate = fixture.dir.join("photos");
            let mut imports = vec![(root.path.clone(), alternate.join("a.jpg"))];
            let mut expected = vec![vec![a.clone()]];
            fixture.block();
            if root_work {
                fixture.index.start(vec![root.clone()], false);
            } else {
                let b = Fixture::put(&later, "b.jpg");
                fixture.index.add_files(
                    root.clone(),
                    vec![(root.path.clone(), a), (later.path.clone(), b.clone())],
                );
                imports.push((later.path, alternate.join("later").join("b.jpg")));
                expected.push(vec![b]);
            }
            fixture.wait_for_reads(1);
            let new = Fixture::put(&root, "new.jpg");
            imports.push((root.path.clone(), new.clone()));
            expected.push(vec![new]);
            fixture.index.add_files(root.clone(), imports);
            assert_eq!(
                fixture.index.progress().unwrap().total,
                expected.len() as u64
            );
            fixture.release();
            assert_eq!(fixture.finish(), [IndexNotice::Finished]);
            assert_eq!(fixture.fake.calls(), expected);
            assert!(fixture.image(&root, "new.jpg").is_some());
        }
    }

    #[test]
    fn deduplicates_alternate_basenames_queued_during_a_read() {
        for root_work in [false, true] {
            let mut fixture = Fixture::new();
            let root = fixture.root("Photos", "one");
            let image = Fixture::put(&root, "import.jpg");
            fixture.block();
            if root_work {
                fixture.index.start(vec![root.clone()], false);
            } else {
                fixture
                    .index
                    .add_files(root.clone(), vec![(root.path.clone(), image.clone())]);
            }
            fixture.wait_for_reads(1);
            fixture.index.add_files(
                root.clone(),
                vec![(root.path.clone(), image.with_file_name("IMPORT.JPG"))],
            );
            fixture.release();
            assert_eq!(fixture.finish(), [IndexNotice::Finished]);
            assert_eq!(fixture.fake.calls(), [vec![image]]);
            assert!(fixture.image(&root, "IMPORT.JPG").is_none());
            assert!(fixture.image(&root, "import.jpg").is_some());
        }
    }

    #[test]
    fn a_paused_import_uses_the_filename_on_disk_after_a_case_only_rename() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let original = Fixture::put(&root, "import.jpg");
        fixture.index.pause();
        fixture
            .index
            .add_files(root.clone(), vec![(root.path.clone(), original.clone())]);
        let renamed = rename_case(&original, "IMPORT.JPG");
        fixture.index.resume();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![renamed]]);
        assert!(fixture.image(&root, "IMPORT.JPG").is_some());
        assert!(fixture.image(&root, "import.jpg").is_none());
        fixture.scan(&root, false);
        assert!(fixture.fake.calls().is_empty());
        assert!(fixture.image(&root, "import.jpg").is_none());
    }

    #[test]
    fn root_refresh_marks_the_old_spelling_missing_after_a_case_only_rename() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let original = Fixture::put(&root, "image.jpg");
        fixture.scan(&root, false);
        fixture.fake.calls();
        let renamed = rename_case(&original, "IMAGE.JPG");
        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![renamed]]);
        assert!(fixture.missing(&root, "image.jpg"));
        assert!(!fixture.missing(&root, "IMAGE.JPG"));
    }

    #[test]
    fn queued_upsert_and_found_are_dropped_if_the_filename_case_changes() {
        for found in [false, true] {
            let mut fixture = Fixture::new();
            let root = fixture.root("photos", "one");
            let original = Fixture::put(&root, "image.jpg");
            if found {
                fixture.scan(&root, false);
                let backup = fixture.dir.join("backup.jpg");
                fs::rename(&original, &backup).unwrap();
                fixture.scan(&root, false);
                fs::rename(backup, &original).unwrap();
                assert!(fixture.missing(&root, "image.jpg"));
            }
            fixture.index.start(vec![root.clone()], false);
            until(|| lock(&fixture.index.live).is_empty());
            let renamed = rename_case(&original, "IMAGE.JPG");
            assert_eq!(fixture.finish(), [IndexNotice::Finished]);
            if found {
                assert!(fixture.missing(&root, "image.jpg"));
            } else {
                assert!(fixture.image(&root, "image.jpg").is_none());
            }
            assert!(fixture.image(&root, "IMAGE.JPG").is_none());
            fixture.fake.calls();
            fixture.scan(&root, false);
            assert_eq!(fixture.fake.calls(), [vec![renamed]]);
            assert!(!fixture.missing(&root, "IMAGE.JPG"));
        }
    }

    #[test]
    fn an_unreadable_record_dropped_for_a_changed_stamp_is_not_reported() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let image = Fixture::put(&root, "new.jpg");
        fixture.fake.set(move |paths| {
            touch(&image);
            Ok(paths
                .iter()
                .map(|path| (path.clone(), Err("unreadable".into())))
                .collect())
        });
        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        assert!(fixture.image(&root, "new.jpg").is_none());
    }

    #[test]
    fn an_unreadable_record_dropped_after_root_or_disk_loss_is_not_reported() {
        for disk_gone in [false, true] {
            let mut fixture = Fixture::new();
            let root = fixture.root("photos", "one");
            Fixture::put(&root, "new.jpg");
            fixture.fake.set(|paths| {
                Ok(paths
                    .iter()
                    .map(|path| (path.clone(), Err("unreadable".into())))
                    .collect())
            });
            let connected = Arc::new(AtomicBool::new(true));
            let volume = connected.clone();
            fixture.index.volume_check = Arc::new(move |_| volume.load(Relaxed));
            fixture.index.start(vec![root.clone()], false);
            until(|| lock(&fixture.index.live).is_empty());
            let notice = if disk_gone {
                connected.store(false, Relaxed);
                IndexNotice::DiskGone { root: root.clone() }
            } else {
                fs::rename(
                    folder_on_letter(root.letter, &root.path),
                    fixture.dir.join("moved"),
                )
                .unwrap();
                IndexNotice::RootNotFound { root: root.clone() }
            };
            assert_eq!(fixture.finish(), [notice, IndexNotice::Finished]);
            assert!(fixture.image(&root, "new.jpg").is_none());
        }
    }

    #[test]
    fn an_unreadable_record_is_not_reported_if_the_writer_rejects_the_batch() {
        let mut fixture = Fixture::new();
        // An empty volume key is accepted by the fake volume check but rejected by the writer.
        let root = fixture.root("photos", "");
        let image = Fixture::put(&root, "new.jpg");
        fixture.fake.set(|paths| {
            Ok(paths
                .iter()
                .map(|path| (path.clone(), Err("unreadable".into())))
                .collect())
        });
        fixture
            .index
            .add_files(root.clone(), vec![(root.path.clone(), image)]);
        until(|| lock(&fixture.index.live).is_empty());
        assert!(fixture.index.poll(&mut fixture.catalog).is_empty());
        assert!(fixture.index.running());
        assert_eq!(fixture.catalog.pending_writes(), 1);
        let mut notices = Vec::new();
        let mut errors = Vec::new();
        until(|| {
            errors.extend(fixture.catalog.poll());
            notices.extend(fixture.index.poll(&mut fixture.catalog));
            !fixture.index.running()
        });
        assert_eq!(errors, [CatalogError::InvalidRecord("volume_key".into())]);
        assert_eq!(notices, [IndexNotice::Finished]);
        assert!(fixture.image(&root, "new.jpg").is_none());
    }

    #[test]
    fn a_closed_catalog_refuses_a_batch_or_stops_before_it_is_offered() {
        for stop_first in [false, true] {
            let mut fixture = Fixture::new();
            let root = fixture.root("photos", "one");
            Fixture::put(&root, "image.jpg");
            fixture.block();
            fixture.index.start(vec![root], false);
            fixture.wait_for_reads(1);
            assert_eq!(fixture.catalog.turn_off(), []);
            if stop_first {
                fixture.index.stop_if_catalog_failed(&fixture.catalog);
            }
            fixture.release();
            let notices = fixture.finish();
            if stop_first {
                assert!(notices.is_empty());
            } else {
                assert_eq!(notices, [IndexNotice::WriteFailed(CatalogError::Closed)]);
            }
            assert_eq!(fixture.reader().image_count().unwrap(), 0);
        }
    }

    use rawstride_metadata::{
        BackendFactory, CameraData, CaptureTimeChange, CaptureTimeReport, FocusPoint, FolderValues,
        MIN_EXIFTOOL_VERSION, MetadataBackend, ToolVersion,
        edit::{Edit, EditError, EditOptions, EditReport},
        iim::Fallback,
        journal::Journal,
        read::MetadataRead,
        safe_write::{ImageCheck, WriteReport},
        template_file::TemplateFile,
    };

    #[derive(Default)]
    struct BackendState {
        blocked: AtomicBool,
        entered: AtomicBool,
    }

    struct Backend(Arc<BackendState>);

    impl BackendFactory for Backend {
        fn start(&self) -> rawstride_metadata::Result<Box<dyn MetadataBackend>> {
            Ok(Box::new(Self(self.0.clone())))
        }
    }

    impl MetadataBackend for Backend {
        fn version(&mut self) -> rawstride_metadata::Result<ToolVersion> {
            Ok(MIN_EXIFTOOL_VERSION)
        }

        fn is_broken(&self) -> bool {
            false
        }

        fn read_catalog_values(
            &mut self,
            images: &[PathBuf],
        ) -> rawstride_metadata::Result<Vec<(PathBuf, rawstride_metadata::Result<CatalogValues>)>>
        {
            self.0.entered.store(true, Relaxed);
            until(|| !self.0.blocked.load(Relaxed));
            Ok(images
                .iter()
                .map(|path| (path.clone(), Ok(values())))
                .collect())
        }

        fn read_folder_values(
            &mut self,
            _: &[PathBuf],
        ) -> rawstride_metadata::Result<FolderValues> {
            unreachable!("the catalog worker only reads catalog values")
        }

        fn read_metadata(
            &mut self,
            _: &Path,
            _: Fallback,
        ) -> rawstride_metadata::Result<MetadataRead> {
            unreachable!("the catalog worker only reads catalog values")
        }

        fn read_metadata_many(
            &mut self,
            _: &[PathBuf],
            _: Fallback,
        ) -> Vec<(PathBuf, rawstride_metadata::Result<MetadataRead>)> {
            unreachable!("the catalog worker only reads catalog values")
        }

        fn read_focus_point(&mut self, _: &Path) -> rawstride_metadata::Result<Option<FocusPoint>> {
            unreachable!("the catalog worker only reads catalog values")
        }

        fn read_camera_data(&mut self, _: &Path) -> rawstride_metadata::Result<CameraData> {
            unreachable!("the catalog worker only reads catalog values")
        }

        fn write_rating_safely(
            &mut self,
            _: &Path,
            _: &Rating,
            _: &EditOptions,
            _: &dyn ImageCheck,
            _: &Journal,
        ) -> Result<WriteReport, EditError> {
            unreachable!("the catalog worker only reads catalog values")
        }

        fn write_orientation_safely(
            &mut self,
            _: &Path,
            _: u16,
            _: &dyn ImageCheck,
            _: &Journal,
        ) -> Result<WriteReport, EditError> {
            unreachable!("the catalog worker only reads catalog values")
        }

        fn write_capture_time_safely(
            &mut self,
            _: &Path,
            _: &CaptureTimeChange,
            _: &EditOptions,
            _: &dyn ImageCheck,
            _: &Journal,
        ) -> Result<CaptureTimeReport, EditError> {
            unreachable!("the catalog worker only reads catalog values")
        }

        fn write_edits_safely(
            &mut self,
            _: &Path,
            _: &[Edit],
            _: &EditOptions,
            _: &dyn ImageCheck,
            _: &Journal,
        ) -> Result<EditReport, EditError> {
            unreachable!("the catalog worker only reads catalog values")
        }

        fn apply_template_file_safely(
            &mut self,
            _: &Path,
            _: &TemplateFile,
            _: &EditOptions,
            _: &dyn ImageCheck,
            _: &Journal,
        ) -> Result<EditReport, EditError> {
            unreachable!("the catalog worker only reads catalog values")
        }
    }

    #[test]
    fn worker_reads_passes_values_through() {
        let state = Arc::new(BackendState::default());
        let worker = MetadataWorker::start_with_backend(Arc::new(Backend(state)), None).unwrap();
        let mut reader = WorkerReads::new(worker, LIMIT);
        let path = PathBuf::from("photo.jpg");
        assert_eq!(
            reader.read(std::slice::from_ref(&path), &AtomicBool::new(false)),
            Ok(vec![(path, Ok(values()))])
        );
    }

    #[test]
    fn worker_reads_times_out_while_the_backend_is_blocked() {
        let state = Arc::new(BackendState::default());
        state.blocked.store(true, Relaxed);
        let worker =
            MetadataWorker::start_with_backend(Arc::new(Backend(state.clone())), None).unwrap();
        let mut reader = WorkerReads::new(worker, Duration::from_millis(100));
        let result = reader.read(&[PathBuf::from("photo.jpg")], &AtomicBool::new(false));
        state.blocked.store(false, Relaxed);
        assert!(state.entered.load(Relaxed));
        assert_eq!(result, Err("The catalog read timed out.".into()));
    }

    #[test]
    fn worker_reads_stops_waiting_with_a_blocked_backend() {
        let state = Arc::new(BackendState::default());
        state.blocked.store(true, Relaxed);
        let worker =
            MetadataWorker::start_with_backend(Arc::new(Backend(state.clone())), None).unwrap();
        let mut reader = WorkerReads::new(worker, LIMIT);
        let stop = AtomicBool::new(false);
        thread::scope(|scope| {
            let read = scope.spawn(|| reader.read(&[PathBuf::from("photo.jpg")], &stop));
            until(|| state.entered.load(Relaxed));
            let started = Instant::now();
            stop.store(true, Relaxed);
            let result = read.join().unwrap();
            state.blocked.store(false, Relaxed);
            assert!(started.elapsed() < Duration::from_secs(1));
            assert_eq!(result, Err("The catalog read was stopped.".into()));
        });
    }
}
