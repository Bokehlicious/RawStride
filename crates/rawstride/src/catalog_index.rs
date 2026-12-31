//! Background indexing of connected catalog folders (ADR 0030 K3d).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread;
use std::time::{Duration, Instant};

use rawstride_catalog::{CatalogError, Change, EditorLink, ImageRecord, LanguageField, Reader};
use rawstride_colour::TransformCache;
use rawstride_metadata::{
    CatalogValues, MetadataWorker, WorkerEvent, sidecar_path, supports_sidecar,
};
use rawstride_thumbcache::{Decoder, Encoder, ThumbError, catalog_thumbnail};

use crate::ExternalProgram;
use crate::catalog_scan::{self, ListedImage};
use crate::catalog_shell::{CatalogShell, CatalogState};
use crate::catalog_volumes::{catalog_place, folder_on_letter, lies_under};
use crate::editor_files::{profile_signature, profiles_active};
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

pub fn volume_matches(root: &IndexRoot) -> bool {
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

/// Whether the folder is reachable by the index without following links.
pub fn index_reads_folder(path: &Path) -> bool {
    local_dir(path).is_ok()
}

pub(crate) fn local_stamp(path: &Path, folder: &str) -> Option<ListedImage> {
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
    ThumbnailsFailed {
        error: CatalogError,
    },
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexProgress {
    pub done: u64,
    pub total: u64,
    pub disks: Vec<String>,
    pub paused: bool,
    pub thumbnails: bool,
}

// Each item has a unique shared identity that stays with its in-flight messages.
// Forgetting an item invalidates that identity even if the same root is queued again.
type ItemId = Arc<ItemState>;

#[derive(Default)]
struct ItemState {
    forgotten: AtomicBool,
    skip_fill: AtomicBool,
    root_not_found: AtomicBool,
    skipped_marks: AtomicBool,
    remaining: Mutex<u64>,
    quiet: bool,
    fill: bool,
    counted: Mutex<Weak<CountedWork>>,
}

#[derive(Default)]
struct Counts {
    done: u64,
    total: u64,
    active: HashMap<String, Vec<(ItemId, IndexRoot)>>,
}

// The item, its deferred marks and all of its outstanding batches share this
// lifetime. Quiet work holds the disk's indexing token without adding counts.
// Notices and unreadable results only keep the item identity.
struct CountedWork {
    counts: Option<Arc<Mutex<Counts>>>,
    paused: Arc<AtomicBool>,
    volume: String,
    id: ItemId,
    _indexing: Option<Arc<()>>,
}

impl CountedWork {
    fn finish(&self) {
        let Some(counts) = &self.counts else { return };
        let mut counts = lock(counts);
        if let Some(items) = counts.active.get_mut(&self.volume) {
            items.retain(|(id, _)| !Arc::ptr_eq(id, &self.id));
            if items.is_empty() {
                counts.active.remove(&self.volume);
            }
        }
        if counts.active.is_empty() {
            self.paused.store(false, Relaxed);
        }
    }
}

impl Drop for CountedWork {
    fn drop(&mut self) {
        self.finish();
    }
}

struct Item {
    id: ItemId,
    root: IndexRoot,
    work: Work,
    counted: Option<Arc<CountedWork>>,
}

enum Work {
    Root { full: bool },
    Folder { folder: String },
    Files(FileInputs),
    Fill,
}

type FileInput = (String, PathBuf);

enum FileInputs {
    Imported {
        files: Vec<FileInput>,
        mark: ImportMark,
    },
    Written(HashSet<FileInput>),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ImportMark {
    number: i64,
    retry_on_change: bool,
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
    indexing: Arc<()>,
    active_path: Option<String>,
    active_root: Option<String>,
    active_files: HashSet<PathBuf>,
    chunk: HashSet<PathBuf>,
    // Keep the source as well as the proposed path until verification: a redirected
    // source must not supply a number for a different input with the same proposed path.
    imports: HashMap<(PathBuf, PathBuf), (String, ImportMark)>,
    // The path being read and the sources that claimed it. The worker verifies any
    // source whose parent is spelled differently before attaching its number.
    active_imports: HashMap<PathBuf, HashMap<PathBuf, ImportMark>>,
}

impl Queue {
    fn ready_item(&self, fill_paused: bool) -> Option<&Item> {
        self.waiting.front().filter(|item| {
            !item.id.fill || (!fill_paused && Arc::strong_count(&self.indexing) == 1)
        })
    }

    fn clear_active(&mut self) {
        self.active_path = None;
        self.active_root = None;
        self.active_files.clear();
        self.chunk.clear();
        self.active_imports.clear();
    }

    fn take_import(&mut self, root: &IndexRoot, folder: &str, source: &Path) -> Option<ImportMark> {
        let proposed = import_path(root, folder, source)?;
        self.imports
            .remove(&(proposed, source.to_owned()))
            .map(|(_, mark)| mark)
    }

    fn mark_import(&mut self, path: PathBuf, source: PathBuf, mark: ImportMark) {
        let latest = self
            .active_imports
            .entry(path)
            .or_default()
            .entry(source)
            .or_insert(mark);
        *latest = mark.max(*latest);
    }
}

struct Disk {
    key: String,
    queue: Arc<Mutex<Queue>>,
    active: bool,
}

type RecordBatch = Vec<(
    PathBuf,
    ListedImage,
    ImageRecord,
    Option<String>,
    Option<ImportMark>,
)>;

enum Batch {
    Marks {
        folder: Option<String>,
        marks: Vec<Mark>,
    },
    Records(RecordBatch),
    Thumbnails(Vec<Change>, Option<Sender<()>>),
}

enum Mark {
    Missing {
        folder: String,
        file_name: String,
    },
    Found(ListedImage),
    // Matches the profiles' file names only (ADR 0029 §2.2), and is written after the
    // item's reads. A previous SetLinks can still be in flight when planning compares
    // against stored links. The next check counts again.
    Links {
        folder: String,
        file_name: String,
        links: Vec<EditorLink>,
        listing: u64,
    },
    Profiles {
        signature: String,
    },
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
            Self::Links {
                folder,
                file_name,
                links,
                ..
            } => {
                return Some(Change::SetLinks {
                    volume_key: root.volume_key.clone(),
                    folder,
                    file_name,
                    links,
                });
            }
            Self::Profiles { signature } => {
                return Some(Change::SetRootProfiles {
                    volume_key: root.volume_key.clone(),
                    path: root.path.clone(),
                    profiles: signature,
                });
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

/// Checks a failed catalog image read against the stored spelling on the known disk.
pub fn missing_change(
    root: &IndexRoot,
    folder: &str,
    file_name: &str,
    mut same_volume: impl FnMut(&IndexRoot) -> bool,
) -> Option<Change> {
    if !same_volume(root) {
        return None;
    }
    Mark::Missing {
        folder: folder.to_owned(),
        file_name: file_name.to_owned(),
    }
    .revalidate(root)
}

struct DeferredMarks {
    id: ItemId,
    root: IndexRoot,
    folder: Option<String>,
    marks: Vec<Mark>,
    listing: LinkListing,
    _counted: Option<Arc<CountedWork>>,
}

struct LinkListing {
    number: u64,
    folders: HashSet<String>,
}

struct CheckPlan {
    read: Vec<ListedImage>,
    marks: Vec<Mark>,
    listing: LinkListing,
}

struct PendingBatch {
    id: ItemId,
    root: IndexRoot,
    gone: Arc<AtomicBool>,
    batch: Batch,
    flights: Vec<InFlight>,
    counted: Option<Arc<CountedWork>>,
    // Both batches take one channel slot so the disk can keep working while the UI polls.
    following: Option<Batch>,
}

type FlightKey = (String, PathBuf);
type FlightTable = Mutex<HashMap<FlightKey, Vec<(ListedImage, ItemId)>>>;

struct InFlight {
    table: Arc<FlightTable>,
    key: FlightKey,
    id: ItemId,
}

impl InFlight {
    fn new(table: &Arc<FlightTable>, key: FlightKey, stamp: ListedImage, id: &ItemId) -> Self {
        lock(table)
            .entry(key.clone())
            .or_default()
            .push((stamp, id.clone()));
        Self {
            table: table.clone(),
            key,
            id: id.clone(),
        }
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        let mut table = lock(&self.table);
        if let Some(entries) = table.get_mut(&self.key) {
            entries.retain(|(_, id)| !Arc::ptr_eq(id, &self.id));
            if entries.is_empty() {
                table.remove(&self.key);
            }
        }
    }
}

fn can_write(
    id: &ItemId,
    root: &IndexRoot,
    shared: &Shared,
    gone: &AtomicBool,
    notices: &mut Vec<IndexNotice>,
) -> bool {
    if gone.load(Relaxed) {
        return false;
    }
    if !(shared.volume_check)(root) {
        if let Some((_, notice)) = shared.disk_loss(gone, id, root) {
            notices.push(notice);
        }
        return false;
    }
    if local_dir(&folder_on_letter(root.letter, &root.path)).is_err() {
        if !id.quiet && !id.fill && !id.root_not_found.swap(true, Relaxed) {
            notices.push(IndexNotice::RootNotFound { root: root.clone() });
        }
        return false;
    }
    true
}

enum Message {
    Notice(ItemId, IndexNotice),
    FillRoot(ItemId, IndexRoot),
    FillFailed(ItemId, CatalogError),
    Ended(String),
}

struct Shared {
    stop: AtomicBool,
    paused: Arc<AtomicBool>,
    fill_paused: Arc<AtomicBool>,
    yielding: Arc<Mutex<HashMap<char, Instant>>>,
    profiles: Arc<Mutex<Vec<ExternalProgram>>>,
    listings: AtomicU64,
    counts: Arc<Mutex<Counts>>,
    fill_counts: Arc<Mutex<Counts>>,
    waiting_disks: Mutex<HashSet<String>>,
    flights: Arc<FlightTable>,
    volume_check: Arc<VolumeCheck>,
    notices: Sender<Message>,
    batches: SyncSender<PendingBatch>,
    #[cfg(test)]
    after_thumbnail: Mutex<Option<Arc<AfterThumbnail>>>,
    #[cfg(test)]
    before_fill_count: Mutex<Option<Arc<BeforeFillCount>>>,
    #[cfg(test)]
    after_listing: Mutex<Option<Arc<AfterListing>>>,
}

#[cfg(test)]
type AfterThumbnail = dyn Fn(&Path) + Send + Sync;
#[cfg(test)]
type BeforeFillCount = dyn Fn() + Send + Sync;
#[cfg(test)]
type AfterListing = dyn Fn(&mut catalog_scan::Listing) + Send + Sync;
#[cfg(test)]
type BeforeWrite = dyn FnMut(&mut Vec<Change>) + Send + Sync;

impl Shared {
    fn counting(&self) -> bool {
        !lock(&self.counts).active.is_empty()
    }

    fn counts_for(&self, id: &ItemState) -> &Arc<Mutex<Counts>> {
        if id.fill {
            &self.fill_counts
        } else {
            &self.counts
        }
    }

    fn track(&self, id: &ItemId, root: &IndexRoot, queue: &Queue) -> Arc<CountedWork> {
        let counters = self.counts_for(id);
        if !id.quiet {
            let mut counts = lock(counters);
            if counts.active.is_empty() {
                counts.done = 0;
                counts.total = 0;
            }
            counts
                .active
                .entry(root.volume_key.clone())
                .or_default()
                .push((id.clone(), root.clone()));
        }
        let counted = Arc::new(CountedWork {
            counts: (!id.quiet).then(|| counters.clone()),
            paused: if id.fill {
                self.fill_paused.clone()
            } else {
                self.paused.clone()
            },
            volume: root.volume_key.clone(),
            id: id.clone(),
            _indexing: (!id.fill).then(|| queue.indexing.clone()),
        });
        *lock(&id.counted) = Arc::downgrade(&counted);
        counted
    }

    fn disk_loss(
        &self,
        gone: &AtomicBool,
        id: &ItemId,
        root: &IndexRoot,
    ) -> Option<(ItemId, IndexNotice)> {
        if gone.swap(true, Relaxed) {
            return None;
        }
        let (id, root) = if id.quiet || id.fill {
            lock(&self.counts)
                .active
                .get(&root.volume_key)?
                .iter()
                .find(|(id, _)| !id.forgotten.load(Relaxed))?
                .clone()
        } else {
            (id.clone(), root.clone())
        };
        Some((id, IndexNotice::DiskGone { root }))
    }

    fn in_flight(&self, root: &IndexRoot, path: &Path, stamp: &ListedImage) -> bool {
        lock(&self.flights)
            .get(&(root.volume_key.clone(), path.to_owned()))
            .is_some_and(|entries| {
                entries
                    .iter()
                    .any(|(old, id)| old == stamp && !id.forgotten.load(Relaxed))
            })
    }

    fn folder_flights(&self, root: &IndexRoot, folder: &str) -> HashSet<ListedImage> {
        lock(&self.flights)
            .iter()
            .filter(|((volume, _), _)| *volume == root.volume_key)
            .flat_map(|(_, entries)| entries)
            .filter(|(stamp, id)| stamp.folder == folder && !id.forgotten.load(Relaxed))
            .map(|(stamp, _)| stamp.clone())
            .collect()
    }

    fn add(&self, id: &ItemState, amount: u64) {
        if id.quiet {
            return;
        }
        let mut remaining = lock(&id.remaining);
        if !id.forgotten.load(Relaxed) {
            *remaining += amount;
            lock(self.counts_for(id)).total += amount;
        }
    }

    fn read(&self, id: &ItemState, amount: u64) {
        if id.quiet {
            return;
        }
        let mut remaining = lock(&id.remaining);
        let amount = amount.min(*remaining);
        *remaining -= amount;
        lock(self.counts_for(id)).done += amount;
    }

    fn discard(&self, id: &ItemState, forget: bool) {
        let mut remaining = lock(&id.remaining);
        if forget {
            id.forgotten.store(true, Relaxed);
        }
        if !id.quiet {
            lock(self.counts_for(id)).total -= std::mem::take(&mut *remaining);
        }
        if forget {
            let counted = lock(&id.counted).upgrade();
            if let Some(counted) = counted {
                counted.finish();
            }
        }
    }

    fn subtract(&self, id: &ItemState, amount: u64) {
        if id.quiet {
            return;
        }
        let mut remaining = lock(&id.remaining);
        let amount = amount.min(*remaining);
        *remaining -= amount;
        lock(self.counts_for(id)).total -= amount;
    }

    fn discard_queue(&self, queue: &Mutex<Queue>) {
        let waiting = {
            let mut queue = lock(queue);
            queue.clear_active();
            queue.imports.clear();
            std::mem::take(&mut queue.waiting)
        };
        for item in waiting {
            self.discard(&item.id, false);
        }
    }
}

struct IndexWrite {
    id: ItemId,
    receipt: Receiver<()>,
    is_marks: bool,
    /// A batch of image records: its commit adds or changes images (T609).
    is_records: bool,
    /// Its commit can change the number of a smart collection.
    changes_numbers: bool,
    images: Vec<(InFlight, bool)>,
    _counted: Option<Arc<CountedWork>>,
    following: Option<PendingBatch>,
    fill_reply: Option<Sender<()>>,
}

/// A batch still on its way to the writer when `stop` dropped its run.
struct StoppedWrite {
    receipt: Receiver<()>,
    is_records: bool,
    changes_numbers: bool,
}

/// Whether the change can alter which images a smart collection holds or hides (ADR 0030 K-Q186).
fn changes_numbers(change: &Change) -> bool {
    !matches!(
        change,
        Change::SetThumbnail { .. } | Change::SetRootProfiles { .. } | Change::SeeVolume { .. }
    )
}

type FillCounts = Vec<(ItemId, IndexRoot, Result<u64, CatalogError>)>;

struct Run {
    shared: Arc<Shared>,
    notices: Receiver<Message>,
    batches: Receiver<PendingBatch>,
    disks: Vec<Disk>,
    started: Vec<(String, String)>,
    items: HashMap<(String, String), Vec<Weak<ItemState>>>,
    writes: VecDeque<IndexWrite>,
    ready_batches: VecDeque<PendingBatch>,
    unreadable: BTreeMap<PathBuf, ItemId>,
    fill_roots: Vec<(ItemId, IndexRoot)>,
    fill_count: Option<Receiver<FillCounts>>,
    indexing: bool,
    /// A batch of image records was committed since the last poll (T609).
    records_committed: bool,
    /// A batch that can change a collection's number was committed since the last poll.
    numbers_committed: bool,
}

impl Run {
    fn new(
        paused: Arc<AtomicBool>,
        volume_check: Arc<VolumeCheck>,
        yielding: Arc<Mutex<HashMap<char, Instant>>>,
        profiles: Arc<Mutex<Vec<ExternalProgram>>>,
    ) -> Self {
        let (notice_tx, notices) = mpsc::channel();
        // Buffer up to two prepared batches while the UI is between polls.
        let (batch_tx, batches) = mpsc::sync_channel(2);
        Self {
            shared: Arc::new(Shared {
                stop: AtomicBool::new(false),
                paused,
                fill_paused: Arc::default(),
                yielding,
                profiles,
                listings: AtomicU64::default(),
                counts: Arc::default(),
                fill_counts: Arc::default(),
                waiting_disks: Mutex::default(),
                flights: Arc::default(),
                volume_check,
                notices: notice_tx,
                batches: batch_tx,
                #[cfg(test)]
                after_thumbnail: Mutex::default(),
                #[cfg(test)]
                before_fill_count: Mutex::default(),
                #[cfg(test)]
                after_listing: Mutex::default(),
            }),
            notices,
            batches,
            disks: Vec::new(),
            started: Vec::new(),
            items: HashMap::new(),
            writes: VecDeque::new(),
            ready_batches: VecDeque::new(),
            unreadable: BTreeMap::new(),
            fill_roots: Vec::new(),
            fill_count: None,
            indexing: false,
            records_committed: false,
            numbers_committed: false,
        }
    }

    // The catalog shell reports write errors. A failed marks batch must also
    // prevent us from submitting its later profile signature.
    fn collect_writes(&mut self) -> bool {
        while let Some(write) = self.writes.front() {
            let result = write.receipt.try_recv();
            if result == Err(TryRecvError::Empty) {
                break;
            }
            let Some(write) = self.writes.pop_front() else {
                break;
            };
            if result.is_err() {
                write.id.skip_fill.store(true, Relaxed);
                if write.is_marks {
                    return false;
                }
                continue;
            }
            self.records_committed |= write.is_records;
            self.numbers_committed |= write.changes_numbers;
            if let Some(reply) = write.fill_reply {
                let _ = reply.send(());
            }
            self.ready_batches.extend(write.following);
            for (flight, unreadable) in write.images {
                let path = &flight.key.1;
                if unreadable {
                    if !write.id.quiet || self.shared.counting() {
                        self.unreadable.insert(path.clone(), write.id.clone());
                    }
                } else {
                    self.unreadable.remove(path);
                }
            }
        }
        true
    }

    fn enqueue(&mut self, root: IndexRoot, work: Work) {
        self.enqueue_with_total(root, work, 0);
    }

    fn enqueue_with_total(&mut self, root: IndexRoot, mut work: Work, total: u64) {
        let fill = matches!(work, Work::Fill);
        let quiet = matches!(
            work,
            Work::Folder { .. } | Work::Files(FileInputs::Written(_))
        );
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
                queue.waiting.retain(|item| {
                    item.root.path != root.path || !matches!(item.work, Work::Folder { .. })
                });
            }
            Work::Folder { folder } => {
                if queue.waiting.iter().any(|item| {
                    item.root.path == root.path
                        && match &item.work {
                            Work::Root { .. } => true,
                            Work::Folder { folder: waiting } => waiting == folder,
                            Work::Files(_) | Work::Fill => false,
                        }
                }) {
                    return;
                }
            }
            Work::Files(FileInputs::Imported { files, mark }) => {
                let mut inputs = HashSet::new();
                for item in &queue.waiting {
                    if let Work::Files(FileInputs::Imported { files, .. }) = &item.work {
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
                    let Some(path) = import_path(&root, folder, source) else {
                        return false;
                    };
                    // A reread needs its own fresh stamp, even if another check has the path.
                    if mark.retry_on_change
                        && (queue.active_files.contains(&path) || queue.chunk.contains(&path))
                    {
                        queue.mark_import(path, source.clone(), *mark);
                        return false;
                    }
                    let (_, latest) = queue
                        .imports
                        .entry((path, source.clone()))
                        .or_insert_with(|| (root.path.clone(), *mark));
                    *latest = (*mark).max(*latest);
                    // Pending paths are still unverified. Keep differently spelled inputs
                    // until a worker can establish which ones actually name the stored file.
                    inputs.insert((root.letter, folder.clone(), source.clone()))
                });
                if files.is_empty() {
                    return;
                }
            }
            Work::Files(FileInputs::Written(files)) => {
                files.retain(|(folder, _)| lies_under(folder, &root.path));
                if files.is_empty() {
                    return;
                }
                for item in queue.waiting.iter_mut().take_while(|item| item.id.quiet) {
                    if item.root.path == root.path
                        && item.root.letter == root.letter
                        && let Work::Files(FileInputs::Written(waiting)) = &mut item.work
                    {
                        waiting.extend(std::mem::take(files));
                        return;
                    }
                }
            }
            Work::Fill => {}
        }
        let id = Arc::new(ItemState {
            quiet,
            fill,
            ..ItemState::default()
        });
        let counted = self.shared.track(&id, &root, &queue);
        if let Work::Files(FileInputs::Imported { files, .. }) = &work {
            self.shared.add(&id, files.len() as u64);
        }
        self.shared.add(&id, total);
        self.indexing |= !fill;
        let items = self
            .items
            .entry((root.volume_key.clone(), root.path.clone()))
            .or_default();
        items.retain(|id| id.strong_count() != 0);
        if matches!(work, Work::Root { .. }) {
            // A previous check can still have a fill request waiting in the UI.
            for previous in items.iter().filter_map(Weak::upgrade) {
                previous.skip_fill.store(true, Relaxed);
            }
        }
        items.push(Arc::downgrade(&id));
        let item = Item {
            id,
            root,
            work,
            counted: Some(counted),
        };
        if quiet {
            let position = queue
                .waiting
                .iter()
                .take_while(|item| item.id.quiet)
                .count();
            queue.waiting.insert(position, item);
        } else if fill {
            queue.waiting.push_back(item);
        } else {
            let position = queue
                .waiting
                .iter()
                .position(|item| item.id.fill)
                .unwrap_or(queue.waiting.len());
            queue.waiting.insert(position, item);
        }
    }

    fn indexing_drained(&self) -> bool {
        self.disks
            .iter()
            .all(|disk| Arc::strong_count(&lock(&disk.queue).indexing) == 1)
    }

    fn queue_fills(&mut self, path: &Path) -> Result<(), CatalogError> {
        if let Some(count) = &self.fill_count {
            let answer = match count.try_recv() {
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => Err(CatalogError::Thumbnails(
                    "The count of missing thumbnails ended early".into(),
                )),
                Ok(answer) => Ok(answer),
            };
            self.fill_count = None;
            for (id, root, total) in answer? {
                if id.forgotten.load(Relaxed) || id.skip_fill.load(Relaxed) {
                    continue;
                }
                let total = total?;
                if total != 0
                    && (self.shared.volume_check)(&root)
                    && local_dir(&folder_on_letter(root.letter, &root.path)).is_ok()
                {
                    self.enqueue_with_total(root, Work::Fill, total);
                }
            }
        }

        let mut ready = Vec::new();
        for (id, root) in std::mem::take(&mut self.fill_roots) {
            if id.forgotten.load(Relaxed) || id.skip_fill.load(Relaxed) {
                continue;
            }
            if lock(&id.counted).strong_count() != 0 {
                // Get the total after the root's image and thumbnail writes have drained.
                self.fill_roots.push((id, root));
                continue;
            }
            if !(self.shared.volume_check)(&root)
                || local_dir(&folder_on_letter(root.letter, &root.path)).is_err()
            {
                continue;
            }
            ready.push((id, root));
        }
        if ready.is_empty() {
            return Ok(());
        }

        let (send, receive) = mpsc::channel();
        let path = path.to_owned();
        let shared = self.shared.clone();
        #[cfg(test)]
        let hook = lock(&shared.before_fill_count).clone();
        thread::Builder::new()
            .name("catalog thumbnail count".into())
            .spawn(move || {
                background_priority();
                #[cfg(test)]
                if let Some(hook) = hook {
                    hook();
                }
                let reader = Reader::open(&path);
                let mut answer = Vec::with_capacity(ready.len());
                for (id, root) in ready {
                    if shared.stop.load(Relaxed) {
                        return;
                    }
                    if id.forgotten.load(Relaxed) || id.skip_fill.load(Relaxed) {
                        continue;
                    }
                    let total = match &reader {
                        Ok(reader) => reader.count_needing_thumbnails(&root.volume_key, &root.path),
                        Err(error) => Err(error.clone()),
                    };
                    answer.push((id, root, total));
                }
                drop(reader);
                let _ = send.send(answer);
            })
            .map_err(|error| CatalogError::Thumbnails(error.to_string()))?;
        self.fill_count = Some(receive);
        Ok(())
    }

    fn stop_fills_for(&self, matches: impl Fn(&str, &str) -> bool) {
        let ids = self
            .items
            .iter()
            .filter(|((volume, path), _)| matches(volume, path))
            .flat_map(|(_, ids)| ids)
            .filter_map(Weak::upgrade)
            .filter(|id| id.fill);
        for id in ids {
            self.shared.discard(&id, true);
        }
        for disk in &self.disks {
            lock(&disk.queue)
                .waiting
                .retain(|item| !item.id.fill || !item.id.forgotten.load(Relaxed));
        }
    }
}

/// Drives background indexing through nonblocking polls on the catalog's owning thread.
pub struct CatalogIndex {
    catalog_path: Option<PathBuf>,
    reads: Arc<ReadsFactory>,
    volume_check: Arc<VolumeCheck>,
    paused: Arc<AtomicBool>,
    yielding: Arc<Mutex<HashMap<char, Instant>>>,
    profiles: Arc<Mutex<Vec<ExternalProgram>>>,
    live: Arc<Mutex<HashSet<String>>>,
    forgotten: HashSet<(String, String)>,
    run: Option<Run>,
    fill_failed: bool,
    /// A batch that adds or changes images was committed since `take_images_committed` (T609).
    images_committed: bool,
    /// A batch that can change the number of a smart collection was committed since
    /// `take_numbers_committed`.
    numbers_committed: bool,
    /// The batches of image records and of marks still in flight when `stop` dropped their run:
    /// each counts as committed when its receipt comes (T609).
    stopped_writes: Vec<StoppedWrite>,
    #[cfg(test)]
    upsert_batches: Vec<usize>,
    #[cfg(test)]
    before_write: Option<Box<BeforeWrite>>,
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
            profiles: Arc::default(),
            live: Arc::default(),
            forgotten: HashSet::new(),
            run: None,
            fill_failed: false,
            images_committed: false,
            numbers_committed: false,
            stopped_writes: Vec::new(),
            #[cfg(test)]
            upsert_batches: Vec::new(),
            #[cfg(test)]
            before_write: None,
        }
    }

    pub fn set_profiles(&mut self, programs: Vec<ExternalProgram>) {
        *lock(&self.profiles) = programs;
    }

    pub fn start(&mut self, roots: Vec<IndexRoot>, full: bool) {
        self.fill_failed = false;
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
                self.profiles.clone(),
            )
        });
        let restarting: HashSet<_> = roots
            .iter()
            .map(|root| (root.volume_key.as_str(), root.path.as_str()))
            .collect();
        run.stop_fills_for(|volume, path| restarting.contains(&(volume, path)));
        for root in roots {
            self.forgotten
                .remove(&(root.volume_key.clone(), root.path.clone()));
            run.enqueue(root, Work::Root { full });
        }
        start_disks(run, path, &self.reads, &self.live);
    }

    pub fn add_files(&mut self, root: IndexRoot, files: Vec<(String, PathBuf)>, number: i64) {
        if !files.is_empty() {
            let mark = ImportMark {
                number,
                retry_on_change: true,
            };
            self.enqueue(root, Work::Files(FileInputs::Imported { files, mark }));
        }
    }

    /// Read files after RawStride has written them, without adding progress.
    pub fn add_written(&mut self, root: IndexRoot, files: Vec<(String, PathBuf)>) {
        if files.is_empty()
            || self
                .forgotten
                .contains(&(root.volume_key.clone(), root.path.clone()))
        {
            return;
        }
        if !self.counting() {
            self.paused.store(false, Relaxed);
        }
        self.enqueue(
            root,
            Work::Files(FileInputs::Written(files.into_iter().collect())),
        );
    }

    /// Check just an open folder for changes, without adding progress.
    pub fn check_folder(&mut self, root: IndexRoot, folder: String) {
        if !lies_under(&folder, &root.path)
            || self
                .forgotten
                .contains(&(root.volume_key.clone(), root.path.clone()))
            || !catalog_scan::enters_folder(
                &folder_on_letter(root.letter, &root.path),
                &folder_on_letter(root.letter, &folder),
            )
        {
            return;
        }
        if !self.counting() {
            self.paused.store(false, Relaxed);
        }
        self.enqueue(root, Work::Folder { folder });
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
                self.profiles.clone(),
            )
        });
        run.enqueue(root, work);
        start_disks(run, path, &self.reads, &self.live);
    }

    pub fn running(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.indexing)
    }

    pub fn counting(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.shared.counting())
    }

    pub fn progress(&self) -> Option<IndexProgress> {
        let run = self.run.as_ref()?;
        let indexing = lock(&run.shared.counts);
        let thumbnails = indexing.active.is_empty();
        let fills;
        let counts = if thumbnails {
            fills = lock(&run.shared.fill_counts);
            &*fills
        } else {
            &*indexing
        };
        if counts.active.is_empty() {
            return None;
        }
        let live = lock(&self.live);
        Some(IndexProgress {
            done: counts.done,
            total: counts.total,
            disks: run
                .started
                .iter()
                .filter(|(key, _)| live.contains(key) && counts.active.contains_key(key))
                .map(|(_, label)| label.clone())
                .collect(),
            paused: if thumbnails {
                run.shared.fill_paused.load(Relaxed)
            } else {
                self.paused.load(Relaxed)
            },
            thumbnails,
        })
    }

    pub fn pause(&mut self) {
        if let Some(run) = &self.run {
            let counts = lock(&run.shared.counts);
            let fills = lock(&run.shared.fill_counts);
            self.paused.store(!counts.active.is_empty(), Relaxed);
            run.shared
                .fill_paused
                .store(!fills.active.is_empty(), Relaxed);
        } else {
            self.paused.store(true, Relaxed);
        }
    }

    pub fn resume(&mut self) {
        self.resume_indexing();
        if let Some(run) = &self.run {
            run.shared.fill_paused.store(false, Relaxed);
        }
    }

    pub fn resume_indexing(&mut self) {
        self.paused.store(false, Relaxed);
    }

    pub fn paused(&self) -> bool {
        self.paused.load(Relaxed)
            || self
                .run
                .as_ref()
                .is_some_and(|run| !run.shared.counting() && run.shared.fill_paused.load(Relaxed))
    }

    pub fn needs_poll(&self) -> bool {
        self.run.as_ref().is_some_and(|run| {
            (run.indexing && !self.paused.load(Relaxed))
                || run.fill_count.is_some()
                || (!run.shared.fill_paused.load(Relaxed)
                    && ((!run.indexing && run.disks.iter().any(|disk| disk.active))
                        || !lock(&run.shared.fill_counts).active.is_empty()))
        })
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
        // A stopped disk thread can still be unwinding while a new run starts.
        self.paused = Arc::default();
        self.fill_failed = false;
        if let Some(run) = self.run.take() {
            run.shared.stop.store(true, Relaxed);
            // What is already committed, and what is still on its way to the writer, is not lost
            // to `take_images_committed` (T609) and `take_numbers_committed`.
            self.images_committed |= run.records_committed;
            self.numbers_committed |= run.numbers_committed;
            self.stopped_writes.extend(
                run.writes
                    .into_iter()
                    .filter(|write| write.is_records || write.changes_numbers)
                    .map(|write| StoppedWrite {
                        receipt: write.receipt,
                        is_records: write.is_records,
                        changes_numbers: write.changes_numbers,
                    }),
            );
            for disk in run.disks {
                let mut queue = lock(&disk.queue);
                queue.waiting.clear();
                queue.imports.clear();
                queue.clear_active();
            }
        }
    }

    pub fn stop_fill(&mut self) {
        if let Some(run) = &mut self.run {
            run.fill_roots.clear();
            run.fill_count = None;
            run.stop_fills_for(|_, _| true);
        }
    }

    pub fn thumbnail_failed(&mut self, error: CatalogError) -> Option<IndexNotice> {
        if std::mem::replace(&mut self.fill_failed, true) {
            return None;
        }
        self.stop_fill();
        Some(IndexNotice::ThumbnailsFailed { error })
    }

    pub fn forget_root(&mut self, volume_key: &str, path: &str) {
        let key = (volume_key.to_owned(), path.to_owned());
        self.forgotten.insert(key.clone());
        if !self.counting() {
            self.paused.store(false, Relaxed);
        }
        let Some(run) = &mut self.run else { return };
        if let Some(ids) = run.items.remove(&key) {
            for id in ids.into_iter().filter_map(|id| id.upgrade()) {
                run.shared.discard(&id, true);
            }
        }
        if let Some(disk) = run.disks.iter().find(|disk| disk.key == volume_key) {
            let mut queue = lock(&disk.queue);
            queue.waiting.retain(|item| item.root.path != path);
            queue.imports.retain(|_, (root, _)| root != path);
            if queue.active_path.as_deref() == Some(path) {
                queue.clear_active();
            }
        }
    }

    pub fn stop_if_catalog_failed(&mut self, catalog: &CatalogShell) {
        if catalog.state() != &CatalogState::Open {
            self.stop();
        }
    }

    /// Whether a batch that adds or changes images (new images, a changed file, RawStride's own
    /// writes through `add_written`) was committed since the last call (ADR 0030 K-Q152, T609).
    /// Batches of thumbnails or of marks only are not counted. `poll` collects the commits; those
    /// of a stopped run's batches still in flight are seen here once the catalog has polled them.
    pub fn take_images_committed(&mut self) -> bool {
        self.collect_stopped_writes();
        std::mem::take(&mut self.images_committed)
    }

    /// Whether a batch that can change the number of a smart collection was committed since the
    /// last call (ADR 0030 K-Q186): those of `take_images_committed`, and images marked Missing or
    /// found again and editor links. Stored thumbnails are not counted. The commits are collected
    /// as for `take_images_committed`.
    pub fn take_numbers_committed(&mut self) -> bool {
        self.collect_stopped_writes();
        std::mem::take(&mut self.numbers_committed)
    }

    fn collect_stopped_writes(&mut self) {
        self.stopped_writes
            .retain(|write| match write.receipt.try_recv() {
                Ok(()) => {
                    self.images_committed |= write.is_records;
                    self.numbers_committed |= write.changes_numbers;
                    false
                }
                Err(TryRecvError::Empty) => true,
                Err(TryRecvError::Disconnected) => false,
            });
    }

    /// The caller polls the catalog first so that answered writes free their slots.
    pub fn poll(&mut self, catalog: &mut CatalogShell) -> Vec<IndexNotice> {
        let (Some(run), Some(path)) = (&mut self.run, &self.catalog_path) else {
            return Vec::new();
        };
        let mut notices = Vec::new();
        let mut fill_error = None;
        let collected = run.collect_writes();
        self.images_committed |= std::mem::take(&mut run.records_committed);
        self.numbers_committed |= std::mem::take(&mut run.numbers_committed);
        if !collected {
            self.stop();
            return notices;
        }
        // Check before draining messages so the last indexing notices precede Finished.
        let finished = run.indexing && run.indexing_drained();
        while let Ok(message) = run.notices.try_recv() {
            match message {
                Message::Notice(id, notice) if !id.forgotten.load(Relaxed) => notices.push(notice),
                Message::Ended(key) => {
                    if let Some(position) = run.disks.iter().position(|disk| disk.key == key) {
                        let mut disk = run.disks.remove(position);
                        disk.active = false;
                        run.disks.push(disk);
                    }
                    run.started.retain(|(volume, _)| *volume != key);
                }
                Message::FillRoot(id, root) if !self.fill_failed => {
                    run.fill_roots.push((id, root));
                }
                Message::FillFailed(id, error) if !id.forgotten.load(Relaxed) => {
                    fill_error.get_or_insert(error);
                }
                Message::Notice(..) | Message::FillRoot(..) | Message::FillFailed(..) => {}
            }
        }
        if finished {
            let paths: Vec<_> = std::mem::take(&mut run.unreadable)
                .into_iter()
                .filter_map(|(path, id)| (!id.forgotten.load(Relaxed)).then_some(path))
                .collect();
            if !paths.is_empty() {
                notices.push(IndexNotice::Unreadable { paths });
            }
            notices.push(IndexNotice::Finished);
            run.indexing = false;
        }
        if !self.fill_failed && fill_error.is_none() {
            fill_error = run.queue_fills(path).err();
        }
        let mut write_failed = false;
        while catalog.pending_writes() < 2 {
            let Some(pending) = run
                .ready_batches
                .pop_front()
                .or_else(|| run.batches.try_recv().ok())
            else {
                break;
            };
            // A signature in the last marks batch certifies the earlier link batches.
            // Wait for their commit receipts before handing it to the writer.
            if matches!(&pending.batch, Batch::Marks { marks, .. }
                if matches!(marks.last(), Some(Mark::Profiles { .. })))
                && run
                    .writes
                    .iter()
                    .any(|write| write.is_marks && Arc::ptr_eq(&write.id, &pending.id))
            {
                run.ready_batches.push_front(pending);
                break;
            }
            let PendingBatch {
                id,
                root,
                gone,
                batch,
                flights,
                counted,
                following,
            } = pending;
            let is_marks = matches!(batch, Batch::Marks { .. });
            if id.forgotten.load(Relaxed)
                || (id.fill && fill_error.is_some())
                || !can_write(&id, &root, &run.shared, &gone, &mut notices)
            {
                if is_marks {
                    id.skipped_marks.store(true, Relaxed);
                }
                continue;
            }
            let is_records = matches!(batch, Batch::Records(_));
            #[cfg(test)]
            let is_upsert = is_records;
            let is_thumbnail = matches!(batch, Batch::Thumbnails(..));
            let mut images = Vec::new();
            let mut rereads = BTreeMap::<_, Vec<_>>::new();
            let mut following = following;
            let mut fill_reply = None;
            let changes = match batch {
                Batch::Marks { folder, marks } => {
                    if folder.as_ref().is_some_and(|folder| {
                        local_dir(&folder_on_letter(root.letter, folder)).is_err()
                    }) {
                        id.skipped_marks.store(true, Relaxed);
                        continue;
                    }
                    // A reachable root can come back before the last batch. Its
                    // signature still cannot certify any marks we skipped.
                    let skipped_marks = id.skipped_marks.load(Relaxed);
                    marks
                        .into_iter()
                        .filter(|mark| !skipped_marks || !matches!(mark, Mark::Profiles { .. }))
                        .filter_map(|mark| mark.revalidate(&root))
                        .collect::<Vec<_>>()
                }
                Batch::Records(records) => {
                    let mut changes = Vec::new();
                    let mut written_records = HashMap::<_, HashSet<_>>::new();
                    for ((path, stamp, record, preserved_name, import), flight) in
                        records.into_iter().zip(flights)
                    {
                        let mark = import.map(|import| Change::AddToLastImport {
                            number: import.number,
                            volume_key: record.volume_key.clone(),
                            folder: record.folder.clone(),
                            file_name: record.file_name.clone(),
                        });
                        let current = local_stamp(&path, &stamp.folder);
                        if current.as_ref() == Some(&stamp) {
                            if following.is_some() {
                                written_records
                                    .entry(stamp.folder)
                                    .or_default()
                                    .insert(stamp.file_name);
                            }
                            images.push((flight, record.unreadable));
                            let preserved_name =
                                preserved_name.map(|name| Change::SetPreservedName {
                                    volume_key: record.volume_key.clone(),
                                    folder: record.folder.clone(),
                                    file_name: record.file_name.clone(),
                                    name,
                                });
                            changes.push(Change::Upsert(record));
                            changes.extend(preserved_name);
                        } else if current.is_some()
                            && let Some(import) = import.filter(|import| import.retry_on_change)
                        {
                            rereads
                                .entry(import.number)
                                .or_default()
                                .push((stamp.folder, path));
                        }
                        changes.extend(mark);
                    }
                    if let Some(Batch::Thumbnails(thumbnails, _)) = &mut following {
                        thumbnails.retain(|change| match change {
                            Change::SetThumbnail {
                                folder, file_name, ..
                            } => written_records
                                .get(folder)
                                .is_some_and(|names| names.contains(file_name)),
                            _ => false,
                        });
                        if thumbnails.is_empty() {
                            following = None;
                        }
                    }
                    changes
                }
                Batch::Thumbnails(changes, reply) => {
                    fill_reply = reply;
                    changes
                }
            };
            if changes.is_empty() {
                continue;
            }
            if !can_write(&id, &root, &run.shared, &gone, &mut notices) {
                if is_marks {
                    id.skipped_marks.store(true, Relaxed);
                }
                continue;
            }
            #[cfg(test)]
            let size = images.len();
            #[cfg(test)]
            let changes = {
                let mut changes = changes;
                if let Some(before_write) = &mut self.before_write {
                    before_write(&mut changes);
                }
                changes
            };
            let changes_numbers = changes.iter().any(changes_numbers);
            let result = catalog.write_with_receipt(changes).map(|receipt| {
                for (number, files) in rereads {
                    let mark = ImportMark {
                        number,
                        retry_on_change: false,
                    };
                    run.enqueue(
                        root.clone(),
                        Work::Files(FileInputs::Imported { files, mark }),
                    );
                }
                let following = following.map(|batch| PendingBatch {
                    id: id.clone(),
                    root,
                    gone,
                    batch,
                    flights: Vec::new(),
                    counted: counted.clone(),
                    following: None,
                });
                run.writes.push_back(IndexWrite {
                    id,
                    receipt,
                    is_marks,
                    is_records,
                    changes_numbers,
                    images,
                    _counted: counted,
                    following,
                    fill_reply,
                });
            });
            if let Err(error) = result {
                if is_thumbnail {
                    fill_error.get_or_insert(error);
                    continue;
                }
                notices.push(IndexNotice::WriteFailed(error));
                write_failed = true;
                break;
            }
            #[cfg(test)]
            if is_upsert {
                self.upsert_batches.push(size);
            }
        }
        if write_failed {
            self.stop();
        } else {
            if fill_error.is_none() {
                start_disks(run, path, &self.reads, &self.live);
            }
            if !run.indexing
                && run.fill_count.is_none()
                && run.writes.is_empty()
                && run
                    .disks
                    .iter()
                    .all(|disk| !disk.active && lock(&disk.queue).waiting.is_empty())
            {
                self.run = None;
            }
            if let Some(error) = fill_error
                && let Some(notice) = self.thumbnail_failed(error)
            {
                notices.push(notice);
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
    let fill_paused = run.shared.fill_paused.load(Relaxed);
    let mut candidates: Vec<_> = run
        .disks
        .iter_mut()
        .filter(|disk| !disk.active)
        .filter_map(|disk| {
            let queue = lock(&disk.queue);
            let next = queue.ready_item(fill_paused)?;
            let display = queue
                .waiting
                .iter()
                .find(|item| !item.id.quiet && !item.id.fill)
                .unwrap_or(next);
            let candidate = (next.id.fill, display.id.clone(), display.root.clone());
            drop(queue);
            Some((disk, candidate))
        })
        .collect();
    candidates.sort_by_key(|(_, (fill, _, _))| *fill);
    *lock(&run.shared.waiting_disks) = candidates
        .iter()
        .map(|(disk, _)| disk.key.clone())
        .collect();
    for (disk, (fill, id, root)) in candidates {
        let Some(slot) = Slot::reserve(live, &disk.key) else {
            continue;
        };
        lock(&run.shared.waiting_disks).remove(&disk.key);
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
            if fill {
                let error = CatalogError::Thumbnails(error.to_string());
                let _ = run.shared.notices.send(Message::FillFailed(id, error));
            } else if !id.quiet {
                let notice = IndexNotice::ReadsFailed {
                    root,
                    error: error.to_string(),
                };
                let _ = run.shared.notices.send(Message::Notice(id, notice));
            }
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

struct ThumbnailMaker {
    decoder: Decoder,
    encoder: Encoder,
    cache: TransformCache,
}

impl ThumbnailMaker {
    fn new() -> Option<Self> {
        Some(Self {
            decoder: Decoder::new().ok()?,
            encoder: Encoder::new().ok()?,
            cache: TransformCache::default(),
        })
    }

    fn make(&mut self, path: &Path, orientation: Option<u16>) -> Result<Vec<u8>, ThumbError> {
        catalog_thumbnail(
            path,
            orientation,
            &mut self.decoder,
            &mut self.encoder,
            &self.cache,
        )
    }
}

fn stored_thumbnail(
    result: Result<Vec<u8>, ThumbError>,
    stamp_unchanged: bool,
) -> Option<Option<Vec<u8>>> {
    stamp_unchanged.then(|| result.ok())
}

impl DiskThread {
    fn run(&self) {
        let mut reader = None;
        let mut thumbnail_maker = ThumbnailMaker::new();
        // A later root can discover that the disk went away. Keep all mark observations
        // until the disk's counted queue has drained successfully.
        let mut deferred = Vec::new();
        while let Some(item) = self.next_item(&mut deferred) {
            if item.id.fill {
                if self.fill(&item, thumbnail_maker.as_mut()) && !self.cancelled(&item) {
                    let give_slot = !lock(&self.shared.waiting_disks).is_empty();
                    let mut queue = lock(&self.queue);
                    if !self.cancelled(&item) {
                        queue.waiting.push_back(item);
                    }
                    if give_slot {
                        break;
                    }
                } else {
                    self.shared.discard(&item.id, false);
                }
                if self.gone.load(Relaxed) {
                    self.shared.discard_queue(&self.queue);
                    break;
                }
                continue;
            }
            let success = !self.gone.load(Relaxed)
                && (!self.ready(&item)
                    || self.process(&item, &mut reader, &mut deferred, &mut thumbnail_maker));
            self.shared.discard(&item.id, false);
            if !success || self.gone.load(Relaxed) {
                self.shared.discard_queue(&self.queue);
                break;
            }
        }
    }

    fn flush_marks(&self, marks: DeferredMarks) {
        let DeferredMarks {
            id,
            root,
            folder,
            marks,
            listing: _,
            _counted,
        } = marks;
        let directory = folder
            .as_ref()
            .map(|folder| folder_on_letter(root.letter, folder));
        let mut marks = marks.into_iter();
        loop {
            let marks: Vec<_> = marks.by_ref().take(WRITE_BATCH).collect();
            if marks.is_empty()
                || directory
                    .as_deref()
                    .is_some_and(|dir| local_dir(dir).is_err())
                || !self.send(
                    &id,
                    &root,
                    Batch::Marks {
                        folder: folder.clone(),
                        marks,
                    },
                    None,
                )
            {
                return;
            }
        }
    }

    fn next_item(&self, deferred: &mut Vec<DeferredMarks>) -> Option<Item> {
        let mut queue = lock(&self.queue);
        queue.clear_active();
        if !deferred.is_empty()
            && queue
                .waiting
                .iter()
                .all(|item| item.id.quiet || item.id.fill)
        {
            drop(queue);
            // Push order and listing order can differ when a watcher check runs
            // between root chunks. Include folders even when their links did not change.
            let mut newest = HashMap::new();
            for item in deferred
                .iter()
                .filter(|item| !item.id.forgotten.load(Relaxed))
            {
                let folders = newest
                    .entry(item.root.path.clone())
                    .or_insert_with(HashMap::new);
                for folder in &item.listing.folders {
                    let number = folders.entry(folder.clone()).or_insert(item.listing.number);
                    *number = (*number).max(item.listing.number);
                }
            }
            for mut marks in deferred.drain(..) {
                let folders = newest.get(&marks.root.path);
                marks.marks.retain(|mark| match mark {
                    Mark::Links {
                        folder, listing, ..
                    } => folders
                        .and_then(|folders| folders.get(folder))
                        .is_none_or(|number| listing >= number),
                    _ => true,
                });
                self.flush_marks(marks);
            }
            queue = lock(&self.queue);
        }
        queue.ready_item(self.shared.fill_paused.load(Relaxed))?;
        let item = queue.waiting.pop_front()?;
        queue.active_path = Some(item.root.path.clone());
        if matches!(item.work, Work::Root { .. }) {
            queue.active_root = Some(item.root.path.clone());
        }
        Some(item)
    }

    fn waiting_quiet(&self) -> usize {
        lock(&self.queue)
            .waiting
            .iter()
            .take_while(|item| item.id.quiet)
            .count()
    }

    fn read_waiting_quiet(
        &self,
        count: usize,
        reader: &mut Option<Box<dyn CatalogReads>>,
        deferred: &mut Vec<DeferredMarks>,
        thumbnail_maker: &mut Option<ThumbnailMaker>,
    ) {
        // Limit this turn to the amount of work already waiting at the chunk boundary.
        for _ in 0..count {
            let item = {
                let mut queue = lock(&self.queue);
                queue.waiting.pop_front_if(|item| item.id.quiet)
            };
            let Some(item) = item else { break };
            if self.ready(&item) {
                self.process(&item, reader, deferred, thumbnail_maker);
            }
            if self.gone.load(Relaxed) || self.shared.stop.load(Relaxed) {
                break;
            }
        }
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
                    Work::Files(FileInputs::Imported { files, mark }) if mark.retry_on_change => {
                        Some((waiting, files))
                    }
                    _ => None,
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
        let mut duplicates = HashMap::<_, HashMap<_, _>>::new();
        for (id, root, (folder, source)) in &candidates {
            if self.cancelled(item) {
                return;
            }
            if let Some(path) = verified_import_path(root, folder, source)
                && paths.contains(&path)
            {
                duplicates
                    .entry(Arc::as_ptr(id))
                    .or_default()
                    .insert((folder, source), path);
            }
        }
        if duplicates.is_empty() {
            return;
        }
        let mut queue = lock(&self.queue);
        if self.cancelled(item) {
            return;
        }
        let mut verified = Vec::new();
        queue.waiting.retain_mut(|waiting| {
            let (Work::Files(FileInputs::Imported { files, .. }), Some(duplicates)) =
                (&mut waiting.work, duplicates.get(&Arc::as_ptr(&waiting.id)))
            else {
                return true;
            };
            let before = files.len();
            files.retain(|(folder, source)| {
                if let Some(path) = duplicates.get(&(folder, source)) {
                    verified.push((
                        waiting.root.clone(),
                        folder.clone(),
                        source.clone(),
                        path.clone(),
                    ));
                    false
                } else {
                    true
                }
            });
            if before != files.len() {
                self.shared
                    .subtract(&waiting.id, (before - files.len()) as u64);
            }
            !files.is_empty()
        });
        for (root, folder, source, path) in verified {
            if let Some(mark) = queue.take_import(&root, &folder, &source) {
                queue.mark_import(path.clone(), path, mark);
            }
        }
    }

    fn cancelled(&self, item: &Item) -> bool {
        self.shared.stop.load(Relaxed) || item.id.forgotten.load(Relaxed)
    }

    fn ready(&self, item: &Item) -> bool {
        let letter = item.root.letter.to_ascii_uppercase();
        while !self.cancelled(item) && !self.gone.load(Relaxed) {
            if item.id.fill && self.fill_interrupted() {
                return false;
            }
            if (item.id.fill || !self.shared.paused.load(Relaxed))
                && !lock(&self.shared.yielding)
                    .get(&letter)
                    .is_some_and(|&end| Instant::now() < end)
            {
                return !self.cancelled(item) && !self.gone.load(Relaxed);
            }
            if item.id.fill && !lock(&self.shared.waiting_disks).is_empty() {
                return false;
            }
            thread::sleep(WAIT);
        }
        false
    }

    fn notice(&self, item: &Item, notice: IndexNotice) {
        if item.id.quiet {
            return;
        }
        let _ = self
            .shared
            .notices
            .send(Message::Notice(item.id.clone(), notice));
    }

    fn send(&self, id: &ItemId, root: &IndexRoot, batch: Batch, following: Option<Batch>) -> bool {
        let flights = match &batch {
            Batch::Marks { .. } | Batch::Thumbnails(..) => Vec::new(),
            Batch::Records(records) => records
                .iter()
                .map(|(path, stamp, _, _, _)| {
                    InFlight::new(
                        &self.shared.flights,
                        (root.volume_key.clone(), path.clone()),
                        stamp.clone(),
                        id,
                    )
                })
                .collect(),
        };
        let mut message = PendingBatch {
            id: id.clone(),
            root: root.clone(),
            gone: self.gone.clone(),
            batch,
            flights,
            counted: lock(&id.counted).upgrade(),
            following,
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

    fn send_records(
        &self,
        item: &Item,
        records: &mut RecordBatch,
        thumbnails: &mut Vec<Change>,
    ) -> bool {
        let following =
            (!thumbnails.is_empty()).then(|| Batch::Thumbnails(std::mem::take(thumbnails), None));
        self.send(
            &item.id,
            &item.root,
            Batch::Records(std::mem::take(records)),
            following,
        )
    }

    fn disk_gone(&self, id: &ItemId, root: &IndexRoot) {
        if let Some((id, notice)) = self.shared.disk_loss(&self.gone, id, root) {
            let _ = self.shared.notices.send(Message::Notice(id, notice));
        }
    }

    fn fill_interrupted(&self) -> bool {
        self.shared.fill_paused.load(Relaxed)
            || lock(&self.queue)
                .waiting
                .front()
                .is_some_and(|item| !item.id.fill)
    }

    fn fill_connected(&self, item: &Item) -> bool {
        if !(self.shared.volume_check)(&item.root) {
            self.disk_gone(&item.id, &item.root);
        }
        !self.gone.load(Relaxed) && !self.cancelled(item)
    }

    // Return true to put the fill back at the end of the queue for another chunk.
    fn fill(&self, item: &Item, maker: Option<&mut ThumbnailMaker>) -> bool {
        if !self.fill_connected(item) {
            return false;
        }
        if !self.ready(item) {
            return self.fill_connected(item);
        }
        let Some(maker) = maker else {
            self.fill_failed(
                item,
                CatalogError::Thumbnails("The thumbnail encoder or decoder could not start".into()),
            );
            return false;
        };
        let root = &item.root;
        let images = Reader::open(&self.path).and_then(|reader| {
            reader.images_needing_thumbnails(&root.volume_key, &root.path, READ_CHUNK)
        });
        let images = match images {
            Ok(images) => images,
            Err(error) => {
                if self.fill_connected(item) {
                    self.fill_failed(item, error);
                }
                return false;
            }
        };
        let mut changes = Vec::new();
        let mut interrupted = false;
        for (folder, file_name, size, mtime, orientation) in images {
            if !self.ready(item) || !self.fill_connected(item) {
                interrupted = true;
                break;
            }
            let path = folder_on_letter(root.letter, &folder).join(&file_name);
            let Some(stamp) = local_stamp(&path, &folder) else {
                continue;
            };
            if (stamp.size, stamp.mtime_ns) != (size, mtime) {
                continue;
            }
            let result = maker.make(&path, orientation);
            #[cfg(test)]
            self.after_thumbnail(&path);
            let unchanged = local_stamp(&path, &folder).as_ref() == Some(&stamp);
            if let Some(jpeg) = stored_thumbnail(result, unchanged) {
                changes.push(Change::SetThumbnail {
                    volume_key: root.volume_key.clone(),
                    folder,
                    file_name,
                    size,
                    mtime,
                    orientation,
                    jpeg,
                });
            }
        }
        if !self.fill_connected(item) {
            return false;
        }
        if changes.is_empty() {
            // A whole chunk can have gone stale since the change check. Leave those
            // images for the next check instead of repeatedly querying the same rows.
            return interrupted;
        }
        let amount = changes.len() as u64;
        let (reply, receipt) = mpsc::channel();
        if self.send(
            &item.id,
            root,
            Batch::Thumbnails(changes, Some(reply)),
            None,
        ) {
            while !self.cancelled(item) && !self.gone.load(Relaxed) {
                match receipt.recv_timeout(WAIT) {
                    Ok(()) => {
                        self.shared.read(&item.id, amount);
                        return true;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => return false,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
        }
        false
    }

    fn fill_failed(&self, item: &Item, error: CatalogError) {
        let _ = self
            .shared
            .notices
            .send(Message::FillFailed(item.id.clone(), error));
    }

    #[cfg(test)]
    fn after_thumbnail(&self, path: &Path) {
        let hook = lock(&self.shared.after_thumbnail).clone();
        if let Some(hook) = hook {
            hook(path);
        }
    }

    fn process(
        &self,
        item: &Item,
        reader: &mut Option<Box<dyn CatalogReads>>,
        deferred: &mut Vec<DeferredMarks>,
        thumbnail_maker: &mut Option<ThumbnailMaker>,
    ) -> bool {
        if !item.id.quiet {
            self.read_waiting_quiet(self.waiting_quiet(), reader, deferred, thumbnail_maker);
        }
        if self.cancelled(item) {
            return true;
        }
        if self.gone.load(Relaxed) || !(self.shared.volume_check)(&item.root) {
            self.disk_gone(&item.id, &item.root);
            return false;
        }
        if !item.id.quiet && reader.is_none() {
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
            Work::Fill => return true,
            Work::Root { .. } | Work::Folder { .. } => {
                let plan = self.plan(item, &root_dir);
                if self.cancelled(item) {
                    return true;
                }
                if !(self.shared.volume_check)(&item.root) {
                    self.disk_gone(&item.id, &item.root);
                    return false;
                }
                let Some(plan) = plan else {
                    return true;
                };
                if local_dir(&root_dir).is_err() {
                    self.root_not_found(item);
                    return true;
                }
                marks = Some((plan.marks, plan.listing));
                self.shared.add(&item.id, plan.read.len() as u64);
                for stamp in plan.read {
                    let folder = folder_on_letter(item.root.letter, &stamp.folder);
                    let path = folder.join(&stamp.file_name);
                    folders.entry(folder).or_default().push((path, stamp));
                }
            }
            Work::Files(files) => {
                // Upserts preserve links at the same path. A move removes the old row and
                // its links. The export stays behind, and the moved edit companion regains
                // its link on a watcher or change check of the destination (ADR 0029 §2.6).
                // Editor exports in unwatched subfolders are found by the next change check.
                marks = None;
                let mut verified = HashSet::new();
                let inputs: Box<dyn Iterator<Item = &FileInput>> = match files {
                    FileInputs::Imported { files, .. } => Box::new(files.iter()),
                    FileInputs::Written(files) => Box::new(files.iter()),
                };
                for (folder, source) in inputs {
                    if self.cancelled(item) {
                        return true;
                    }
                    let import = match files {
                        FileInputs::Imported { .. } => {
                            let mut queue = lock(&self.queue);
                            if self.cancelled(item) {
                                return true;
                            }
                            queue.take_import(&item.root, folder, source)
                        }
                        FileInputs::Written(_) => None,
                    };
                    let Some(path) = verified_import_path(&item.root, folder, source) else {
                        continue;
                    };
                    if let Some(mut mark) = import {
                        let mut queue = lock(&self.queue);
                        if self.cancelled(item) {
                            return true;
                        }
                        // This item gives the import its own read. Only imports folded into
                        // another read need a fallback when its stamp becomes stale.
                        mark.retry_on_change = false;
                        queue.mark_import(path.clone(), path.clone(), mark);
                    }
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
                if let FileInputs::Imported { files, .. } = files {
                    self.shared
                        .subtract(&item.id, (files.len() - verified.len()) as u64);
                    self.publish_import_paths(item, verified);
                }
            }
        }

        let mut records = Vec::with_capacity(WRITE_BATCH);
        let mut thumbnails = Vec::new();
        let thumbnail_stamps = if folders.is_empty() || thumbnail_maker.is_none() {
            None
        } else {
            Reader::open(&self.path)
                .and_then(|reader| reader.thumbnail_stamps(&item.root.volume_key, &item.root.path))
                .ok()
        };
        let written = matches!(item.work, Work::Files(FileInputs::Written(_)));
        let mut keep_disk = true;
        'folders: for (folder, images) in &folders {
            for chunk in images.chunks(READ_CHUNK) {
                if !item.id.quiet {
                    let quiet = self.waiting_quiet();
                    if quiet != 0 {
                        // Publish the reads from the preceding chunks before a quiet
                        // read checks whether its current stamp is already in flight.
                        if !records.is_empty()
                            && !self.send_records(item, &mut records, &mut thumbnails)
                        {
                            return !self.gone.load(Relaxed);
                        }
                        self.read_waiting_quiet(quiet, reader, deferred, thumbnail_maker);
                    }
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
                let refreshed;
                let chunk = if item.id.quiet {
                    if !catalog_scan::enters_folder(&root_dir, folder) {
                        continue;
                    }
                    refreshed = chunk
                        .iter()
                        .filter_map(|(path, previous)| {
                            let stamp = local_stamp(path, &previous.folder)?;
                            (!self.shared.in_flight(&item.root, path, &stamp))
                                .then(|| (path.clone(), stamp))
                        })
                        .collect::<Vec<_>>();
                    &refreshed
                } else {
                    chunk
                };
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
                if written {
                    lock(&self.queue).chunk.clear();
                } else {
                    self.prune_imports(
                        item,
                        &results.iter().map(|(path, _)| path.clone()).collect(),
                        !item.id.quiet,
                    );
                }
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
                        let imports = if !written {
                            lock(&self.queue).active_imports.remove(path)
                        } else {
                            None
                        };
                        let import = imports
                            .into_iter()
                            .flatten()
                            .filter_map(|(source, mark)| {
                                source
                                    .parent()
                                    .zip(path.parent())
                                    .filter(|(source, parent)| same_local_dir(source, parent))
                                    .map(|_| mark)
                            })
                            .max();
                        let summary = summaries.remove(path).flatten();
                        let mut values = result.ok();
                        let preserved_name = values
                            .as_mut()
                            .map(|values| values.preserved_name.take().unwrap_or_default());
                        let record = image_record(item, path, stamp, summary.as_ref(), values);
                        if !record.unreadable
                            && let (Some(stamps), Some(maker)) =
                                (&thumbnail_stamps, thumbnail_maker.as_mut())
                            && stamps.get(&(record.folder.clone(), record.file_name.clone()))
                                != Some(&(record.size, record.mtime_ns, record.orientation))
                        {
                            if !self.ready(item) || self.cancelled(item) {
                                return !self.gone.load(Relaxed);
                            }
                            let result = maker.make(path, record.orientation);
                            #[cfg(test)]
                            self.after_thumbnail(path);
                            let unchanged =
                                local_stamp(path, &stamp.folder).as_ref() == Some(stamp);
                            if let Some(jpeg) = stored_thumbnail(result, unchanged) {
                                thumbnails.push(Change::SetThumbnail {
                                    volume_key: record.volume_key.clone(),
                                    folder: record.folder.clone(),
                                    file_name: record.file_name.clone(),
                                    size: record.size,
                                    mtime: record.mtime_ns,
                                    orientation: record.orientation,
                                    jpeg,
                                });
                            }
                        }
                        records.push((path.clone(), stamp.clone(), record, preserved_name, import));
                        if records.len() == WRITE_BATCH
                            && !self.send_records(item, &mut records, &mut thumbnails)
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
            self.send_records(item, &mut records, &mut thumbnails);
        }
        if keep_disk
            && !self.cancelled(item)
            && let Some((marks, listing)) = marks
        {
            deferred.push(DeferredMarks {
                id: item.id.clone(),
                root: item.root.clone(),
                folder: match &item.work {
                    Work::Folder { folder } => Some(folder.clone()),
                    _ => None,
                },
                marks,
                listing,
                _counted: item.counted.clone(),
            });
        }
        if keep_disk && matches!(item.work, Work::Root { .. }) && !self.cancelled(item) {
            let _ = self
                .shared
                .notices
                .send(Message::FillRoot(item.id.clone(), item.root.clone()));
        }
        (keep_disk || item.id.quiet) && !self.gone.load(Relaxed)
    }

    fn root_not_found(&self, item: &Item) {
        if !item.id.root_not_found.swap(true, Relaxed) {
            self.notice(
                item,
                IndexNotice::RootNotFound {
                    root: item.root.clone(),
                },
            );
        }
    }

    fn plan(&self, item: &Item, root_dir: &Path) -> Option<CheckPlan> {
        let root = &item.root;
        let profiles = lock(&self.shared.profiles).clone();
        let active = profiles_active(&profiles);
        let listing_number = self.shared.listings.fetch_add(1, Relaxed);
        let (listed, folder, full) = match &item.work {
            Work::Root { full } => (
                catalog_scan::list_root(root_dir, &root.path, &self.shared.stop, active),
                None,
                *full,
            ),
            Work::Folder { folder } => {
                let dir = folder_on_letter(root.letter, folder);
                if !catalog_scan::enters_folder(root_dir, &dir) {
                    return None;
                }
                (
                    catalog_scan::list_folder(&dir, folder, &self.shared.stop, active),
                    Some(folder.as_str()),
                    false,
                )
            }
            Work::Files(_) | Work::Fill => return None,
        };
        let listing = match listed {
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
        #[cfg(test)]
        let listing = {
            let mut listing = listing;
            let after_listing = lock(&self.shared.after_listing).clone();
            if let Some(after_listing) = after_listing {
                after_listing(&mut listing);
            }
            listing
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
        // Take the in-flight stamps before the query. A write acknowledged during
        // the query can still be absent from the query's view of the catalog.
        let flights = folder.map(|folder| self.shared.folder_flights(root, folder));
        let counted = if active {
            let subfolders = folder.map_or_else(Default::default, |folder| {
                let dir = folder_on_letter(root.letter, folder);
                catalog_scan::read_pattern_subfolders(root_dir, &dir, folder, &profiles)
            });
            catalog_scan::listing_links(&listing, &profiles, &subfolders)
        } else {
            catalog_scan::ListingLinks::default()
        };
        let inputs = Reader::open(&self.path).and_then(|reader| {
            let volume = &root.volume_key;
            let (stamps, links) = match folder {
                Some(folder) => (
                    reader.folder_stamps(volume, folder)?,
                    reader.folder_links(volume, folder)?,
                ),
                None => (
                    reader.stamps(volume, &root.path)?,
                    reader.links(volume, &root.path)?,
                ),
            };
            // Before schema 6 the catalog never read xmpMM:PreservedFileName (K-Q134).
            // Read only linked exports with that value still unknown, once.
            let mut reread = if full || counted.links.is_empty() {
                HashSet::new()
            } else {
                catalog_scan::export_targets(&counted, &listing)
            };
            if !reread.is_empty() {
                let unread: HashSet<_> = match folder {
                    Some(folder) => reader.folder_unread_preserved(volume, folder)?,
                    None => reader.unread_preserved(volume, &root.path)?,
                }
                .into_iter()
                .collect();
                reread.retain(|key| unread.contains(key));
            }
            Ok((stamps, links, reread))
        });
        match inputs {
            Ok((stamps, stored_links, reread)) => {
                let mut plan = catalog_scan::plan(
                    &listing,
                    &stamps,
                    catalog_scan::is_fat(&root.volume_key),
                    full,
                    &reread,
                );
                if let Some(flights) = flights {
                    plan.read.retain(|stamp| !flights.contains(stamp));
                }
                let mut marks: Vec<_> = plan
                    .missing
                    .into_iter()
                    .map(|(folder, file_name)| Mark::Missing { folder, file_name })
                    .collect();
                // Both lists are sorted by (folder, file name). Preserve the exact listing
                // stamp, even on volumes where planning tolerates rounded timestamps.
                let mut found = plan.found.iter().peekable();
                for stamp in &listing.images {
                    if found.peek().is_some_and(|(folder, file_name)| {
                        *folder == stamp.folder && *file_name == stamp.file_name
                    }) {
                        found.next();
                        marks.push(Mark::Found(stamp.clone()));
                    }
                }
                marks.extend(
                    catalog_scan::link_changes(&counted, &listing, &stored_links)
                        .into_iter()
                        .map(|(folder, file_name, links)| Mark::Links {
                            folder,
                            file_name,
                            links,
                            listing: listing_number,
                        }),
                );
                if folder.is_none() {
                    marks.push(Mark::Profiles {
                        signature: profile_signature(&profiles),
                    });
                }
                let folders = listing
                    .images
                    .into_iter()
                    .map(|image| image.folder)
                    .chain(listing.names.into_keys())
                    .chain(std::iter::once(folder.unwrap_or(&root.path).to_owned()))
                    .collect();
                Some(CheckPlan {
                    read: plan.read,
                    marks,
                    listing: LinkListing {
                        number: listing_number,
                        folders,
                    },
                })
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
        record.orientation = values.orientation;
        record.xmp_capture_time = values.xmp_capture_time.clone();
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

#[cfg(test)]
mod filter_round_trip {
    use super::*;
    use crate::filter_values::{ExifSummary, iptc_values};
    use crate::meta_filter::{Condition, Filter, ImageValues, Row};
    use rawstride_metadata::{FilterValues, LanguageTexts};

    #[test]
    fn catalog_records_and_folder_values_match_the_same_filters() {
        let exif = ExifSummary {
            make: Some("Test".into()),
            model: Some("Camera".into()),
            serial_number: Some("42".into()),
            lens: Some("Telephoto".into()),
            date_time_original: Some("2023:01:02 03:04:05".into()),
            exposure_time: Some((1, 125)),
            f_number: Some(5.6),
            focal_length: Some(300.0),
            iso: Some(400),
        };
        let texts = FilterValues {
            title: vec!["Osprey".into(), "Fiskgjuse".into()],
            headline: vec!["At the lake".into()],
            description: vec!["A bird in flight".into()],
            keywords: vec!["bird".into(), "flight".into()],
            person_shown: vec!["Photographer".into()],
            creator: vec!["Author".into()],
            copyright_notice: vec!["All rights reserved".into()],
            city: vec!["Uppsala".into()],
            country: vec!["Sweden".into()],
            location: vec!["Lakeshore".into()],
            position: None,
        };
        let xmp = "2024:02:03 04:05:06";
        let values = CatalogValues {
            xmp_capture_time: Some(xmp.into()),
            title: LanguageTexts {
                shown: texts.title.first().cloned(),
                others: texts.title[1..].to_vec(),
            },
            description: LanguageTexts {
                shown: texts.description.first().cloned(),
                ..LanguageTexts::default()
            },
            copyright_notice: LanguageTexts {
                shown: texts.copyright_notice.first().cloned(),
                ..LanguageTexts::default()
            },
            headline: texts.headline.first().cloned(),
            city: texts.city.first().cloned(),
            country: texts.country.first().cloned(),
            location: texts.location.first().cloned(),
            keywords: texts.keywords.clone(),
            person_shown: texts.person_shown.clone(),
            creators: texts.creator.clone(),
            ..CatalogValues::default()
        };
        let item = Item {
            id: Arc::default(),
            root: IndexRoot {
                volume_key: "disk".into(),
                label: None,
                letter: 'E',
                path: "birds".into(),
            },
            work: Work::Root { full: false },
            counted: None,
        };
        let stamp = ListedImage {
            folder: "birds".into(),
            file_name: "osprey.arw".into(),
            size: 100,
            mtime_ns: 0,
            sidecar: None,
        };
        let path = Path::new(&stamp.file_name);
        let mut folder = ImageValues::new(&stamp.file_name);
        folder.set_exif(exif_values_with_capture(
            path,
            Some(&exif),
            CaptureTime::parse(xmp).as_ref(),
        ));
        folder.set_iptc(iptc_values(&texts));
        let catalog = rawstride_catalog::image_values(&image_record(
            &item,
            path,
            &stamp,
            Some(&exif),
            Some(values),
        ));

        let file_name = Value::Text(stamp.file_name.clone());
        for field in Field::ALL {
            let value = if field == Field::FileName {
                &file_name
            } else {
                folder.value(field).unwrap()
            };
            let mut cases = match value {
                Value::Text(value) if field == Field::FileType => vec![
                    (Condition::OneOf(vec![value.clone()]), true),
                    (Condition::OneOf(vec!["JPEG".into()]), false),
                ],
                Value::Text(value) => vec![(Condition::Is(value.clone()), true)],
                Value::List(values) => values
                    .iter()
                    .map(|value| (Condition::Is(value.clone()), true))
                    .collect(),
                Value::Number(value) => vec![
                    (Condition::Between(*value, *value), true),
                    (Condition::AtMost(*value / 2.0), false),
                ],
                Value::Date(value) => vec![
                    (Condition::Between(*value as f64, *value as f64), true),
                    (Condition::AtMost((*value - 1) as f64), false),
                ],
            };
            if matches!(value, Value::Text(_) | Value::List(_)) && field != Field::FileType {
                cases.push((Condition::Is("unmatched".into()), false));
            }
            for (condition, expected) in cases {
                let mut filter = Filter::default();
                filter.push(Row::new(field, condition).unwrap());
                assert_eq!(filter.matches(&folder), expected, "folder: {field:?}");
                assert_eq!(filter.matches(&catalog), expected, "catalog: {field:?}");
            }
        }
    }
}

// Keep the real catalog and filesystem in these tests. Only the metadata reads are faked.
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::catalog_volumes::relative_path;
    use crate::{NamePattern, dxo_photolab_profile};
    use rawstride_metadata::{LanguageTexts, Rating};
    use rawstride_thumbcache::Rgb8;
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

    fn rename_retrying(from: &Path, to: &Path) {
        let start = Instant::now();
        let mut tries = 0;
        loop {
            tries += 1;
            match fs::rename(from, to) {
                Ok(()) => return,
                Err(error) if start.elapsed() >= LIMIT => {
                    panic!("could not rename {from:?} to {to:?} after {tries} tries: {error:?}");
                }
                Err(_) => thread::sleep(WAIT),
            }
        }
    }

    fn values() -> CatalogValues {
        CatalogValues {
            rating: Rating {
                stars: Some(3),
                label: Some("Green".into()),
            },
            orientation: Some(6),
            xmp_capture_time: Some("2024:02:03 04:05:06".into()),
            preserved_name: None,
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
        starts: AtomicUsize,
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
        /// The last field: the catalog and the index are dropped before their folder is removed.
        _removed_last: TestFolder,
    }

    /// The fixture's folder, removed when this is dropped.
    struct TestFolder(PathBuf);

    impl Drop for TestFolder {
        fn drop(&mut self) {
            crate::import_worker::tests::remove_when_closed(&self.0);
        }
    }

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "rawstride-index-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Relaxed)
            ));
            // A killed test process leaves its folders behind; a later process with the same id
            // meets them. The per-process counter means only such a dead process's folder is here.
            match fs::remove_dir_all(&dir) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => panic!("could not remove the left folder {dir:?}: {error:?}"),
            }
            fs::create_dir(&dir).unwrap();
            let removed_last = TestFolder(dir.clone());
            let path = dir.join("catalog.sqlite");
            let mut catalog = CatalogShell::new(Some(path.clone()));
            catalog.turn_on();
            assert_eq!(catalog.state(), &CatalogState::Open);
            let fake = Arc::new(Fake {
                calls: Mutex::default(),
                starts: AtomicUsize::new(0),
                blocked: AtomicBool::new(false),
                active: AtomicUsize::new(0),
                peak: AtomicUsize::new(0),
                behavior: Mutex::new(Arc::new(|paths| Ok(answers(paths)))),
            });
            let reader = fake.clone();
            let mut index = CatalogIndex::new(
                Some(path),
                Arc::new(move || {
                    reader.starts.fetch_add(1, Relaxed);
                    Ok(Box::new(FakeReads(reader.clone())))
                }),
            );
            index.volume_check = Arc::new(|_| true);
            Self {
                dir,
                catalog,
                index,
                fake,
                _removed_last: removed_last,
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

        fn put_jpeg(root: &IndexRoot, name: &str, grey: u8) -> PathBuf {
            let path = Self::path(root, name);
            let image = Rgb8 {
                width: 16,
                height: 8,
                data: vec![grey; 16 * 8 * 3],
            };
            fs::write(&path, Encoder::new().unwrap().encode(&image, 90).unwrap()).unwrap();
            path
        }

        fn thumbnail(&self, root: &IndexRoot, name: &str) -> Option<Vec<u8>> {
            self.reader()
                .thumbnail(&root.volume_key, &root.path, name)
                .unwrap()
        }

        fn thumbnail_stamp(&self, root: &IndexRoot, name: &str) -> Option<(i64, i64, Option<u16>)> {
            self.reader()
                .thumbnail_stamps(&root.volume_key, &root.path)
                .unwrap()
                .get(&(root.path.clone(), name.into()))
                .copied()
        }

        fn scan_with_thumbnail_hook(&mut self, root: &IndexRoot, hook: Arc<AfterThumbnail>) {
            self.index.pause();
            self.index.start(vec![root.clone()], false);
            *lock(&self.index.run.as_ref().unwrap().shared.after_thumbnail) = Some(hook);
            self.index.resume();
        }

        fn written(&mut self, root: &IndexRoot, path: &Path) {
            self.index
                .add_written(root.clone(), vec![(root.path.clone(), path.to_owned())]);
        }

        fn reader(&self) -> Reader {
            Reader::open(self.catalog.path().unwrap()).unwrap()
        }

        fn begin_import(&mut self, number: i64) {
            self.catalog
                .write(vec![Change::BeginImport { number }])
                .unwrap();
            until(|| {
                assert!(self.catalog.poll().is_empty());
                !self.catalog.has_pending_writes()
            });
        }

        fn last_import(&self, root: &IndexRoot) -> Vec<(String, String)> {
            self.reader()
                .query(&rawstride_catalog::Query {
                    scope: rawstride_catalog::Scope::LastImport,
                    filter: &Default::default(),
                    rating: &Default::default(),
                    sort: rawstride_catalog::SortBy::Name,
                    descending: false,
                    connected: std::slice::from_ref(&root.volume_key),
                    limit: None,
                })
                .unwrap()
                .hits
                .into_iter()
                .map(|hit| (hit.folder, hit.file_name))
                .collect()
        }

        fn import(&mut self, root: &IndexRoot, files: Vec<PathBuf>, number: i64) {
            let files = files
                .into_iter()
                .map(|path| (root.path.clone(), path))
                .collect();
            self.index.add_files(root.clone(), files, number);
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
        }
    }

    fn touch(path: &Path) {
        let file = File::options().write(true).open(path).unwrap();
        let old = file.metadata().unwrap().modified().unwrap();
        file.set_modified(old + Duration::from_secs(5)).unwrap();
    }

    impl Fixture {
        fn register_root(&mut self, root: &IndexRoot) {
            self.catalog
                .write(vec![Change::AddRoot {
                    volume_key: root.volume_key.clone(),
                    label: root.label.clone(),
                    letter: Some(root.letter),
                    path: root.path.clone(),
                }])
                .unwrap();
            until(|| {
                assert!(self.catalog.poll().is_empty());
                !self.catalog.has_pending_writes()
            });
        }

        fn profiles(&self, root: &IndexRoot) -> Option<String> {
            self.reader()
                .root_profiles()
                .unwrap()
                .into_iter()
                .find(|(volume, path, _)| volume == &root.volume_key && path == &root.path)
                .unwrap()
                .2
        }

        fn links(&self, root: &IndexRoot, name: &str) -> Vec<EditorLink> {
            self.reader()
                .folder_links(&root.volume_key, &root.path)
                .unwrap()
                .into_iter()
                .find(|row| row.file_name == name)
                .map_or_else(Vec::new, |row| row.links)
        }

        fn unread_preserved(&self, root: &IndexRoot) -> Vec<(String, String)> {
            self.reader()
                .unread_preserved(&root.volume_key, &root.path)
                .unwrap()
        }

        fn seed_without_thumbnails(&mut self, root: &IndexRoot, files: &[(&str, bool, bool)]) {
            let item = Item {
                id: Arc::default(),
                root: root.clone(),
                work: Work::Root { full: false },
                counted: None,
            };
            let mut changes = Vec::new();
            for &(name, missing, unreadable) in files {
                let path = Self::path(root, name);
                let stamp = local_stamp(&path, &root.path).unwrap();
                let mut record = image_record(&item, &path, &stamp, None, Some(values()));
                record.unreadable = unreadable;
                changes.push(Change::Upsert(record));
                if missing {
                    changes.push(Change::SetMissing {
                        volume_key: root.volume_key.clone(),
                        folder: root.path.clone(),
                        file_name: name.into(),
                        missing,
                    });
                }
            }
            self.catalog.write(changes).unwrap();
            until(|| {
                assert!(self.catalog.poll().is_empty());
                !self.catalog.has_pending_writes()
            });
        }

        fn poll_fill(&mut self, notices: &mut Vec<IndexNotice>) {
            let writes = self.catalog.poll_with_reports();
            assert!(writes.errors.is_empty());
            for error in writes.thumbnail_errors {
                notices.extend(self.index.thumbnail_failed(error));
            }
            notices.extend(self.index.poll(&mut self.catalog));
        }

        fn finish_fill(&mut self, notices: &mut Vec<IndexNotice>) {
            until(|| {
                self.poll_fill(notices);
                !self.index.needs_poll() && !self.catalog.has_pending_writes()
            });
        }

        fn set_volume_check_after_fill(&mut self, check: Arc<VolumeCheck>) {
            // A live run still uses the volume check with which it was created.
            let mut notices = Vec::new();
            self.finish_fill(&mut notices);
            assert!(notices.is_empty());
            self.index.volume_check = check;
        }

        fn fill_hook(&mut self, roots: Vec<IndexRoot>, hook: Arc<AfterThumbnail>) {
            self.index.pause();
            self.index.start(roots, false);
            *lock(&self.index.run.as_ref().unwrap().shared.after_thumbnail) = Some(hook);
            self.index.resume();
        }

        fn hold_fill_count(
            &mut self,
            root: &IndexRoot,
        ) -> (Receiver<thread::ThreadId>, Arc<AtomicBool>) {
            let (started, events) = mpsc::channel();
            let released = Arc::new(AtomicBool::new(false));
            let release = released.clone();
            self.index.start(vec![root.clone()], false);
            *lock(&self.index.run.as_ref().unwrap().shared.before_fill_count) =
                Some(Arc::new(move || {
                    let _ = started.send(thread::current().id());
                    until(|| release.load(Relaxed));
                }));
            (events, released)
        }

        fn wait_for_fill_event<T>(
            &mut self,
            events: &Receiver<T>,
            notices: &mut Vec<IndexNotice>,
        ) -> T {
            let mut event = None;
            until(|| {
                self.poll_fill(notices);
                event = events.try_recv().ok();
                event.is_some()
            });
            event.unwrap()
        }
    }

    fn gate_thumbnail(path: PathBuf) -> (Arc<AfterThumbnail>, Receiver<PathBuf>, Arc<AtomicBool>) {
        let (made, making) = mpsc::channel();
        let released = Arc::new(AtomicBool::new(false));
        let release = released.clone();
        let hook = Arc::new(move |made_path: &Path| {
            let _ = made.send(made_path.to_owned());
            if made_path == path {
                until(|| release.load(Relaxed));
            }
        });
        (hook, making, released)
    }

    #[test]
    fn a_commit_with_new_images_is_reported_once() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "new.jpg");
        assert!(!fixture.index.take_images_committed());
        fixture.scan(&root, false);
        assert!(fixture.image(&root, "new.jpg").is_some());
        assert!(fixture.index.take_images_committed());
        assert!(!fixture.index.take_images_committed());
    }

    #[test]
    fn a_commit_of_records_in_flight_when_the_run_stops_is_reported() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "new.jpg");
        fixture.index.start(vec![root.clone()], false);
        // Poll until a batch of records is sent and its commit not yet collected.
        until(|| {
            fixture.poll();
            fixture
                .index
                .run
                .as_ref()
                .is_some_and(|run| run.writes.iter().any(|write| write.is_records))
        });
        fixture.index.stop();
        assert!(fixture.index.run.is_none());
        until(|| {
            assert_eq!(fixture.catalog.poll(), []);
            fixture.catalog.pending_writes() == 0
        });
        assert!(fixture.image(&root, "new.jpg").is_some());
        assert!(fixture.index.take_images_committed());
        assert!(!fixture.index.take_images_committed());
    }

    #[test]
    fn marks_and_links_are_reported_for_the_collections_numbers_and_not_as_images() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.register_root(&root);
        fixture.index.set_profiles(editor_programs());
        let image = Fixture::put(&root, "IMG_1.ARW");
        let away = fixture.dir.join("away.ARW");
        let mut scan = |what: &str, images: bool, numbers: bool| {
            fixture.scan(&root, false);
            let index = &mut fixture.index;
            assert_eq!(index.take_images_committed(), images, "{what}: images");
            assert_eq!(index.take_numbers_committed(), numbers, "{what}: numbers");
            assert!(!index.take_numbers_committed(), "{what}: reported once");
        };
        scan("a new image", true, true);
        scan("nothing new", false, false);
        fs::rename(&image, &away).unwrap();
        scan("marked Missing", false, true);
        fs::rename(&away, &image).unwrap();
        scan("found again", false, true);
        Fixture::put(&root, "IMG_1.ARW.dop");
        scan("an editor link", false, true);
        scan("nothing new again", false, false);
    }

    #[test]
    fn marks_in_flight_when_the_run_stops_are_reported_for_the_collections_numbers() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let image = Fixture::put(&root, "gone.jpg");
        fixture.scan(&root, false);
        assert!(fixture.index.take_images_committed());
        assert!(fixture.index.take_numbers_committed());
        fs::remove_file(image).unwrap();
        fixture.index.start(vec![root.clone()], false);
        // Poll until the batch of marks is sent and its commit not yet collected.
        until(|| {
            fixture.poll();
            fixture
                .index
                .run
                .as_ref()
                .is_some_and(|run| run.writes.iter().any(|write| write.is_marks))
        });
        fixture.index.stop();
        assert!(fixture.index.run.is_none());
        until(|| {
            assert_eq!(fixture.catalog.poll(), []);
            fixture.catalog.pending_writes() == 0
        });
        assert!(fixture.missing(&root, "gone.jpg"));
        assert!(!fixture.index.take_images_committed());
        assert!(fixture.index.take_numbers_committed());
        assert!(!fixture.index.take_numbers_committed());
    }

    #[test]
    fn a_thumbnail_only_commit_is_not_reported_for_the_collections_numbers() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "old.jpg", 80);
        fixture.seed_without_thumbnails(&root, &[("old.jpg", false, false)]);
        fixture.fill_hook(vec![root.clone()], Arc::new(|_| {}));
        let mut notices = Vec::new();
        fixture.finish_fill(&mut notices);
        assert!(
            fixture.thumbnail(&root, "old.jpg").is_some(),
            "the fill stored the thumbnail; notices: {notices:?}"
        );
        assert!(!fixture.index.take_numbers_committed());
    }

    #[test]
    fn a_thumbnail_only_commit_is_not_reported() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "old.jpg", 80);
        fixture.seed_without_thumbnails(&root, &[("old.jpg", false, false)]);
        fixture.fill_hook(vec![root.clone()], Arc::new(|_| {}));
        let mut notices = Vec::new();
        fixture.finish_fill(&mut notices);
        assert!(
            fixture.thumbnail(&root, "old.jpg").is_some(),
            "the fill stored the thumbnail; notices: {notices:?}"
        );
        assert!(fixture.fake.calls().is_empty(), "no image was read again");
        assert!(!fixture.index.take_images_committed());
    }

    #[test]
    fn unchanged_root_finishes_indexing_before_filling_its_thumbnail() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put_jpeg(&root, "old.jpg", 80);
        Fixture::put_jpeg(&root, "unreadable.jpg", 80);
        let missing = Fixture::put_jpeg(&root, "missing.jpg", 80);
        fixture.seed_without_thumbnails(
            &root,
            &[
                ("old.jpg", false, false),
                ("unreadable.jpg", false, true),
                ("missing.jpg", true, false),
            ],
        );
        fs::remove_file(missing).unwrap();
        let (hook, making, released) = gate_thumbnail(path.clone());
        fixture.fill_hook(vec![root.clone()], hook);
        let mut notices = Vec::new();
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), path);
        notices.extend(fixture.finish());
        assert_eq!(notices, [IndexNotice::Finished]);
        let progress = fixture.index.progress().unwrap();
        assert!(progress.thumbnails);
        assert_eq!((progress.done, progress.total), (0, 1));
        assert!(!fixture.index.running());
        assert!(!fixture.index.counting());
        assert!(fixture.thumbnail(&root, "old.jpg").is_none());
        released.store(true, Relaxed);
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished]);
        let jpeg = fixture.thumbnail(&root, "old.jpg").unwrap();
        assert_eq!(Decoder::new().unwrap().header(&jpeg).unwrap(), (8, 16));
        assert!(fixture.thumbnail_stamp(&root, "unreadable.jpg").is_none());
        assert!(fixture.thumbnail_stamp(&root, "missing.jpg").is_none());
        assert!(fixture.fake.calls().is_empty());
        assert_eq!(fixture.fake.starts.load(Relaxed), 1);
    }

    #[test]
    fn import_is_indexed_before_a_fill_continues_on_its_disk() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let first = Fixture::put_jpeg(&root, "first.jpg", 80);
        let second = Fixture::put_jpeg(&root, "second.jpg", 80);
        fixture.seed_without_thumbnails(
            &root,
            &[("first.jpg", false, false), ("second.jpg", false, false)],
        );
        let (hook, making, released) = gate_thumbnail(first.clone());
        fixture.fill_hook(vec![root.clone()], hook);
        let mut notices = Vec::new();
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), first);
        notices.extend(fixture.finish());
        let imported = Fixture::put_jpeg(&root, "import.jpg", 80);
        fixture.begin_import(1);
        fixture.import(&root, vec![imported.clone()], 1);
        released.store(true, Relaxed);
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), imported);
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), second);
        assert_eq!(fixture.fake.calls(), [vec![imported]]);
        assert!(fixture.image(&root, "import.jpg").is_some());
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished, IndexNotice::Finished]);
        assert!(fixture.thumbnail(&root, "second.jpg").is_some());
    }

    #[test]
    fn another_disks_change_check_gets_a_slot_between_fill_chunks() {
        let mut fixture = Fixture::new();
        let one = fixture.root("one", "one");
        let two = fixture.root("two", "two");
        let three = fixture.root("three", "three");
        let names: Vec<_> = (0..=READ_CHUNK).map(|i| format!("{i:02}.jpg")).collect();
        for root in [&one, &two] {
            for name in &names {
                Fixture::put_jpeg(root, name, 80);
            }
            let missing: Vec<_> = names
                .iter()
                .map(|name| (name.as_str(), false, false))
                .collect();
            fixture.seed_without_thumbnails(root, &missing);
        }
        let third_image = Fixture::put_jpeg(&three, "third.jpg", 80);
        let first_name = names.first().unwrap().clone();
        let last_name = names.last().unwrap();
        let chunk_end = last_name.clone();
        let released = Arc::new(AtomicBool::new(false));
        let release = released.clone();
        // The third root's check has started once it holds a slot, and it has held one if its
        // reader has been called for its image (it may have finished and left the slot since).
        let third_read = Arc::new(AtomicBool::new(false));
        let reading_third = third_read.clone();
        fixture.fake.set(move |paths| {
            if paths
                .iter()
                .any(|path| path.file_name().is_some_and(|name| name == "third.jpg"))
            {
                reading_third.store(true, Relaxed);
            }
            Ok(answers(paths))
        });
        let live = fixture.index.live.clone();
        let (events, received) = mpsc::channel();
        fixture.fill_hook(
            vec![one.clone(), two.clone()],
            Arc::new(move |path| {
                let name = path.file_name().unwrap();
                let third_started = lock(&live).contains("three") || third_read.load(Relaxed);
                if name == first_name.as_str() {
                    let _ = events.send((path.to_owned(), third_started));
                    until(|| release.load(Relaxed));
                } else if name == chunk_end.as_str() || name == "third.jpg" {
                    let _ = events.send((path.to_owned(), third_started));
                }
            }),
        );
        let mut notices = Vec::new();
        let (first, _) = fixture.wait_for_fill_event(&received, &mut notices);
        let (second, _) = fixture.wait_for_fill_event(&received, &mut notices);
        notices.extend(fixture.finish());
        assert_ne!(first, second);
        assert_eq!(lock(&fixture.index.live).len(), 2);
        fixture.index.enqueue(three, Work::Root { full: false });
        released.store(true, Relaxed);
        // Each fill disk gives up its slot after its first chunk while the third root waits, and
        // non-fill work is started first, so the third root holds a slot before the second chunks
        // run. Its thumbnail may still come after them: it needs a thread start, a folder walk
        // and a read first.
        let mut second_chunks = Vec::new();
        let mut third_made = false;
        while second_chunks.len() < 2 || !third_made {
            let (path, third_started) = fixture.wait_for_fill_event(&received, &mut notices);
            if path == third_image {
                third_made = true;
            } else {
                second_chunks.push((path, third_started));
            }
        }
        assert_eq!(second_chunks.len(), 2, "events: {second_chunks:?}");
        assert_ne!(second_chunks[0].0, second_chunks[1].0);
        // `enqueue` runs `start_disks` at once, so the third root waits in `waiting_disks` before
        // the release: neither second chunk can start before it holds a slot.
        for (path, third_started) in &second_chunks {
            assert!(
                *third_started,
                "{path:?}'s thumbnail came before the third root held a slot: {second_chunks:?}"
            );
        }
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished, IndexNotice::Finished]);
        for root in [one, two] {
            assert!(fixture.thumbnail(&root, last_name).is_some());
        }
    }

    #[test]
    fn pausing_fill_survives_a_written_read_and_resume_finishes() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let first = Fixture::put_jpeg(&root, "first.jpg", 80);
        let second = Fixture::put_jpeg(&root, "second.jpg", 80);
        let written = Fixture::put_jpeg(&root, "written.jpg", 80);
        fixture.seed_without_thumbnails(
            &root,
            &[
                ("first.jpg", false, false),
                ("second.jpg", false, false),
                ("written.jpg", false, false),
            ],
        );
        let (hook, making, released) = gate_thumbnail(first.clone());
        fixture.fill_hook(vec![root.clone()], hook);
        let mut notices = Vec::new();
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), first);
        fixture.index.pause();
        fixture.written(&root, &written);
        released.store(true, Relaxed);
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), written);
        until(|| {
            fixture.poll_fill(&mut notices);
            !fixture.index.running()
        });
        assert!(fixture.index.progress().unwrap().paused);
        assert!(fixture.thumbnail(&root, "second.jpg").is_none());
        assert!(making.try_recv().is_err());
        fixture.index.resume();
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), second);
        fixture.finish_fill(&mut notices);
        assert!(fixture.thumbnail(&root, "second.jpg").is_some());
    }

    #[test]
    fn update_catalog_replaces_a_live_fill_after_the_change_check() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let first = Fixture::put_jpeg(&root, "first.jpg", 80);
        let second = Fixture::put_jpeg(&root, "second.jpg", 80);
        fixture.seed_without_thumbnails(
            &root,
            &[("first.jpg", false, false), ("second.jpg", false, false)],
        );
        let (hook, making, released) = gate_thumbnail(first.clone());
        fixture.fill_hook(vec![root.clone()], hook);
        let mut notices = Vec::new();
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), first);
        notices.extend(fixture.finish());
        assert!(!fixture.index.running());
        assert!(!fixture.index.counting());
        fixture.index.start(vec![root.clone()], false);
        assert!(fixture.index.counting());
        assert!(!fixture.index.progress().unwrap().thumbnails);
        released.store(true, Relaxed);
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), first);
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), second);
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished, IndexNotice::Finished]);
        assert!(fixture.thumbnail(&root, "first.jpg").is_some());
        assert!(fixture.thumbnail(&root, "second.jpg").is_some());
    }

    #[test]
    fn checking_an_added_root_keeps_another_roots_fill() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let added = fixture.root("added", "one");
        let first = Fixture::put_jpeg(&root, "first.jpg", 80);
        let second = Fixture::put_jpeg(&root, "second.jpg", 80);
        let new = Fixture::put_jpeg(&added, "new.jpg", 80);
        fixture.seed_without_thumbnails(
            &root,
            &[("first.jpg", false, false), ("second.jpg", false, false)],
        );
        let (hook, making, released) = gate_thumbnail(first.clone());
        fixture.fill_hook(vec![root.clone()], hook);
        let mut notices = Vec::new();
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), first);
        notices.extend(fixture.finish());
        fixture.index.start(vec![added.clone()], false);
        released.store(true, Relaxed);
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), new);
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), second);
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished, IndexNotice::Finished]);
        assert!(fixture.thumbnail(&root, "first.jpg").is_some());
        assert!(fixture.thumbnail(&root, "second.jpg").is_some());
        assert!(fixture.thumbnail(&added, "new.jpg").is_some());
    }

    #[test]
    fn disconnected_roots_are_not_filled_and_a_removed_fill_disk_is_silent() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let disconnected = fixture.root("offline", "two");
        let first = Fixture::put_jpeg(&root, "first.jpg", 80);
        Fixture::put_jpeg(&disconnected, "offline.jpg", 80);
        fixture.seed_without_thumbnails(&root, &[("first.jpg", false, false)]);
        fixture.seed_without_thumbnails(&disconnected, &[("offline.jpg", false, false)]);
        let connected = Arc::new(AtomicBool::new(true));
        let online = connected.clone();
        fixture.index.volume_check =
            Arc::new(move |root| root.volume_key == "one" && online.load(Relaxed));
        let (hook, making, released) = gate_thumbnail(first.clone());
        fixture.fill_hook(vec![root.clone(), disconnected.clone()], hook);
        let mut notices = Vec::new();
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), first);
        connected.store(false, Relaxed);
        released.store(true, Relaxed);
        fixture.finish_fill(&mut notices);
        assert_eq!(
            notices,
            [
                IndexNotice::DiskGone {
                    root: disconnected.clone()
                },
                IndexNotice::Finished
            ]
        );
        assert!(
            fixture
                .thumbnail_stamp(&disconnected, "offline.jpg")
                .is_none()
        );
        assert!(fixture.thumbnail_stamp(&root, "first.jpg").is_none());
        connected.store(true, Relaxed);
        fixture.index.start(vec![root.clone()], false);
        fixture.finish_fill(&mut Vec::new());
        assert!(fixture.thumbnail(&root, "first.jpg").is_some());
    }

    #[test]
    fn fill_saves_none_possible_and_does_not_retry_it() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let text = Fixture::put(&root, "text.jpg");
        fixture.seed_without_thumbnails(&root, &[("text.jpg", false, false)]);
        let (made, making) = mpsc::channel();
        fixture.fill_hook(
            vec![root.clone()],
            Arc::new(move |path| {
                let _ = made.send(path.to_owned());
            }),
        );
        fixture.finish_fill(&mut Vec::new());
        assert_eq!(making.try_recv().unwrap(), text);
        assert!(fixture.thumbnail_stamp(&root, "text.jpg").is_some());
        assert!(fixture.thumbnail(&root, "text.jpg").is_none());
        let (made, making) = mpsc::channel();
        fixture.fill_hook(
            vec![root],
            Arc::new(move |path| {
                let _ = made.send(path.to_owned());
            }),
        );
        fixture.finish_fill(&mut Vec::new());
        assert!(making.try_recv().is_err());
    }

    #[test]
    fn refused_fill_batch_reports_one_failure_and_indexing_continues() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let first = Fixture::put_jpeg(&root, "first.jpg", 80);
        fixture.seed_without_thumbnails(&root, &[("first.jpg", false, false)]);
        let (hook, making, released) = gate_thumbnail(first.clone());
        fixture.fill_hook(vec![root.clone()], hook);
        let mut notices = Vec::new();
        assert_eq!(fixture.wait_for_fill_event(&making, &mut notices), first);
        let cache = rawstride_catalog::thumbnails_path(fixture.catalog.path().unwrap());
        assert!(fixture.catalog.turn_off().is_empty());
        fs::remove_file(&cache).unwrap();
        fs::create_dir(&cache).unwrap();
        fixture.catalog.turn_on();
        assert_eq!(fixture.catalog.state(), &CatalogState::Open);
        released.store(true, Relaxed);
        fixture.finish_fill(&mut notices);
        assert!(matches!(
            notices.as_slice(),
            [
                IndexNotice::Finished,
                IndexNotice::ThumbnailsFailed {
                    error: CatalogError::Thumbnails(_)
                }
            ]
        ));
        assert_eq!(fixture.reader().image_count().unwrap(), 1);
        fixture.begin_import(1);
        let imported = Fixture::put_jpeg(&root, "import.jpg", 80);
        fixture.import(&root, vec![imported], 1);
        fixture.finish_fill(&mut notices);
        assert!(matches!(
            notices.as_slice(),
            [
                IndexNotice::Finished,
                IndexNotice::ThumbnailsFailed { .. },
                IndexNotice::Finished
            ]
        ));
        assert_eq!(fixture.reader().image_count().unwrap(), 2);
    }

    #[test]
    fn a_held_fill_count_keeps_polling_without_showing_progress() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "first.jpg", 80);
        fixture.seed_without_thumbnails(&root, &[("first.jpg", false, false)]);
        let (events, released) = fixture.hold_fill_count(&root);
        let mut notices = Vec::new();
        let worker = fixture.wait_for_fill_event(&events, &mut notices);
        assert_ne!(worker, thread::current().id());
        until(|| {
            fixture.poll_fill(&mut notices);
            !fixture.index.running()
        });
        assert!(!fixture.index.counting());
        assert!(fixture.index.progress().is_none());
        assert!(fixture.index.needs_poll());
        fixture
            .index
            .run
            .as_ref()
            .unwrap()
            .shared
            .fill_paused
            .store(true, Relaxed);
        for _ in 0..3 {
            fixture.poll_fill(&mut notices);
            assert!(!fixture.index.running());
            assert!(!fixture.index.counting());
            assert!(fixture.index.progress().is_none());
            assert!(fixture.index.needs_poll());
        }
        assert_eq!(notices, [IndexNotice::Finished]);
        assert!(fixture.thumbnail_stamp(&root, "first.jpg").is_none());
        fixture.index.resume();
        released.store(true, Relaxed);
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished]);
        assert!(fixture.thumbnail(&root, "first.jpg").is_some());
        assert!(!fixture.index.needs_poll());
    }

    #[test]
    fn forgetting_a_root_during_its_fill_count_is_silent() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "first.jpg", 80);
        fixture.seed_without_thumbnails(&root, &[("first.jpg", false, false)]);
        let (events, released) = fixture.hold_fill_count(&root);
        let mut notices = Vec::new();
        fixture.wait_for_fill_event(&events, &mut notices);
        notices.extend(fixture.finish());
        assert_eq!(notices, [IndexNotice::Finished]);
        fixture.index.forget_root(&root.volume_key, &root.path);
        released.store(true, Relaxed);
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished]);
        assert!(fixture.thumbnail_stamp(&root, "first.jpg").is_none());
    }

    #[test]
    fn restarting_a_root_during_its_count_makes_each_thumbnail_once() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let first = Fixture::put_jpeg(&root, "first.jpg", 80);
        let second = Fixture::put_jpeg(&root, "second.jpg", 80);
        fixture.seed_without_thumbnails(
            &root,
            &[("first.jpg", false, false), ("second.jpg", false, false)],
        );
        let (events, released) = fixture.hold_fill_count(&root);
        let mut notices = Vec::new();
        fixture.wait_for_fill_event(&events, &mut notices);
        notices.extend(fixture.finish());
        let (made, making) = mpsc::channel();
        *lock(&fixture.index.run.as_ref().unwrap().shared.after_thumbnail) =
            Some(Arc::new(move |path| {
                let _ = made.send(path.to_owned());
            }));
        fixture.index.start(vec![root.clone()], false);
        released.store(true, Relaxed);
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished, IndexNotice::Finished]);
        let mut made: Vec<_> = making.try_iter().collect();
        made.sort();
        assert_eq!(made, [first, second]);
        assert!(fixture.thumbnail(&root, "first.jpg").is_some());
        assert!(fixture.thumbnail(&root, "second.jpg").is_some());
        assert_eq!(events.try_iter().count(), 1);
    }

    #[test]
    fn a_stale_fill_count_error_does_not_stop_a_new_fill() {
        for forget in [false, true] {
            let mut fixture = Fixture::new();
            let old = fixture.root("old", "one");
            let new = if forget {
                fixture.root("new", "one")
            } else {
                old.clone()
            };
            Fixture::put_jpeg(&new, "first.jpg", 80);
            fixture.seed_without_thumbnails(&new, &[("first.jpg", false, false)]);
            let (events, released) = fixture.hold_fill_count(&old);
            let mut notices = Vec::new();
            fixture.wait_for_fill_event(&events, &mut notices);
            notices.extend(fixture.finish());

            let run = fixture.index.run.as_mut().unwrap();
            let id = run.items[&(old.volume_key.clone(), old.path.clone())]
                .iter()
                .find_map(Weak::upgrade)
                .unwrap();
            let (send, receive) = mpsc::channel();
            run.fill_count = Some(receive);
            send.send(vec![(
                id,
                old.clone(),
                Err(CatalogError::Thumbnails("old count failed".into())),
            )])
            .unwrap();
            if forget {
                fixture.index.forget_root(&old.volume_key, &old.path);
            }
            fixture.index.start(vec![new.clone()], false);
            released.store(true, Relaxed);
            fixture.finish_fill(&mut notices);
            assert_eq!(notices, [IndexNotice::Finished, IndexNotice::Finished]);
            assert!(fixture.thumbnail(&new, "first.jpg").is_some());
        }
    }

    #[test]
    fn a_disk_removed_during_its_fill_count_is_silent() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "first.jpg", 80);
        fixture.seed_without_thumbnails(&root, &[("first.jpg", false, false)]);
        let connected = Arc::new(AtomicBool::new(true));
        let online = connected.clone();
        fixture.index.volume_check = Arc::new(move |_| online.load(Relaxed));
        let (events, released) = fixture.hold_fill_count(&root);
        let mut notices = Vec::new();
        fixture.wait_for_fill_event(&events, &mut notices);
        notices.extend(fixture.finish());
        connected.store(false, Relaxed);
        released.store(true, Relaxed);
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished]);
        assert!(fixture.thumbnail_stamp(&root, "first.jpg").is_none());
    }

    #[test]
    fn roots_ready_during_a_count_are_counted_together_next() {
        let mut fixture = Fixture::new();
        let empty = fixture.root("empty", "one");
        let first = fixture.root("first", "one");
        let second = fixture.root("second", "one");
        for root in [&first, &second] {
            Fixture::put_jpeg(root, "first.jpg", 80);
            fixture.seed_without_thumbnails(root, &[("first.jpg", false, false)]);
        }
        let (events, released) = fixture.hold_fill_count(&empty);
        let mut notices = Vec::new();
        fixture.wait_for_fill_event(&events, &mut notices);
        notices.extend(fixture.finish());
        fixture
            .index
            .start(vec![first.clone(), second.clone()], false);
        notices.extend(fixture.finish());
        assert_eq!(notices, [IndexNotice::Finished, IndexNotice::Finished]);
        assert!(fixture.index.progress().is_none());
        assert!(events.try_recv().is_err());
        released.store(true, Relaxed);
        until(|| {
            fixture.poll_fill(&mut notices);
            if let Some(progress) = fixture.index.progress() {
                assert!(progress.thumbnails);
                assert_eq!(progress.total, 2);
                return true;
            }
            false
        });
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished, IndexNotice::Finished]);
        assert_eq!(events.try_iter().count(), 1);
        for root in [&first, &second] {
            assert!(fixture.thumbnail(root, "first.jpg").is_some());
        }
    }

    #[test]
    fn stopping_during_a_fill_count_leaves_the_next_run_free_to_fill() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "first.jpg", 80);
        fixture.seed_without_thumbnails(&root, &[("first.jpg", false, false)]);
        let (events, released) = fixture.hold_fill_count(&root);
        let mut notices = Vec::new();
        fixture.wait_for_fill_event(&events, &mut notices);
        notices.extend(fixture.finish());
        fixture.index.stop();
        assert!(!fixture.index.needs_poll());
        assert!(fixture.thumbnail_stamp(&root, "first.jpg").is_none());
        released.store(true, Relaxed);
        fixture.index.start(vec![root.clone()], false);
        fixture.finish_fill(&mut notices);
        assert_eq!(notices, [IndexNotice::Finished, IndexNotice::Finished]);
        assert!(fixture.thumbnail(&root, "first.jpg").is_some());
    }

    #[test]
    fn a_failed_fill_count_reports_one_failure_and_ends_the_run() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "first.jpg", 80);
        fixture.seed_without_thumbnails(&root, &[("first.jpg", false, false)]);
        let (events, released) = fixture.hold_fill_count(&root);
        let mut notices = Vec::new();
        fixture.wait_for_fill_event(&events, &mut notices);
        notices.extend(fixture.finish());
        let cache = rawstride_catalog::thumbnails_path(fixture.catalog.path().unwrap());
        assert!(fixture.catalog.turn_off().is_empty());
        fs::remove_file(&cache).unwrap();
        fs::create_dir(&cache).unwrap();
        fixture.catalog.turn_on();
        assert_eq!(fixture.catalog.state(), &CatalogState::Open);
        released.store(true, Relaxed);
        fixture.finish_fill(&mut notices);
        assert!(matches!(
            notices.as_slice(),
            [
                IndexNotice::Finished,
                IndexNotice::ThumbnailsFailed {
                    error: CatalogError::Thumbnails(_)
                }
            ]
        ));
        assert!(!fixture.index.needs_poll());
    }

    #[test]
    fn a_zero_fill_count_ends_without_thumbnail_progress() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "first.jpg", 80);
        fixture.scan(&root, false);
        fixture.finish_fill(&mut Vec::new());
        assert!(fixture.thumbnail(&root, "first.jpg").is_some());
        fixture.index.start(vec![root], false);
        let mut notices = Vec::new();
        until(|| {
            fixture.poll_fill(&mut notices);
            assert!(
                fixture
                    .index
                    .progress()
                    .is_none_or(|progress| !progress.thumbnails)
            );
            fixture.index.run.is_none()
        });
        assert_eq!(notices, [IndexNotice::Finished]);
    }

    #[test]
    fn first_index_stores_thumbnails_only_for_readable_images() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "first.jpg", 60);
        Fixture::put_jpeg(&root, "second.jpg", 120);
        let unreadable = Fixture::put_jpeg(&root, "unreadable.jpg", 180);
        fixture.fake.set(move |paths| {
            let mut reads = answers(paths);
            for (path, result) in &mut reads {
                if *path == unreadable {
                    *result = Err("Unreadable in the metadata tool".into());
                }
            }
            Ok(reads)
        });

        assert!(matches!(
            fixture.scan(&root, false).as_slice(),
            [IndexNotice::Unreadable { paths }, IndexNotice::Finished]
                if paths == &[Fixture::path(&root, "unreadable.jpg")]
        ));
        for name in ["first.jpg", "second.jpg"] {
            let record = fixture.image(&root, name).unwrap();
            assert_eq!(
                fixture.thumbnail_stamp(&root, name),
                Some((record.size, record.mtime_ns, record.orientation))
            );
            let jpeg = fixture.thumbnail(&root, name).unwrap();
            let dimensions = Decoder::new().unwrap().header(&jpeg).unwrap();
            assert_eq!(dimensions, (8, 16));
        }
        assert!(fixture.image(&root, "unreadable.jpg").unwrap().unreadable);
        assert_eq!(fixture.thumbnail_stamp(&root, "unreadable.jpg"), None);
        assert_eq!(fixture.index.upsert_batches, [3]);
    }

    #[test]
    fn imported_image_gets_a_thumbnail() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put_jpeg(&root, "import.jpg", 80);
        fixture.begin_import(1);
        fixture.import(&root, vec![path], 1);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.thumbnail(&root, "import.jpg").is_some());
        assert_eq!(
            fixture.last_import(&root),
            [(root.path, "import.jpg".into())]
        );
    }

    #[test]
    fn unchanged_check_and_written_read_keep_the_existing_thumbnail() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put_jpeg(&root, "unchanged.jpg", 60);
        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        fixture.fake.calls();
        let record = fixture.image(&root, "unchanged.jpg").unwrap();
        // A distinguishable stored value detects an overwrite even if encoding is deterministic.
        let jpeg = Some(vec![1, 2, 3]);
        fixture
            .catalog
            .write(vec![Change::SetThumbnail {
                volume_key: record.volume_key,
                folder: record.folder,
                file_name: record.file_name,
                size: record.size,
                mtime: record.mtime_ns,
                orientation: record.orientation,
                jpeg: jpeg.clone(),
            }])
            .unwrap();
        fixture.finish();

        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        assert!(fixture.fake.calls().is_empty());
        assert_eq!(fixture.thumbnail(&root, "unchanged.jpg"), jpeg);
        fixture.written(&root, &path);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![path]]);
        assert_eq!(fixture.thumbnail(&root, "unchanged.jpg"), jpeg);
    }

    #[test]
    fn changed_file_gets_a_new_thumbnail_in_a_folder_check() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put_jpeg(&root, "changed.jpg", 60);
        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        let before = fixture.thumbnail_stamp(&root, "changed.jpg").unwrap();
        let jpeg = fixture.thumbnail(&root, "changed.jpg").unwrap();

        Fixture::put_jpeg(&root, "changed.jpg", 180);
        touch(&path);
        fixture.index.check_folder(root.clone(), root.path.clone());
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        let after = fixture.thumbnail_stamp(&root, "changed.jpg").unwrap();
        assert_ne!(before.1, after.1);
        assert_ne!(fixture.thumbnail(&root, "changed.jpg").unwrap(), jpeg);
    }

    #[test]
    fn written_orientation_change_gets_a_new_thumbnail() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put_jpeg(&root, "rotated.jpg", 60);
        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        let (size, mtime, orientation) = fixture.thumbnail_stamp(&root, "rotated.jpg").unwrap();
        assert_eq!(orientation, Some(6));
        let jpeg = fixture.thumbnail(&root, "rotated.jpg").unwrap();

        fixture.fake.set(|paths| {
            let mut reads = answers(paths);
            for (_, result) in &mut reads {
                result.as_mut().unwrap().orientation = Some(1);
            }
            Ok(reads)
        });
        fixture.written(&root, &path);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(
            fixture.thumbnail_stamp(&root, "rotated.jpg"),
            Some((size, mtime, Some(1)))
        );
        let rotated = fixture.thumbnail(&root, "rotated.jpg").unwrap();
        assert_ne!(rotated, jpeg);
        let dimensions = Decoder::new().unwrap().header(&rotated).unwrap();
        assert_eq!(dimensions, (16, 8));
    }

    #[test]
    fn undecodable_preview_keeps_a_stamp_without_a_jpeg() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "text.jpg");
        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        let record = fixture.image(&root, "text.jpg").unwrap();
        assert_eq!(
            fixture.thumbnail_stamp(&root, "text.jpg"),
            Some((record.size, record.mtime_ns, record.orientation))
        );
        assert_eq!(fixture.thumbnail(&root, "text.jpg"), None);
    }

    #[test]
    fn thumbnail_result_is_stored_only_for_an_unchanged_stamp() {
        for (result, expected) in [
            (Ok(vec![1]), Some(vec![1])),
            (Err(ThumbError::NoPreview), None),
            (Err(ThumbError::Unreadable("read failed".into())), None),
        ] {
            assert_eq!(stored_thumbnail(result.clone(), true), Some(expected));
            assert_eq!(stored_thumbnail(result, false), None);
        }
    }

    #[test]
    fn file_deleted_by_the_metadata_read_has_no_thumbnail() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put_jpeg(&root, "deleted.jpg", 60);
        fixture.fake.set(move |paths| {
            fs::remove_file(&path).unwrap();
            Ok(answers(paths))
        });
        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        assert!(fixture.image(&root, "deleted.jpg").is_none());
        assert_eq!(fixture.thumbnail_stamp(&root, "deleted.jpg"), None);
    }

    #[test]
    fn refused_thumbnail_batch_leaves_image_rows_and_no_catalog_write_error() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "first.jpg", 60);
        Fixture::put_jpeg(&root, "second.jpg", 120);
        let (started, making) = mpsc::channel();
        let released = Arc::new(AtomicBool::new(false));
        let release = released.clone();
        fixture.scan_with_thumbnail_hook(
            &root,
            Arc::new(move |_| {
                if !release.load(Relaxed) {
                    started.send(()).unwrap();
                    until(|| release.load(Relaxed));
                }
            }),
        );
        making.recv_timeout(LIMIT).unwrap();
        // The disk has read the stamps. Reopen with an unavailable cache before submitting writes.
        let cache = rawstride_catalog::thumbnails_path(fixture.catalog.path().unwrap());
        assert!(fixture.catalog.turn_off().is_empty());
        fs::remove_file(&cache).unwrap();
        fs::create_dir(&cache).unwrap();
        fixture.catalog.turn_on();
        assert_eq!(fixture.catalog.state(), &CatalogState::Open);
        released.store(true, Relaxed);

        let mut thumbnail_errors = Vec::new();
        let mut notices = Vec::new();
        until(|| {
            let poll = fixture.catalog.poll_with_reports();
            assert!(poll.errors.is_empty());
            if !poll.thumbnail_errors.is_empty() {
                assert!(fixture.index.running());
                thumbnail_errors.extend(poll.thumbnail_errors);
            }
            notices.extend(fixture.index.poll(&mut fixture.catalog));
            !fixture.index.running() && !fixture.catalog.has_pending_writes()
        });
        assert!(matches!(
            thumbnail_errors.as_slice(),
            [CatalogError::Thumbnails(_)]
        ));
        assert_eq!(notices, [IndexNotice::Finished]);
        assert_eq!(fixture.reader().image_count().unwrap(), 2);
        assert_eq!(fixture.index.upsert_batches, [2]);
    }

    #[test]
    fn pausing_during_a_thumbnail_holds_the_next_one_until_resume() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put_jpeg(&root, "first.jpg", 60);
        Fixture::put_jpeg(&root, "second.jpg", 120);
        let (made, making) = mpsc::channel();
        let released = Arc::new(AtomicBool::new(false));
        let release = released.clone();
        fixture.scan_with_thumbnail_hook(
            &root,
            Arc::new(move |path| {
                made.send(path.to_owned()).unwrap();
                until(|| release.load(Relaxed));
            }),
        );
        assert_eq!(
            making.recv_timeout(LIMIT).unwrap(),
            Fixture::path(&root, "first.jpg")
        );
        fixture.index.pause();
        assert!(fixture.index.paused());
        released.store(true, Relaxed);
        assert_eq!(
            making.recv_timeout(10 * WAIT),
            Err(mpsc::RecvTimeoutError::Timeout)
        );

        fixture.index.resume();
        assert_eq!(
            making.recv_timeout(LIMIT).unwrap(),
            Fixture::path(&root, "second.jpg")
        );
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.thumbnail(&root, "first.jpg").is_some());
        assert!(fixture.thumbnail(&root, "second.jpg").is_some());
    }

    fn rename_case(path: &Path, name: &str) -> PathBuf {
        let renamed = path.with_file_name(name);
        let intermediate = path.with_file_name("case-rename-tmp");
        fs::rename(path, &intermediate).unwrap();
        fs::rename(intermediate, &renamed).unwrap();
        renamed
    }

    fn missing_image_change(root: &IndexRoot, name: &str) -> Option<Change> {
        Some(Change::SetMissing {
            volume_key: root.volume_key.clone(),
            folder: root.path.clone(),
            file_name: name.into(),
            missing: true,
        })
    }

    #[test]
    fn missing_change_finds_an_image_deleted_after_indexing() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "image.jpg");
        fixture.scan(&root, false);
        assert!(fixture.image(&root, "image.jpg").is_some());
        fs::remove_file(path).unwrap();
        assert_eq!(
            missing_change(&root, &root.path, "image.jpg", |_| true),
            missing_image_change(&root, "image.jpg")
        );
    }

    #[test]
    fn missing_change_leaves_an_existing_image_alone() {
        let fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "image.jpg");
        assert_eq!(
            missing_change(&root, &root.path, "image.jpg", |_| true),
            None
        );
    }

    #[test]
    fn missing_change_uses_the_stored_file_name_case() {
        let fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "image.jpg");
        assert!(rename_case(&path, "IMAGE.jpg").is_file());
        assert_eq!(
            missing_change(&root, &root.path, "image.jpg", |_| true),
            missing_image_change(&root, "image.jpg")
        );
    }

    #[test]
    fn missing_change_finds_an_image_in_a_deleted_folder() {
        let fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "image.jpg");
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
        assert_eq!(
            missing_change(&root, &root.path, "image.jpg", |_| true),
            missing_image_change(&root, "image.jpg")
        );
    }

    #[test]
    fn missing_change_leaves_a_missing_image_on_a_disconnected_volume_alone() {
        let fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "image.jpg");
        fs::remove_file(path).unwrap();
        assert_eq!(
            missing_change(&root, &root.path, "image.jpg", |_| false),
            None
        );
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
    fn index_reads_only_local_folders() {
        let fixture = Fixture::new();
        let target = fixture.dir.join("target");
        fs::create_dir_all(target.join("child")).unwrap();
        let link = fixture.dir.join("junction");
        let _junction = Junction::new(link.clone(), &target);

        assert!(index_reads_folder(&target));
        assert!(!index_reads_folder(&fixture.dir.join("missing")));
        assert!(!index_reads_folder(&link));
        assert!(!index_reads_folder(&link.join("child")));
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
            1,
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
            1,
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
            assert_eq!(image.orientation, expected.orientation);
            assert_eq!(image.xmp_capture_time, expected.xmp_capture_time);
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

    fn editor_programs() -> Vec<ExternalProgram> {
        vec![
            ExternalProgram {
                name: "DxO PhotoLab".into(),
                path: PathBuf::new(),
                profile: dxo_photolab_profile(),
            },
            ExternalProgram {
                name: "Second editor".into(),
                path: PathBuf::new(),
                profile: crate::EditorProfile {
                    export: Some(NamePattern::parse(r"Exports\{base}_DxO.jpg").unwrap()),
                    ..Default::default()
                },
            },
        ]
    }

    fn put_export(root: &IndexRoot, name: &str) -> PathBuf {
        fs::create_dir(Fixture::path(root, "Exports")).unwrap();
        Fixture::put(root, &format!(r"Exports\{name}"))
    }

    #[test]
    fn first_check_counts_edit_files_and_exports_and_stores_preserved_names() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.register_root(&root);
        let programs = editor_programs();
        fixture.index.set_profiles(programs.clone());
        Fixture::put(&root, "IMG_1.ARW");
        let edit = Fixture::put(&root, "IMG_1.ARW.dop");
        let export = Fixture::put(&root, "IMG_1_DxO.jpg");
        Fixture::put(&root, "IMG_2.ARW");
        Fixture::put(&root, "IMG_3.ARW");
        put_export(&root, "IMG_3_DxO.jpg");
        fixture.fake.set(move |paths| {
            let mut reads = answers(paths);
            for (path, result) in &mut reads {
                if *path == export {
                    *result = Ok(CatalogValues {
                        preserved_name: Some("IMG_1.ARW".into()),
                        ..values()
                    });
                }
            }
            Ok(reads)
        });
        let saw_value = Arc::new(AtomicBool::new(false));
        let observed = saw_value.clone();
        fixture.index.before_write = Some(Box::new(move |changes| {
            if changes.windows(2).any(|pair| matches!(pair, [Change::Upsert(image),
                Change::SetPreservedName { file_name, name, .. }]
                if image.file_name == "IMG_1_DxO.jpg" && file_name == &image.file_name && name == "IMG_1.ARW")) {
                observed.store(true, Relaxed);
            }
        }));

        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        let links = fixture.links(&root, "IMG_1.ARW");
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].edit_file.as_deref(), Some("IMG_1.ARW.dop"));
        let mtime = edit.metadata().unwrap().modified().unwrap();
        assert_eq!(
            links[0].edit_mtime_ns,
            Some(crate::catalog_scan::time_ns(mtime))
        );
        assert_eq!(links[0].export_file.as_deref(), Some("IMG_1_DxO.jpg"));
        assert!(fixture.links(&root, "IMG_2.ARW").is_empty());
        let links = fixture.links(&root, "IMG_3.ARW");
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].position, 1);
        assert_eq!(
            links[0].export_file.as_deref(),
            Some(r"Exports\IMG_3_DxO.jpg")
        );
        assert!(fixture.unread_preserved(&root).is_empty());
        assert!(saw_value.load(Relaxed));
        assert_eq!(fixture.profiles(&root), Some(profile_signature(&programs)));
    }

    #[test]
    fn change_checks_keep_up_with_edit_mtimes_and_removed_files_without_reads() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.index.set_profiles(editor_programs());
        Fixture::put(&root, "IMG_1.ARW");
        let edit = Fixture::put(&root, "IMG_1.ARW.dop");
        let export = Fixture::put(&root, "IMG_1_DxO.jpg");
        fixture.scan(&root, false);
        fixture.fake.calls();
        let mut expected = fixture.links(&root, "IMG_1.ARW");

        touch(&edit);
        fixture.scan(&root, false);
        let mtime = edit.metadata().unwrap().modified().unwrap();
        let mtime = crate::catalog_scan::time_ns(mtime);
        assert_ne!(expected[0].edit_mtime_ns, Some(mtime));
        expected[0].edit_mtime_ns = Some(mtime);
        assert_eq!(fixture.links(&root, "IMG_1.ARW"), expected);

        fs::remove_file(export).unwrap();
        fixture.scan(&root, false);
        expected[0].export_file = None;
        expected[0].export_mtime_ns = None;
        assert_eq!(fixture.links(&root, "IMG_1.ARW"), expected);
        assert!(fixture.missing(&root, "IMG_1_DxO.jpg"));

        fs::remove_file(edit).unwrap();
        fixture.scan(&root, false);
        assert!(fixture.links(&root, "IMG_1.ARW").is_empty());
        assert!(fixture.fake.calls().is_empty());
    }

    #[test]
    fn changed_and_removed_profiles_recount_links_without_reads() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.register_root(&root);
        let mut programs = editor_programs();
        fixture.index.set_profiles(programs.clone());
        Fixture::put(&root, "IMG_1.ARW");
        Fixture::put(&root, "IMG_1.ARW.dop");
        Fixture::put(&root, "IMG_1_DxO.jpg");
        Fixture::put(&root, "IMG_3.ARW");
        put_export(&root, "IMG_3_DxO.jpg");
        fixture.scan(&root, false);
        fixture.fake.calls();
        let third = fixture.links(&root, "IMG_3.ARW");

        programs[0].profile.export = Some(NamePattern::parse("{base}.jpg").unwrap());
        fixture.index.set_profiles(programs.clone());
        fixture.scan(&root, false);
        let links = fixture.links(&root, "IMG_1.ARW");
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].edit_file.as_deref(), Some("IMG_1.ARW.dop"));
        assert_eq!(links[0].export_file, None);
        assert_eq!(fixture.links(&root, "IMG_3.ARW"), third);
        assert_eq!(fixture.profiles(&root), Some(profile_signature(&programs)));
        assert!(fixture.fake.calls().is_empty());

        programs[0].profile = dxo_photolab_profile();
        fixture.index.set_profiles(programs.clone());
        fixture.block();
        fixture.index.start(vec![root.clone()], true);
        fixture.wait_for_reads(1);
        fixture.index.set_profiles(Vec::new());
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls().concat().len(), 4);
        let links = fixture.links(&root, "IMG_1.ARW");
        assert_eq!(links[0].export_file.as_deref(), Some("IMG_1_DxO.jpg"));
        assert_eq!(fixture.profiles(&root), Some(profile_signature(&programs)));

        fixture.scan(&root, false);
        assert!(
            fixture
                .reader()
                .links(&root.volume_key, &root.path)
                .unwrap()
                .is_empty()
        );
        assert_eq!(fixture.profiles(&root).as_deref(), Some(""));
        assert!(fixture.fake.calls().is_empty());
    }

    #[test]
    fn rereads_only_linked_legacy_exports_with_unknown_preserved_names() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.index.set_profiles(editor_programs());
        Fixture::put(&root, "IMG_1.ARW");
        let old_export = Fixture::put(&root, "IMG_1_DxO.jpg");
        Fixture::put(&root, "IMG_2.ARW");
        let unreadable = Fixture::put(&root, "IMG_2_DxO.jpg");
        fixture.seed_without_thumbnails(
            &root,
            &[
                ("IMG_1.ARW", false, false),
                ("IMG_1_DxO.jpg", false, false),
                ("IMG_2.ARW", false, false),
                ("IMG_2_DxO.jpg", false, true),
            ],
        );
        fixture.scan(&root, false);
        assert_eq!(fixture.fake.calls(), [vec![old_export]]);
        fixture.scan(&root, false);
        assert!(fixture.fake.calls().is_empty());
        assert!(fixture.image(&root, "IMG_2_DxO.jpg").unwrap().unreadable);
        assert_eq!(
            fixture.unread_preserved(&root),
            [
                (root.path.clone(), "IMG_1.ARW".into()),
                (root.path.clone(), "IMG_2.ARW".into()),
            ]
        );

        touch(&unreadable);
        fixture.scan(&root, false);
        assert_eq!(fixture.fake.calls(), [vec![unreadable]]);
        assert!(!fixture.image(&root, "IMG_2_DxO.jpg").unwrap().unreadable);
    }

    #[test]
    fn drops_the_preserved_name_when_an_export_changes_during_its_read() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.index.set_profiles(editor_programs());
        Fixture::put(&root, "IMG_1.ARW");
        let export = Fixture::put(&root, "IMG_1_DxO.jpg");
        let changed = export.clone();
        fixture.fake.set(move |paths| {
            if paths.contains(&changed) {
                touch(&changed);
            }
            Ok(paths
                .iter()
                .map(|path| {
                    (
                        path.clone(),
                        Ok(CatalogValues {
                            preserved_name: (*path == changed).then(|| "IMG_1.ARW".into()),
                            ..values()
                        }),
                    )
                })
                .collect())
        });
        fixture.index.before_write = Some(Box::new(|changes| {
            assert!(!changes.iter().any(|change| matches!(change,
                Change::SetPreservedName { file_name, .. } if file_name == "IMG_1_DxO.jpg")));
        }));
        fixture.scan(&root, false);
        assert!(fixture.image(&root, "IMG_1_DxO.jpg").is_none());

        fixture.index.before_write = None;
        fixture.fake.set(|paths| Ok(answers(paths)));
        fixture.fake.calls();
        fixture.scan(&root, false);
        assert_eq!(fixture.fake.calls(), [vec![export]]);
        assert!(fixture.image(&root, "IMG_1_DxO.jpg").is_some());
        assert!(fixture.unread_preserved(&root).is_empty());
    }

    #[test]
    fn watcher_counts_open_folder_links_including_exports_in_a_subfolder() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.register_root(&root);
        let mut programs = editor_programs();
        fixture.index.set_profiles(programs.clone());
        Fixture::put(&root, "IMG_1.ARW");
        Fixture::put(&root, "IMG_2.ARW");
        put_export(&root, "IMG_1_DxO.jpg");
        fixture.scan(&root, false);
        let original_signature = profile_signature(&programs);
        let original_links = fixture.links(&root, "IMG_1.ARW");
        assert_eq!(
            original_links[0].export_file.as_deref(),
            Some(r"Exports\IMG_1_DxO.jpg")
        );
        fixture.fake.calls();

        programs[0].name = "Renamed editor".into();
        fixture.index.set_profiles(programs);
        Fixture::put(&root, "IMG_2.ARW.dop");
        fixture.index.check_folder(root.clone(), root.path.clone());
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.links(&root, "IMG_1.ARW"), original_links);
        let links = fixture.links(&root, "IMG_2.ARW");
        assert_eq!(links[0].edit_file.as_deref(), Some("IMG_2.ARW.dop"));
        assert_eq!(links[0].program, "Renamed editor");
        assert_eq!(fixture.profiles(&root), Some(original_signature));
        assert!(fixture.fake.calls().is_empty());
    }

    #[test]
    fn watcher_listing_between_root_chunks_wins_over_the_older_root_listing() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.register_root(&root);
        let programs = editor_programs();
        fixture.index.set_profiles(programs.clone());
        Fixture::put(&root, "IMG_1.ARW");
        Fixture::put(&root, "IMG_1_DxO.jpg");
        for i in 0..=READ_CHUNK {
            Fixture::put(&root, &format!("{i:02}.jpg"));
        }
        fixture.block();
        fixture.index.start(vec![root.clone()], false);
        fixture.wait_for_reads(1);
        let edit = Fixture::put(&root, "IMG_1.ARW.dop");
        fixture.index.check_folder(root.clone(), root.path.clone());
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);

        let links = fixture.links(&root, "IMG_1.ARW");
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].edit_file.as_deref(), Some("IMG_1.ARW.dop"));
        assert_eq!(links[0].export_file.as_deref(), Some("IMG_1_DxO.jpg"));
        assert_eq!(fixture.profiles(&root), Some(profile_signature(&programs)));

        // A newer listing whose links already match the catalog supersedes the older
        // marks as well. Here the root observes an mtime that the watcher never sees.
        let original_mtime = edit.metadata().unwrap().modified().unwrap();
        touch(&edit);
        fixture.block();
        fixture.index.start(vec![root.clone()], true);
        fixture.wait_for_reads(1);
        File::options()
            .write(true)
            .open(edit)
            .unwrap()
            .set_modified(original_mtime)
            .unwrap();
        fixture.index.check_folder(root.clone(), root.path.clone());
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.links(&root, "IMG_1.ARW"), links);
    }

    #[test]
    fn unreadable_subfolder_keeps_stored_links_and_the_check_stores_its_signature() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.register_root(&root);
        let mut programs = editor_programs();
        fixture.index.set_profiles(programs.clone());
        Fixture::put(&root, "IMG_1.ARW");
        put_export(&root, "IMG_1_DxO.jpg");
        fixture.scan(&root, false);
        let old_links = fixture.links(&root, "IMG_1.ARW");
        assert_eq!(old_links.len(), 1);

        programs[1].name = "Renamed editor".into();
        fixture.index.set_profiles(programs.clone());
        fixture.index.pause();
        fixture.index.start(vec![root.clone()], false);
        let subfolder = format!(r"{}\Exports", root.path);
        let unreadable = subfolder.clone();
        *lock(&fixture.index.run.as_ref().unwrap().shared.after_listing) =
            Some(Arc::new(move |listing| {
                listing.names.remove(&unreadable);
                listing.images.retain(|image| image.folder != unreadable);
                listing.unreadable_folders.push(unreadable.clone());
            }));
        fixture.index.resume();
        assert_eq!(
            fixture.finish(),
            [
                IndexNotice::UnreadableFolders {
                    root: root.clone(),
                    folders: vec![subfolder]
                },
                IndexNotice::Finished,
            ]
        );
        assert_eq!(fixture.links(&root, "IMG_1.ARW"), old_links);
        assert_eq!(fixture.profiles(&root), Some(profile_signature(&programs)));
    }

    #[test]
    fn root_listing_after_a_standalone_watcher_check_wins_over_its_older_links() {
        for add_export in [true, false] {
            let mut fixture = Fixture::new();
            let root = fixture.root("photos", "one");
            let active = fixture.root("active", "one");
            fixture.index.set_profiles(editor_programs());
            Fixture::put(&active, "only.jpg");
            let original = Fixture::put(&root, "IMG_1.ARW");
            let edit = Fixture::put(&root, "IMG_1.ARW.dop");
            fixture.block();
            fixture.index.start(vec![active], false);
            fixture.wait_for_reads(1);
            // Queuing the root first would swallow a watcher check of the same root.
            // A separate active item lets us order the quiet check before its waiting root.
            fixture.index.check_folder(root.clone(), root.path.clone());
            let queue = fixture.index.run.as_ref().unwrap().disks[0].queue.clone();
            let started = Arc::new(AtomicBool::new(false));
            let listed = started.clone();
            let ready = Arc::new(AtomicBool::new(false));
            let release = ready.clone();
            fixture.fake.set(move |paths| {
                if paths.contains(&original) && !listed.swap(true, Relaxed) {
                    assert!(lock(&queue).active_root.is_none());
                    until(|| release.load(Relaxed));
                }
                Ok(answers(paths))
            });
            fixture.release();
            until(|| {
                fixture.poll();
                started.load(Relaxed)
            });
            fixture.index.start(vec![root.clone()], false);
            if add_export {
                put_export(&root, "IMG_1_DxO.jpg");
            } else {
                // The watcher counted the edit file. The root will see the same empty
                // links as the catalog and produce no link mark to replace that change.
                fs::remove_file(edit).unwrap();
            }
            ready.store(true, Relaxed);
            assert_eq!(fixture.finish(), [IndexNotice::Finished]);
            let links = fixture.links(&root, "IMG_1.ARW");
            if add_export {
                assert_eq!(links.len(), 2);
                assert_eq!(links[0].edit_file.as_deref(), Some("IMG_1.ARW.dop"));
                assert_eq!(
                    links[1].export_file.as_deref(),
                    Some(r"Exports\IMG_1_DxO.jpg")
                );
            } else {
                assert!(links.is_empty());
            }
        }
    }

    #[test]
    fn a_failed_links_batch_prevents_the_later_profile_signature() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.register_root(&root);
        fixture.index.set_profiles(editor_programs());
        for i in 0..=WRITE_BATCH {
            Fixture::put(&root, &format!("{i:03}.ARW"));
        }
        fixture.scan(&root, false);
        let signature = fixture.profiles(&root);
        let mut programs = editor_programs();
        programs[0].name = "Renamed editor".into();
        fixture.index.set_profiles(programs);
        for i in 0..=WRITE_BATCH {
            Fixture::put(&root, &format!("{i:03}.ARW.dop"));
        }
        let mut first = true;
        fixture.index.before_write = Some(Box::new(move |changes| {
            if first && let Some(Change::SetLinks { links, .. }) = changes.first_mut() {
                assert_eq!(links.len(), 1);
                links.push(links[0].clone()); // Duplicate position fails the SQLite batch.
                first = false;
            }
        }));
        fixture.index.start(vec![root.clone()], false);
        let mut errors = Vec::new();
        until(|| {
            errors.extend(fixture.catalog.poll());
            fixture.index.poll(&mut fixture.catalog);
            !fixture.index.running() && !fixture.catalog.has_pending_writes()
        });
        assert_eq!(errors.len(), 1);
        assert_eq!(fixture.profiles(&root), signature);
        assert!(
            fixture
                .reader()
                .links(&root.volume_key, &root.path)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_skipped_links_batch_prevents_the_later_profile_signature() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        fixture.register_root(&root);
        let mut programs = editor_programs();
        fixture.index.set_profiles(programs.clone());
        for i in 0..=WRITE_BATCH {
            Fixture::put(&root, &format!("{i:03}.ARW"));
        }
        fixture.scan(&root, false);
        fixture.finish_fill(&mut Vec::new());
        let signature = fixture.profiles(&root);
        assert_eq!(signature, Some(profile_signature(&programs)));

        programs[0].name = "Renamed editor".into();
        fixture.index.set_profiles(programs);
        for i in 0..=WRITE_BATCH {
            Fixture::put(&root, &format!("{i:03}.ARW.dop"));
        }
        fixture.index.start(vec![root.clone()], false);
        until(|| lock(&fixture.index.live).is_empty());
        let run = fixture.index.run.as_mut().unwrap();
        let first = run.batches.try_recv().unwrap();
        let last = run.batches.try_recv().unwrap();
        assert!(matches!(&first.batch, Batch::Marks { marks, .. }
            if marks.len() == WRITE_BATCH && marks.iter().all(|mark| matches!(mark, Mark::Links { .. }))));
        assert!(matches!(&last.batch, Batch::Marks { marks, .. }
            if matches!(marks.as_slice(), [Mark::Links { .. }, Mark::Profiles { .. }])));
        run.ready_batches.push_back(first);

        let directory = folder_on_letter(root.letter, &root.path);
        let moved = fixture.dir.join("moved");
        rename_retrying(&directory, &moved);
        assert_eq!(
            fixture.poll(),
            [IndexNotice::RootNotFound { root: root.clone() }]
        );
        rename_retrying(&moved, &directory);

        fixture
            .index
            .run
            .as_mut()
            .unwrap()
            .ready_batches
            .push_back(last);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.links(&root, "000.ARW").is_empty());
        let links = fixture.links(&root, &format!("{WRITE_BATCH:03}.ARW"));
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].program, "Renamed editor");
        assert_eq!(fixture.profiles(&root), signature);
    }

    #[test]
    fn a_stopped_check_or_a_removed_disk_publishes_neither_links_nor_signature() {
        for stopped in [true, false] {
            let mut fixture = Fixture::new();
            let root = fixture.root("photos", "one");
            fixture.register_root(&root);
            let connected = Arc::new(AtomicBool::new(true));
            let disk = connected.clone();
            fixture.index.volume_check = Arc::new(move |_| disk.load(Relaxed));
            fixture.index.set_profiles(editor_programs());
            Fixture::put(&root, "IMG_1.ARW");
            Fixture::put(&root, "IMG_1.ARW.dop");
            fixture.seed_without_thumbnails(&root, &[("IMG_1.ARW", false, false)]);
            Fixture::put(&root, "new.jpg");
            fixture.block();
            fixture.index.start(vec![root.clone()], false);
            fixture.wait_for_reads(1);
            if stopped {
                fixture.index.stop();
            } else {
                connected.store(false, Relaxed);
            }
            fixture.release();
            until(|| lock(&fixture.index.live).is_empty());
            fixture.finish();
            assert!(fixture.links(&root, "IMG_1.ARW").is_empty());
            assert_eq!(fixture.profiles(&root), None);
        }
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
    fn quiet_writes_store_images_without_progress() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let path = Fixture::put(&root, "written.jpg");
        fixture.written(&root, &path);
        assert!(fixture.index.running());
        until(|| {
            assert!(!fixture.index.counting());
            assert!(fixture.index.progress().is_none());
            fixture.poll();
            !fixture.index.running()
        });
        assert_eq!(fixture.fake.calls(), [vec![path]]);
        assert!(fixture.image(&root, "written.jpg").is_some());
    }

    #[test]
    fn quiet_items_merge_and_go_before_waiting_counted_work() {
        let mut fixture = Fixture::new();
        let active = fixture.root("active", "one");
        let waiting = fixture.root("waiting", "one");
        let quiet = fixture.root("quiet", "one");
        let active_path = Fixture::put(&active, "active.jpg");
        let waiting_path = Fixture::put(&waiting, "waiting.jpg");
        let first = Fixture::put(&quiet, "first.jpg");
        let second = Fixture::put(&quiet, "second.jpg");
        fixture.block();
        fixture.index.start(vec![active, waiting.clone()], false);
        fixture.wait_for_reads(1);
        let total = fixture.index.progress().unwrap().total;
        fixture.written(&quiet, &first);
        fixture.index.add_written(
            quiet.clone(),
            vec![
                (quiet.path.clone(), first.clone()),
                (quiet.path.clone(), second.clone()),
            ],
        );
        assert_eq!(fixture.index.progress().unwrap().total, total);
        let queue = fixture.index.run.as_ref().unwrap().disks[0].queue.clone();
        {
            let queue = lock(&queue);
            assert_eq!(queue.waiting.len(), 2);
            let item = queue.waiting.front().unwrap();
            assert!(item.id.quiet);
            assert!(
                matches!(&item.work, Work::Files(FileInputs::Written(files)) if files.len() == 2)
            );
            assert_eq!(queue.waiting.back().unwrap().root, waiting);
        }
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        let mut calls = fixture.fake.calls();
        calls[1].sort();
        assert_eq!(
            calls,
            [vec![active_path], vec![first, second], vec![waiting_path]]
        );
    }

    #[test]
    fn a_counted_read_takes_quiet_work_between_chunks() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let quiet = fixture.root("quiet", "one");
        let last = Fixture::put(&root, "last.jpg");
        for i in 0..READ_CHUNK {
            Fixture::put(&root, &format!("{i:02}.jpg"));
        }
        let photo = Fixture::put(&quiet, "written.jpg");
        fixture.block();
        fixture.index.start(vec![root], false);
        fixture.wait_for_reads(1);
        fixture.written(&quiet, &photo);
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        let calls = fixture.fake.calls();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[0].len(), READ_CHUNK);
        assert_eq!(calls[1], [photo]);
        assert_eq!(calls[2], [last]);
    }

    #[test]
    fn quiet_work_waits_for_resume_while_counted_work_is_paused() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let quiet = fixture.root("quiet", "one");
        let counted = Fixture::put(&root, "counted.jpg");
        let photo = Fixture::put(&quiet, "written.jpg");
        fixture.index.pause();
        fixture.index.start(vec![root], false);
        fixture.written(&quiet, &photo);
        for _ in 0..5 {
            fixture.poll();
            thread::sleep(WAIT);
        }
        assert!(fixture.index.paused());
        assert!(fixture.fake.calls().is_empty());
        fixture.index.resume();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![photo], vec![counted]]);
    }

    #[test]
    fn adding_quiet_work_clears_a_pause_without_counted_work() {
        let mut fixture = Fixture::new();
        let quiet = fixture.root("quiet", "one");
        let photo = Fixture::put(&quiet, "written.jpg");
        fixture.index.pause();
        assert!(fixture.index.paused());
        fixture.written(&quiet, &photo);
        assert!(!fixture.index.paused());
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.image(&quiet, "written.jpg").is_some());
    }

    #[test]
    fn forgetting_the_last_counted_root_unpauses_waiting_quiet_work() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let quiet = fixture.root("quiet", "one");
        Fixture::put(&root, "counted.jpg");
        let photo = Fixture::put(&quiet, "written.jpg");
        fixture.index.pause();
        fixture.index.start(vec![root.clone()], false);
        let queue = fixture.index.run.as_ref().unwrap().disks[0].queue.clone();
        until(|| lock(&queue).active_path.as_ref() == Some(&root.path));
        fixture.written(&quiet, &photo);
        fixture.index.forget_root(&root.volume_key, &root.path);
        assert!(!fixture.index.paused());
        assert!(!fixture.index.counting());
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![photo]]);
        assert!(fixture.image(&quiet, "written.jpg").is_some());
    }

    #[test]
    fn quiet_reads_give_way_until_the_drives_deadline() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let photo = Fixture::put(&root, "written.jpg");
        let deadline = Instant::now() + Duration::from_secs(3600);
        fixture
            .index
            .give_way(HashMap::from([(root.letter, deadline)]));
        fixture.written(&root, &photo);
        let queue = fixture.index.run.as_ref().unwrap().disks[0].queue.clone();
        until(|| lock(&queue).active_path.as_ref() == Some(&root.path));
        assert!(fixture.fake.calls().is_empty());
        assert_eq!(fixture.fake.starts.load(Relaxed), 0);

        let deadline = Instant::now() + Duration::from_millis(75);
        fixture.fake.set(move |paths| {
            assert!(Instant::now() >= deadline);
            Ok(answers(paths))
        });
        fixture
            .index
            .give_way(HashMap::from([(root.letter, deadline)]));
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![photo]]);
    }

    #[test]
    fn quiet_work_reads_a_new_stamp_even_when_the_file_is_in_the_active_chunk() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let photo = Fixture::put(&root, "written.jpg");
        fixture.block();
        fixture.index.start(vec![root.clone()], false);
        fixture.wait_for_reads(1);
        fs::write(&photo, b"new contents after the first read started").unwrap();
        let expected = catalog_scan::stamp_file(&photo, &root.path).unwrap();
        fixture.written(&root, &photo);
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![photo.clone()], vec![photo]]);
        let record = fixture.image(&root, "written.jpg").unwrap();
        assert_eq!(
            (record.size, record.mtime_ns),
            (expected.size, expected.mtime_ns)
        );
    }

    #[test]
    fn quiet_work_skips_an_equal_stamp_only_while_its_record_is_in_flight() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let photo = Fixture::put(&root, "written.jpg");
        fixture.written(&root, &photo);
        until(|| lock(&fixture.index.live).is_empty());
        fixture.written(&root, &photo);
        assert_eq!(fixture.index.poll(&mut fixture.catalog), []);
        assert_eq!(fixture.catalog.pending_writes(), 1);
        until(|| lock(&fixture.index.live).is_empty());
        assert_eq!(fixture.fake.calls(), [vec![photo.clone()]]);
        assert_eq!(fixture.fake.starts.load(Relaxed), 1);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.image(&root, "written.jpg").is_some());

        fixture
            .catalog
            .write(vec![Change::Remove {
                volume_key: root.volume_key.clone(),
                folder: root.path.clone(),
                file_name: "written.jpg".into(),
            }])
            .unwrap();
        until(|| {
            fixture.poll();
            !fixture.catalog.has_pending_writes()
        });
        assert!(fixture.image(&root, "written.jpg").is_none());
        fixture.written(&root, &photo);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![photo]]);
        assert!(fixture.image(&root, "written.jpg").is_some());
    }

    #[test]
    fn folder_check_reads_and_marks_only_the_requested_folder() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let folder = fixture.root(r"photos\open", "one");
        let child = fixture.root(r"photos\open\child", "one");
        let changed = Fixture::put(&folder, "changed.jpg");
        let gone = Fixture::put(&folder, "gone.jpg");
        let returned = Fixture::put(&folder, "returned.jpg");
        let child_file = Fixture::put(&child, "child.jpg");
        fixture.scan(&root, false);

        let backup = fixture.dir.join("backup.jpg");
        fs::rename(&returned, &backup).unwrap();
        fixture.scan(&root, false);
        assert!(fixture.missing(&folder, "returned.jpg"));
        fixture.fake.calls();

        fs::rename(backup, &returned).unwrap();
        fs::write(&changed, b"changed size").unwrap();
        fs::remove_file(gone).unwrap();
        fs::remove_file(child_file).unwrap();
        let new = Fixture::put(&folder, "new.jpg");
        fixture.index.check_folder(root, folder.path.clone());
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![changed, new]]);
        assert!(fixture.image(&folder, "new.jpg").is_some());
        assert!(fixture.missing(&folder, "gone.jpg"));
        assert!(!fixture.missing(&folder, "returned.jpg"));
        assert!(!fixture.missing(&child, "child.jpg"));
    }

    #[test]
    fn folder_check_with_only_marks_does_not_start_a_reader() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "unchanged.jpg");
        let gone = Fixture::put(&root, "gone.jpg");
        fixture.scan(&root, false);
        fixture.fake.calls();
        let starts = fixture.fake.starts.load(Relaxed);
        fs::remove_file(gone).unwrap();

        fixture.index.check_folder(root.clone(), root.path.clone());
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.fake.calls().is_empty());
        assert_eq!(fixture.fake.starts.load(Relaxed), starts);
        assert!(fixture.missing(&root, "gone.jpg"));
    }

    #[test]
    fn folder_check_skips_a_written_file_with_the_same_stamp_in_flight() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let photo = Fixture::put(&root, "written.jpg");
        fixture.block();
        fixture.written(&root, &photo);
        fixture.wait_for_reads(1);
        fixture.index.check_folder(root.clone(), root.path.clone());
        fixture.release();
        // Let both items run while the record is still awaiting the catalog writer.
        until(|| lock(&fixture.index.live).is_empty());
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![photo]]);
        assert!(fixture.image(&root, "written.jpg").is_some());
    }

    #[test]
    fn folder_check_skips_a_written_file_committed_after_planning() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let photo = Fixture::put(&root, "written.jpg");
        let mut watched_root = root.clone();
        watched_root.label = Some("Watched".into());
        let checks = Arc::new(AtomicUsize::new(0));
        let release = Arc::new(AtomicBool::new(false));
        let worker_checks = checks.clone();
        let worker_release = release.clone();
        fixture.index.volume_check = Arc::new(move |root| {
            // Only the watched item uses this label. Its second volume check
            // runs after planning and before any calls to the metadata reader.
            if root.label.as_deref() == Some("Watched") && worker_checks.fetch_add(1, Relaxed) == 1
            {
                until(|| worker_release.load(Relaxed));
            }
            true
        });

        fixture.block();
        fixture.written(&root, &photo);
        fixture.wait_for_reads(1);
        fixture.index.check_folder(watched_root, root.path.clone());
        fixture.release();
        // Keep the written record in flight until the folder has planned.
        until(|| checks.load(Relaxed) == 2);
        assert!(fixture.image(&root, "written.jpg").is_none());
        until(|| {
            assert!(fixture.poll().is_empty());
            let run = fixture.index.run.as_ref().unwrap();
            lock(&run.shared.flights).is_empty()
        });
        assert!(fixture.image(&root, "written.jpg").is_some());

        release.store(true, Relaxed);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![photo]]);
    }

    #[test]
    fn folder_checks_queue_once_and_yield_to_waiting_root_checks() {
        let mut fixture = Fixture::new();
        let active = fixture.root("active", "one");
        let waiting = fixture.root("waiting", "one");
        let replaced = fixture.root("replaced", "one");
        let gone = Fixture::put(&active, "gone.jpg");
        fixture.scan(&active, false);
        let child = fixture.root(r"active\child", "one");
        for i in 0..=READ_CHUNK {
            Fixture::put(&child, &format!("{i:02}.jpg"));
        }
        fixture.block();
        fixture
            .index
            .start(vec![active.clone(), waiting.clone()], false);
        fixture.wait_for_reads(1);
        // The root has already listed. The quiet check between chunks must
        // record the disappearance and keep its mark until the disk queue drains.
        fs::remove_file(gone).unwrap();
        fixture
            .index
            .check_folder(waiting.clone(), waiting.path.clone());
        fixture
            .index
            .check_folder(active.clone(), active.path.clone());
        fixture
            .index
            .check_folder(active.clone(), active.path.clone());
        fixture
            .index
            .check_folder(replaced.clone(), replaced.path.clone());
        let queue = fixture.index.run.as_ref().unwrap().disks[0].queue.clone();
        {
            let queue = lock(&queue);
            assert_eq!(queue.active_root.as_ref(), Some(&active.path));
            assert_eq!(queue.waiting.len(), 3);
            for (item, folder) in queue.waiting.iter().zip([&active, &replaced]) {
                assert!(item.id.quiet);
                assert_eq!(&item.root, folder);
                assert!(
                    matches!(&item.work, Work::Folder { folder: path } if path == &folder.path)
                );
            }
            assert_eq!(queue.waiting.back().unwrap().root, waiting);
        }
        fixture.index.start(vec![replaced.clone()], false);
        {
            let queue = lock(&queue);
            assert_eq!(queue.waiting.len(), 3);
            assert_eq!(queue.waiting.back().unwrap().root, replaced);
            assert!(matches!(
                queue.waiting.back().unwrap().work,
                Work::Root { .. }
            ));
            assert_eq!(queue.waiting.iter().filter(|item| item.id.quiet).count(), 1);
        }
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.missing(&active, "gone.jpg"));
    }

    #[test]
    fn folder_check_clears_an_idle_pause_and_has_no_progress() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        Fixture::put(&root, "new.jpg");
        fixture.index.pause();
        fixture.block();
        fixture.index.check_folder(root.clone(), root.path.clone());
        fixture.wait_for_reads(1);
        assert!(!fixture.index.paused());
        assert_eq!(fixture.index.progress(), None);
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.index.progress(), None);
    }

    #[test]
    fn a_folder_check_cannot_mark_an_absent_folder() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let folder = fixture.root(r"photos\open", "one");
        Fixture::put(&folder, "old.jpg");
        fixture.scan(&root, false);
        fixture.fake.calls();

        let other = fixture.root("other", "one");
        let other_file = Fixture::put(&other, "other.jpg");
        fixture.block();
        fixture.written(&other, &other_file);
        fixture.wait_for_reads(1);
        fixture
            .index
            .check_folder(root.clone(), folder.path.clone());
        {
            let run = fixture.index.run.as_ref().unwrap();
            let queue = lock(&run.disks[0].queue);
            assert!(matches!(
                &queue.waiting.front().unwrap().work,
                Work::Folder { folder: waiting } if waiting == &folder.path
            ));
        }
        fs::remove_dir_all(Fixture::path(&folder, "")).unwrap();
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![other_file]]);
        assert!(!fixture.missing(&folder, "old.jpg"));

        // A whole-root check still marks files under a deleted subfolder.
        assert_eq!(fixture.scan(&root, false), [IndexNotice::Finished]);
        assert!(fixture.missing(&folder, "old.jpg"));
    }

    #[test]
    fn folder_marks_are_dropped_if_the_folder_disappears_after_listing() {
        for before_send in [true, false] {
            let mut fixture = Fixture::new();
            let root = fixture.root("photos", "one");
            let folder = fixture.root(r"photos\open", "one");
            let dir = Fixture::path(&folder, "");
            let old = Fixture::put(&folder, "old.jpg");
            fixture.scan(&root, false);
            fixture.fake.calls();
            fs::remove_file(old).unwrap();
            let expected_reads = if before_send {
                let new = Fixture::put(&folder, "new.jpg");
                fixture.block();
                fixture.index.check_folder(root, folder.path.clone());
                fixture.wait_for_reads(1);
                fs::remove_dir_all(&dir).unwrap();
                fixture.release();
                vec![vec![new]]
            } else {
                fixture.index.check_folder(root, folder.path.clone());
                // This check sends only a mark batch, which fits without polling.
                until(|| lock(&fixture.index.live).is_empty());
                fs::remove_dir_all(dir).unwrap();
                Vec::new()
            };
            assert_eq!(fixture.finish(), [IndexNotice::Finished]);
            assert_eq!(fixture.fake.calls(), expected_reads);
            assert!(!fixture.missing(&folder, "old.jpg"));
        }
    }

    #[test]
    fn folder_checks_skip_outside_hidden_and_forgotten_folders() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let outside = fixture.root("photos-other", "one");
        let hidden = fixture.root(r"photos\hidden", "one");
        let hidden_dir = Fixture::path(&root, "hidden");
        assert!(
            std::process::Command::new("attrib")
                .arg("+H")
                .arg(hidden_dir)
                .status()
                .unwrap()
                .success()
        );

        fixture.index.check_folder(root.clone(), outside.path);
        fixture.index.check_folder(root.clone(), hidden.path);
        assert!(!fixture.index.running());
        fixture.index.forget_root(&root.volume_key, &root.path);
        fixture.index.check_folder(root.clone(), root.path.clone());
        assert!(!fixture.index.running());
        assert_eq!(fixture.fake.starts.load(Relaxed), 0);
    }

    #[test]
    fn folder_check_reads_a_file_restored_with_its_old_stamp_after_a_move() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let photo = Fixture::put(&root, "moved.jpg");
        fixture.written(&root, &photo);
        fixture.finish();
        let stamp = local_stamp(&photo, &root.path).unwrap();
        fixture.fake.calls();

        let moved = fixture.dir.join("moved.jpg");
        fs::rename(&photo, &moved).unwrap();
        fixture
            .catalog
            .write(vec![Change::Remove {
                volume_key: root.volume_key.clone(),
                folder: root.path.clone(),
                file_name: "moved.jpg".into(),
            }])
            .unwrap();
        fixture.finish();
        assert!(fixture.image(&root, "moved.jpg").is_none());
        fs::rename(moved, &photo).unwrap();
        assert_eq!(local_stamp(&photo, &root.path), Some(stamp));

        fixture.index.check_folder(root.clone(), root.path.clone());
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![photo]]);
        assert!(fixture.image(&root, "moved.jpg").is_some());
    }

    #[test]
    fn a_quiet_reader_start_failure_leaves_the_counted_item_queued() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let quiet = fixture.root("quiet", "one");
        let old = Fixture::put(&root, "old.jpg");
        fixture.scan(&root, false);
        fixture.fake.calls();
        fixture.fake.starts.store(0, Relaxed);
        fs::remove_file(old).unwrap();
        let new = Fixture::put(&root, "new.jpg");
        let photo = Fixture::put(&quiet, "written.jpg");
        let fake = fixture.fake.clone();
        let let_start = Arc::new(AtomicBool::new(false));
        let start = let_start.clone();
        fixture.index.reads = Arc::new(move || {
            if fake.starts.fetch_add(1, Relaxed) == 0 {
                until(|| start.load(Relaxed));
                Err("quiet reader did not start".into())
            } else {
                Ok(Box::new(FakeReads(fake.clone())))
            }
        });
        fixture.written(&quiet, &photo);
        until(|| fixture.fake.starts.load(Relaxed) == 1);
        fixture.index.start(vec![root.clone()], false);
        let_start.store(true, Relaxed);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.starts.load(Relaxed), 2);
        assert_eq!(fixture.fake.calls(), [vec![new]]);
        assert!(fixture.missing(&root, "old.jpg"));
        assert!(fixture.image(&quiet, "written.jpg").is_none());
    }

    #[test]
    fn counted_batches_and_deferred_marks_finish_while_quiet_items_wait() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let quiet = fixture.root("quiet", "one");
        let quiet_next = fixture.root("quiet-next", "one");
        let old = Fixture::put(&root, "old.jpg");
        fixture.scan(&root, false);
        fixture.fake.calls();
        fs::remove_file(old).unwrap();
        let new = Fixture::put(&root, "new.jpg");
        let photo = Fixture::put(&quiet, "written.jpg");
        let next = Fixture::put(&quiet_next, "next.jpg");
        fixture.block();
        let quiet_calls = Arc::new(AtomicBool::new(false));
        let release_quiet = Arc::new(AtomicBool::new(false));
        let started = quiet_calls.clone();
        let release = release_quiet.clone();
        let quiet_path = photo.clone();
        fixture.fake.set(move |paths| {
            if paths.contains(&quiet_path) {
                started.store(true, Relaxed);
                until(|| release.load(Relaxed));
            }
            Ok(answers(paths))
        });
        fixture.index.start(vec![root.clone()], false);
        fixture.wait_for_reads(1);
        fixture.written(&quiet, &photo);
        fixture.release();

        until(|| {
            assert!(fixture.index.counting());
            assert_eq!(fixture.index.poll(&mut fixture.catalog), []);
            fixture.catalog.pending_writes() == 2 && quiet_calls.load(Relaxed)
        });
        assert!(fixture.index.counting());
        until(|| {
            fixture.written(&quiet_next, &next);
            fixture.poll();
            !fixture.index.counting()
        });
        assert!(fixture.missing(&root, "old.jpg"));
        assert!(fixture.image(&root, "new.jpg").is_some());
        assert!(fixture.index.running());
        assert!(fixture.index.progress().is_none());
        release_quiet.store(true, Relaxed);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![new], vec![photo], vec![next]]);
    }

    #[test]
    fn quiet_unreadable_images_are_stored_without_a_notice() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let photo = Fixture::put(&root, "written.jpg");
        fixture.fake.set(|paths| {
            Ok(paths
                .iter()
                .map(|path| (path.clone(), Err("unreadable".into())))
                .collect())
        });
        fixture.written(&root, &photo);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.image(&root, "written.jpg").unwrap().unreadable);
    }

    #[test]
    fn quiet_work_for_a_forgotten_root_waits_for_the_next_start_of_that_root() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let photo = Fixture::put(&root, "written.jpg");
        fixture.index.forget_root(&root.volume_key, &root.path);
        fixture.written(&root, &photo);
        assert!(!fixture.index.running());

        fixture.index.pause();
        fixture.index.start(vec![root.clone()], false);
        let queue = fixture.index.run.as_ref().unwrap().disks[0].queue.clone();
        until(|| lock(&queue).active_path.as_ref() == Some(&root.path));
        fixture.written(&root, &photo);
        assert!(lock(&queue).waiting.iter().any(|item| item.id.quiet));
        fixture.index.resume();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.image(&root, "written.jpg").is_some());
    }

    #[test]
    fn quiet_work_skips_images_below_a_hidden_folder() {
        let mut fixture = Fixture::new();
        let root = fixture.root("photos", "one");
        let hidden = Fixture::path(&root, "hidden");
        fs::create_dir_all(hidden.join("child")).unwrap();
        assert!(
            std::process::Command::new("attrib")
                .arg("+h")
                .arg(&hidden)
                .status()
                .unwrap()
                .success()
        );
        let photo = hidden.join("child").join("written.jpg");
        fs::write(&photo, b"synthetic image").unwrap();
        fixture.index.add_written(
            root.clone(),
            vec![(format!(r"{}\hidden\child", root.path), photo)],
        );
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.reader().image_count().unwrap(), 0);
        assert!(fixture.fake.calls().is_empty());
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
            1,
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
    fn stop_releases_paused_workers_and_clears_the_pause() {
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
        assert!(!fixture.index.paused());
        assert!(!fixture.index.counting());
        assert!(fixture.fake.calls().is_empty());
        let path = Fixture::path(&three, "photo.jpg");
        fixture.index.start(vec![three], false);
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(fixture.fake.calls(), [vec![path]]);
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
        let connected = Arc::new(AtomicBool::new(true));
        let volume_check = connected.clone();
        fixture.set_volume_check_after_fill(Arc::new(move |_| volume_check.load(Relaxed)));
        fs::remove_file(old_first).unwrap();
        fs::remove_file(old_second).unwrap();
        Fixture::put(&second, "new.jpg");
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
        let original_present = Arc::new(AtomicBool::new(true));
        let present = original_present.clone();
        fixture.set_volume_check_after_fill(Arc::new(move |_| present.load(Relaxed)));
        fixture.fake.calls();
        fs::remove_file(old).unwrap();
        Fixture::put(&root, "replacement.jpg");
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
            let original_present = Arc::new(AtomicBool::new(true));
            let present = original_present.clone();
            fixture.set_volume_check_after_fill(Arc::new(move |_| present.load(Relaxed)));
            if missing {
                fs::remove_file(old).unwrap();
            } else {
                Fixture::put(&root, "new.jpg");
            }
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
            1,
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
            .add_files(next.clone(), vec![(next.path.clone(), pending)], 1);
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
    fn retries_the_same_root_after_its_disk_thread_fails() {
        let mut fixture = Fixture::new();
        let retry = fixture.root("retry", "one");
        let active = fixture.root("active", "two");
        let photo = Fixture::put(&retry, "retry.jpg");
        Fixture::put(&active, "active.jpg");
        fixture.block();
        fixture.index.start(vec![active], false);
        fixture.wait_for_reads(1);

        fixture.index.reads = Arc::new(|| Err("reader did not start".into()));
        fixture.index.start(vec![retry.clone()], false);
        let mut notices = Vec::new();
        until(|| {
            notices.extend(fixture.poll());
            !notices.is_empty() && fixture.index.progress().unwrap().disks == ["two"]
        });
        assert_eq!(
            notices,
            [IndexNotice::ReadsFailed {
                root: retry.clone(),
                error: "reader did not start".into(),
            }]
        );
        assert!(fixture.index.running());

        let fake = fixture.fake.clone();
        fixture.index.reads = Arc::new(move || Ok(Box::new(FakeReads(fake.clone()))));
        fixture.index.start(vec![retry.clone()], false);
        fixture.wait_for_reads(2);
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.fake.calls().contains(&vec![photo]));
        assert!(fixture.image(&retry, "retry.jpg").is_some());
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
    fn last_import_holds_both_imported_files_with_the_stored_folder() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        fixture.begin_import(1);
        fixture.import(
            &root,
            vec![Fixture::put(&root, "a.jpg"), Fixture::put(&root, "b.jpg")],
            1,
        );
        fixture.finish();
        assert_eq!(
            fixture.last_import(&root),
            [
                (root.path.clone(), "a.jpg".into()),
                (root.path, "b.jpg".into())
            ]
        );
    }

    #[test]
    fn a_running_change_check_marks_the_imported_file_it_reads() {
        for folder_only in [false, true] {
            let mut fixture = Fixture::new();
            let root = fixture.root("Photos", "one");
            let image = Fixture::put(&root, "import.jpg");
            fixture.block();
            if folder_only {
                fixture.index.check_folder(root.clone(), root.path.clone());
            } else {
                fixture.index.start(vec![root.clone()], false);
            }
            fixture.wait_for_reads(1);
            fixture.begin_import(1);
            fixture.import(&root, vec![image.clone()], 1);
            fixture.begin_import(2);
            fixture.import(&root, vec![image.with_file_name("IMPORT.JPG")], 2);
            fixture.release();
            fixture.finish();
            assert_eq!(fixture.fake.calls(), [vec![image]]);
            assert_eq!(
                fixture.last_import(&root),
                [(root.path, "import.jpg".into())]
            );
        }
    }

    #[test]
    fn rereads_an_import_that_changes_during_an_active_check() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        let image = Fixture::put(&root, "second.jpg");
        fixture.begin_import(1);
        fixture.block();
        fixture.index.start(vec![root.clone()], false);
        fixture.wait_for_reads(1);
        fs::write(&image, b"imported image with a different size").unwrap();
        fixture.import(&root, vec![image.clone()], 1);
        fixture.release();
        fixture.finish();

        assert!(fixture.image(&root, "second.jpg").is_some());
        assert_eq!(
            fixture.last_import(&root),
            [(root.path, "second.jpg".into())]
        );
        assert_eq!(fixture.fake.calls(), [vec![image.clone()], vec![image]]);
    }

    #[test]
    fn rereads_a_waiting_import_that_changes_during_a_check() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        let image = Fixture::put(&root, "second.jpg");
        fixture.begin_import(1);
        fixture.block();
        fixture.index.pause();
        fixture.index.start(vec![root.clone()], false);
        fixture.import(&root, vec![image.clone()], 1);
        fixture.index.resume();
        fixture.wait_for_reads(1);
        fs::write(&image, b"imported image with a different size").unwrap();
        fixture.release();
        fixture.finish();

        assert!(fixture.image(&root, "second.jpg").is_some());
        assert_eq!(
            fixture.last_import(&root),
            [(root.path, "second.jpg".into())]
        );
        assert_eq!(fixture.fake.calls(), [vec![image.clone()], vec![image]]);
    }

    #[test]
    fn an_import_removed_during_a_check_finishes_without_a_row_or_error() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        let image = Fixture::put(&root, "second.jpg");
        fixture.begin_import(1);
        fixture.block();
        fixture.index.start(vec![root.clone()], false);
        fixture.wait_for_reads(1);
        fixture.import(&root, vec![image.clone()], 1);
        fs::remove_file(&image).unwrap();
        fixture.release();

        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.image(&root, "second.jpg").is_none());
        assert!(fixture.last_import(&root).is_empty());
        assert_eq!(fixture.fake.calls(), [vec![image]]);
    }

    #[test]
    fn an_import_that_keeps_changing_is_only_read_once_more() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        let image = Fixture::put(&root, "second.jpg");
        fixture.begin_import(1);
        fixture.fake.set(|paths| {
            for path in paths {
                let mut bytes = fs::read(path).unwrap();
                bytes.push(0);
                fs::write(path, bytes).unwrap();
            }
            Ok(answers(paths))
        });
        fixture.block();
        fixture.index.start(vec![root.clone()], false);
        fixture.wait_for_reads(1);
        fixture.import(&root, vec![image.clone()], 1);
        fixture.release();

        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert!(fixture.image(&root, "second.jpg").is_none());
        assert!(fixture.last_import(&root).is_empty());
        assert_eq!(fixture.fake.calls(), [vec![image.clone()], vec![image]]);
    }

    #[test]
    fn a_failed_folder_check_leaves_marks_for_the_running_import() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        let subfolder = fixture.root(r"Photos\later", "one");
        let a = Fixture::put(&root, "a.jpg");
        let b = Fixture::put(&subfolder, "b.jpg");
        let c = Fixture::put(&subfolder, "c.jpg");
        let subfolder_dir = b.parent().unwrap().to_owned();
        let subfolder_reads = AtomicUsize::new(0);
        fixture.fake.set(move |paths| {
            // Fail the folder check's batch and both retries. A successful retry
            // of c would turn the preceding failure of b into an unreadable record.
            if paths.iter().any(|path| path.starts_with(&subfolder_dir))
                && subfolder_reads.fetch_add(1, Relaxed) < 3
            {
                return Err("broken tool".into());
            }
            Ok(answers(paths))
        });
        fixture.begin_import(1);
        fixture.block();
        fixture.index.add_files(
            root.clone(),
            vec![
                (root.path.clone(), a.clone()),
                (subfolder.path.clone(), b.clone()),
                (subfolder.path.clone(), c.clone()),
            ],
            1,
        );
        fixture.wait_for_reads(1);
        fixture
            .index
            .check_folder(root.clone(), subfolder.path.clone());
        fixture.release();
        assert_eq!(fixture.finish(), [IndexNotice::Finished]);
        assert_eq!(
            fixture.fake.calls(),
            [
                vec![a],
                vec![b.clone(), c.clone()],
                vec![b.clone()],
                vec![c.clone()],
                vec![b, c],
            ]
        );
        assert_eq!(
            fixture.last_import(&root),
            [
                (root.path.clone(), "a.jpg".into()),
                (subfolder.path.clone(), "b.jpg".into()),
                (subfolder.path, "c.jpg".into()),
            ]
        );
    }

    #[test]
    fn a_file_in_two_waiting_imports_is_marked_for_the_second_without_rereading() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        let image = Fixture::put(&root, "same.jpg");
        fixture.index.pause();
        fixture.begin_import(1);
        fixture.import(&root, vec![image.clone()], 1);
        fixture.begin_import(2);
        fixture.import(&root, vec![image.clone()], 2);
        fixture.index.resume();
        fixture.finish();
        assert_eq!(fixture.fake.calls(), [vec![image]]);
        assert_eq!(fixture.last_import(&root), [(root.path, "same.jpg".into())]);
    }

    #[test]
    fn last_import_uses_the_stored_spelling_when_the_source_folder_case_differs() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        Fixture::put(&root, "a.jpg");
        let source = fixture.dir.join(r"photos\A.JPG");
        fixture.begin_import(1);
        fixture.import(&root, vec![source], 1);
        fixture.finish();
        assert_eq!(fixture.last_import(&root), [(root.path, "a.jpg".into())]);
    }

    #[test]
    fn last_import_includes_an_unreadable_image() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        fixture.fake.set(|paths| {
            Ok(paths
                .iter()
                .map(|path| (path.clone(), Err("unreadable".into())))
                .collect())
        });
        fixture.begin_import(1);
        fixture.import(&root, vec![Fixture::put(&root, "unreadable.jpg")], 1);
        fixture.finish();
        assert!(fixture.image(&root, "unreadable.jpg").unwrap().unreadable);
        assert_eq!(
            fixture.last_import(&root),
            [(root.path, "unreadable.jpg".into())]
        );
    }

    #[test]
    fn finishing_an_earlier_import_late_only_marks_the_second_imports_files() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        fixture.index.pause();
        fixture.begin_import(1);
        fixture.import(&root, vec![Fixture::put(&root, "first.jpg")], 1);
        fixture.begin_import(2);
        fixture.import(&root, vec![Fixture::put(&root, "second.jpg")], 2);
        fixture.index.resume();
        fixture.finish();
        assert!(fixture.image(&root, "first.jpg").is_some());
        assert_eq!(
            fixture.last_import(&root),
            [(root.path, "second.jpg".into())]
        );
    }

    #[test]
    fn a_change_check_does_not_add_its_own_files_to_last_import() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        fixture.begin_import(1);
        fixture.import(&root, vec![Fixture::put(&root, "import.jpg")], 1);
        fixture.finish();
        Fixture::put(&root, "scan.jpg");
        fixture.scan(&root, false);
        assert!(fixture.image(&root, "scan.jpg").is_some());
        assert_eq!(
            fixture.last_import(&root),
            [(root.path, "import.jpg".into())]
        );
    }

    #[test]
    fn a_changed_stamp_still_marks_the_existing_catalog_row() {
        let mut fixture = Fixture::new();
        let root = fixture.root("Photos", "one");
        let image = Fixture::put(&root, "a.jpg");
        fixture.scan(&root, false);
        let stored = fixture.image(&root, "a.jpg").unwrap();
        fixture.begin_import(1);
        fixture.import(&root, vec![image.clone(), Fixture::put(&root, "b.jpg")], 1);
        until(|| lock(&fixture.index.live).is_empty());
        touch(&image);
        touch(&Fixture::path(&root, "b.jpg"));
        fixture.finish();
        assert_eq!(
            fixture.image(&root, "a.jpg").unwrap().mtime_ns,
            stored.mtime_ns
        );
        assert!(fixture.image(&root, "b.jpg").is_none());
        assert_eq!(fixture.last_import(&root), [(root.path, "a.jpg".into())]);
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
            .add_files(root.clone(), vec![entry(&a), entry(&b)], 1);
        fixture.index.add_files(root.clone(), vec![entry(&a)], 1);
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
            .add_files(root.clone(), vec![entry(&a), entry(&added)], 1);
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
            .add_files(root.clone(), vec![entry(alias.join("a.jpg"))], 1);
        fixture.index.add_files(
            root.clone(),
            vec![
                entry(alternate.join("A.JPG")),
                entry(a.clone()),
                entry(b.clone()),
            ],
            1,
        );
        fixture
            .index
            .add_files(root.clone(), vec![entry(alternate.join("B.JPG"))], 1);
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
                    1,
                );
                imports.push((later.path, alternate.join("later").join("b.jpg")));
                expected.push(vec![b]);
            }
            fixture.wait_for_reads(1);
            let new = Fixture::put(&root, "new.jpg");
            imports.push((root.path.clone(), new.clone()));
            expected.push(vec![new]);
            fixture.index.add_files(root.clone(), imports, 1);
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
                    .add_files(root.clone(), vec![(root.path.clone(), image.clone())], 1);
            }
            fixture.wait_for_reads(1);
            fixture.index.add_files(
                root.clone(),
                vec![(root.path.clone(), image.with_file_name("IMPORT.JPG"))],
                1,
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
            .add_files(root.clone(), vec![(root.path.clone(), original.clone())], 1);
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
            .add_files(root.clone(), vec![(root.path.clone(), image)], 1);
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
        MIN_EXIFTOOL_VERSION, MetadataBackend, RatingChange, ToolVersion,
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
            _: &RatingChange,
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
            _: &EditOptions,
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
