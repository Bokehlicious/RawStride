use std::collections::{HashMap, VecDeque};
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::{Field, FieldError, ImportForm, Preview};
use rawstride_metadata::edit::{EditOptions, EditReport};
use rawstride_metadata::journal::Journal;
use rawstride_metadata::safe_write::ImageCheck;
use rawstride_metadata::template_file::TemplateFile;
use rawstride_metadata::write_pool::{JobAnswer, Ticket, WritePool, write_key};
use rawstride_metadata::{
    BackendFactory, ExifToolFactory, LeftInRun, MIN_EXIFTOOL_VERSION, MetadataBackend, ToTell,
    WriteNote,
};

use crate::editor::{WriteReason, write_reason_text};
use crate::import_text::{
    ImportText, exiftool_too_old_text, exiftool_unavailable_text, import_text, scan_error_text,
    template_failure_reason, template_notice_text, template_version_kept_text,
};
use crate::save_note_text::{NoteLines, not_complete_count_text};

const REQUEST_CAPACITY: usize = 8;

/// How long [`ShotWriter::finish`] waits for one answer of the template's writes before it looks
/// at the cancel flag again (T268).
const ANSWER_WAIT: Duration = Duration::from_millis(50);

/// What the safe write of the import's metadata template needs (ADR 0007 §9.5, T91): the backend
/// factory, the app's write journal (`None` when it could not be opened), its image checks and
/// the number of write processes (ADR 0007 §9.6 point 2, T268). With one process the template
/// is written on the import thread. With more, a [`WritePool`] handles the writes.
struct WriteContext {
    backend: Arc<dyn BackendFactory>,
    journal: Option<Journal>,
    checks: Arc<dyn ImageCheck + Send + Sync>,
    write_processes: usize,
}

pub type RequestId = u64;

#[derive(Debug, PartialEq, Eq)]
pub enum SubmitError {
    QueueFull,
    Stopped,
}

#[derive(Debug, Clone)]
pub enum ImportEvent {
    Previewed {
        id: RequestId,
        result: Result<Preview, FieldError>,
    },
    Progress {
        id: RequestId,
        progress: rawstride_ingest::Progress,
    },
    /// Every destination image the import will put in place, sent once after the plan is made
    /// and before the first copy (also when there is none; not when the import ends before
    /// planning): the planned items copied to the destination that are not companions
    /// ([`rawstride_ingest::COMPANION_EXTENSIONS`]), in plan order (ADR 0026 §3.4, T258). A tab showing
    /// such a folder leaves them out until they are [`ImportEvent::Placed`].
    Planned {
        id: RequestId,
        images: Vec<PathBuf>,
    },
    /// One shot's destination images, now copied, verified and given the import's template, in
    /// plan order; never empty (ADR 0026 §3.4, T258). A failed template write does not keep an
    /// image out of it.
    Placed {
        id: RequestId,
        images: Vec<PathBuf>,
    },
    /// Another program's version of an image's sidecar was kept beside it (ADR 0032 Q-E32). Sent
    /// when the write has answered, so that it is told also when the program closes before the
    /// import has ended; `text` is in [`ImportDone::kept_versions`] too.
    VersionKept {
        text: String,
    },
    /// What the note of a template's write says (T730), sent as [`ImportEvent::VersionKept`] is;
    /// the lines are in [`ImportDone::note`] too.
    SaveNote {
        lines: NoteLines,
    },
    /// How many images the template was not written to completely, when something was left on more
    /// than one; sent before [`ImportEvent::Done`], and in [`ImportDone::left_count`] too.
    LeftCount {
        text: String,
    },
    Ejecting {
        id: RequestId,
    },
    Cards {
        id: RequestId,
        cards: Vec<PathBuf>,
    },
    Done {
        id: RequestId,
        done: ImportDone,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportDone {
    pub copied: usize,
    pub present: usize,
    pub bytes: u64,
    pub failed: Vec<String>,
    pub iptc_errors: Vec<String>,
    /// One line for each notice of the template's writes (ADR 0017 U13-Q19: a list with
    /// qualifiers kept, a text cut in IIM, …), `"{file}: {notice}"`, in the order the writes
    /// answered.
    pub template_notices: Vec<String>,
    /// One line for each template write that kept another program's version of the sidecar.
    pub kept_versions: Vec<String>,
    /// The lines of the template writes' notes (T730). Boxed, to keep [`ImportEvent`] small.
    pub note: Box<NoteLines>,
    /// The last line about them, when something was left on more than one image.
    pub left_count: Option<String>,
    pub eject: Option<String>,
    pub cancelled: bool,
    pub elapsed: Duration,
    pub folders: Vec<(String, usize)>,
    pub error: Option<String>,
    /// The files left out because an earlier import took them from the card (T158).
    pub earlier: usize,
    /// Why the card could not be marked as imported, if so; the copy went on (T158).
    pub register_error: Option<String>,
    /// The destination folders this import copied images into, oldest images' folder first, each
    /// once; the import's summary. The tabs open while importing, at each folder's first
    /// [`ImportEvent::Placed`] (ADR 0026 §3.4, T260).
    pub new_folders: Vec<PathBuf>,
}

#[derive(Debug)]
enum Request {
    Preview {
        id: RequestId,
        form: ImportForm,
        rescan: bool,
    },
    Run {
        id: RequestId,
        form: ImportForm,
        options: EditOptions,
        template: Option<TemplateFile>,
    },
    Cards {
        id: RequestId,
    },
}

/// Performs import scans and copies away from the UI thread.
pub struct ImportWorker {
    requests: Option<SyncSender<Request>>,
    events: Receiver<ImportEvent>,
    thread: Option<JoinHandle<()>>,
    next_id: RequestId,
    cancel: Arc<AtomicBool>,
    run_gate: Arc<Mutex<()>>,
}

impl std::fmt::Debug for ImportWorker {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ImportWorker")
            .field("thread_running", &self.thread.is_some())
            .finish_non_exhaustive()
    }
}

impl ImportWorker {
    /// Starts the import worker with the shipped ExifTool factory and one write process. The ingest
    /// template is written safely with `journal` and `checks`; when `journal` is `None` (it could
    /// not be opened), every template write fails and nothing is written.
    pub fn start(
        journal: Option<Journal>,
        checks: Arc<dyn ImageCheck + Send + Sync>,
    ) -> io::Result<Self> {
        Self::start_with_processes(journal, checks, 1)
    }

    /// Starts the import worker with the shipped ExifTool factory and `write_processes` writers.
    pub fn start_with_processes(
        journal: Option<Journal>,
        checks: Arc<dyn ImageCheck + Send + Sync>,
        write_processes: usize,
    ) -> io::Result<Self> {
        Self::start_with_backend(
            Arc::new(ExifToolFactory::shipped()),
            journal,
            checks,
            write_processes,
        )
    }

    /// Starts the worker with a factory for the given ExifTool program, primarily for tests.
    pub fn start_with_exiftool(
        program: &str,
        journal: Option<Journal>,
        checks: Arc<dyn ImageCheck + Send + Sync>,
    ) -> io::Result<Self> {
        Self::start_with_exiftool_args(program, &[], journal, checks)
    }

    /// Starts the worker with a factory for the given ExifTool program and leading arguments,
    /// primarily for tests (T101: a fake ExifTool); one write process.
    pub fn start_with_exiftool_args(
        program: &str,
        args: &[&str],
        journal: Option<Journal>,
        checks: Arc<dyn ImageCheck + Send + Sync>,
    ) -> io::Result<Self> {
        Self::start_with_exiftool_args_and_processes(program, args, journal, checks, 1)
    }

    /// [`ImportWorker::start_with_exiftool_args`] with `write_processes` ExifTool write processes
    /// ([`ImportWorker::start_with_processes`]), primarily for tests (T268).
    pub fn start_with_exiftool_args_and_processes(
        program: &str,
        args: &[&str],
        journal: Option<Journal>,
        checks: Arc<dyn ImageCheck + Send + Sync>,
        write_processes: usize,
    ) -> io::Result<Self> {
        Self::start_with_backend(
            Arc::new(ExifToolFactory::new(program, args)),
            journal,
            checks,
            write_processes,
        )
    }

    /// Starts the import worker. The factory supplies the backend for template writes, either on
    /// the import thread with one write process or in a [`WritePool`] started at the first
    /// template write with more (at most four, ADR 0007 §9.6 point 2, T268).
    pub fn start_with_backend(
        backend: Arc<dyn BackendFactory>,
        journal: Option<Journal>,
        checks: Arc<dyn ImageCheck + Send + Sync>,
        write_processes: usize,
    ) -> io::Result<Self> {
        let write = WriteContext {
            backend,
            journal,
            checks,
            write_processes,
        };
        let (request_sender, request_receiver) = mpsc::sync_channel(REQUEST_CAPACITY);
        let (event_sender, event_receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let run_gate = Arc::new(Mutex::new(()));
        let worker_run_gate = Arc::clone(&run_gate);
        let thread = std::thread::Builder::new()
            .name("pw-import".into())
            .spawn(move || {
                run(
                    request_receiver,
                    event_sender,
                    worker_cancel,
                    worker_run_gate,
                    write,
                )
            })?;

        Ok(Self {
            requests: Some(request_sender),
            events: event_receiver,
            thread: Some(thread),
            next_id: 0,
            cancel,
            run_gate,
        })
    }

    /// Queues a preview, optionally reusing the last scan for this source.
    pub fn preview(&mut self, form: ImportForm, rescan: bool) -> Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::Preview { id, form, rescan })?;
        Ok(id)
    }

    /// Queues a fresh scan and copy. A previous cancellation is cleared for this run. `template`,
    /// the metadata template read before the run (ADR 0017 U13-Q6; `None`: no template), is
    /// written to each copied image with `options`, the settings at the start of this import
    /// (create IIM, fallback encoding; ADR 0007 §5.2, §5.4, T106).
    pub fn run(
        &mut self,
        form: ImportForm,
        options: EditOptions,
        template: Option<TemplateFile>,
    ) -> Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        // The worker waits for this gate before it starts a run, so it cannot start copying
        // before the cancel flag of an earlier run is cleared below.
        let _gate = lock_recover(&self.run_gate);
        self.submit(Request::Run {
            id,
            form,
            options,
            template,
        })?;
        self.cancel.store(false, Ordering::Relaxed);
        Ok(id)
    }

    /// Queues a card detection.
    pub fn cards(&mut self) -> Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::Cards { id })?;
        Ok(id)
    }

    /// Requests cancellation of the current or next queued copy.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Returns the next completed event without waiting.
    pub fn try_recv(&self) -> Result<ImportEvent, TryRecvError> {
        self.events.try_recv()
    }

    fn next_request_id(&mut self) -> RequestId {
        self.next_id = self.next_id.wrapping_add(1);
        self.next_id
    }

    fn submit(&self, request: Request) -> Result<(), SubmitError> {
        let Some(requests) = &self.requests else {
            return Err(SubmitError::Stopped);
        };
        match requests.try_send(request) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(SubmitError::QueueFull),
            Err(TrySendError::Disconnected(_)) => Err(SubmitError::Stopped),
        }
    }
}

impl Drop for ImportWorker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.requests.take();
        // Do not wait for a scan or copy on the UI thread.
        self.thread.take();
    }
}

fn lock_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

fn run(
    requests: Receiver<Request>,
    events: mpsc::Sender<ImportEvent>,
    cancel: Arc<AtomicBool>,
    run_gate: Arc<Mutex<()>>,
    write: WriteContext,
) {
    let mut cached_scan: Option<(PathBuf, Arc<Vec<rawstride_ingest::Shot>>)> = None;
    let mut backend_instance: Option<Box<dyn MetadataBackend>> = None;
    while let Ok(request) = requests.recv() {
        let event = match request {
            Request::Preview { id, form, rescan } => ImportEvent::Previewed {
                id,
                result: preview(
                    &form,
                    rescan,
                    &mut cached_scan,
                    &rawstride_ingest::register_root,
                ),
            },
            Request::Run {
                id,
                form,
                options,
                template,
            } => {
                // Wait until `ImportWorker::run` has cleared the cancel flag for this run.
                drop(lock_recover(&run_gate));
                run_import(
                    id,
                    ImportRun {
                        form: &form,
                        options,
                        template,
                        register_root: &rawstride_ingest::register_root,
                    },
                    &cancel,
                    &mut cached_scan,
                    &events,
                    &mut backend_instance,
                    &write,
                )
            }
            Request::Cards { id } => ImportEvent::Cards {
                id,
                cards: rawstride_ingest::card_volumes(),
            },
        };
        if events.send(event).is_err() {
            break;
        }
    }
}

fn shots(
    source: &Path,
    rescan: bool,
    cached_scan: &mut Option<(PathBuf, Arc<Vec<rawstride_ingest::Shot>>)>,
) -> Result<Arc<Vec<rawstride_ingest::Shot>>, String> {
    if !rescan
        && let Some((cached_source, cached_shots)) = cached_scan.as_ref()
        && cached_source == source
    {
        return Ok(Arc::clone(cached_shots));
    }

    let scanned = Arc::new(
        rawstride_ingest::scan(source)
            .map_err(|error| scan_error_text(source, &error.to_string()))?,
    );
    *cached_scan = Some((source.to_path_buf(), Arc::clone(&scanned)));
    Ok(scanned)
}

/// The folder that holds the ingest register of a source, if it has one
/// ([`rawstride_ingest::register_root`]; a test gives its temporary folder instead, T158).
type RegisterRoot<'a> = &'a dyn Fn(&Path) -> Option<PathBuf>;

/// The shots and plan of an import after the files an earlier import took are left out (T158).
struct Planned {
    shots: Vec<rawstride_ingest::Shot>,
    plan: rawstride_ingest::Plan,
    /// The files left out because the card's register has them.
    earlier: usize,
    /// Why earlier imports cannot be recognised, or the card cannot be marked.
    note: Option<String>,
    /// The register's folder and what it says, when the card has one to read and add to.
    register: Option<(PathBuf, rawstride_ingest::Register)>,
}

/// Plans an import. With `incremental` off, every shot is planned (as before T158). With it on,
/// the shots an earlier import took (the register in `root`) are left out; without a `root` every
/// shot is planned and the note says that earlier imports cannot be recognised.
fn plan_new(
    shots: &[rawstride_ingest::Shot],
    options: &rawstride_ingest::Options,
    incremental: bool,
    root: Option<PathBuf>,
) -> Planned {
    if !incremental {
        return Planned {
            shots: shots.to_vec(),
            plan: rawstride_ingest::plan(shots, options),
            earlier: 0,
            note: None,
            register: None,
        };
    }
    let Some(root) = root else {
        return Planned {
            shots: shots.to_vec(),
            plan: rawstride_ingest::plan(shots, options),
            earlier: 0,
            note: Some(import_text(ImportText::NoRegisterRoot).to_string()),
            register: None,
        };
    };
    let register = rawstride_ingest::read_register(&root);
    let (new, earlier) = rawstride_ingest::new_shots(shots, &root, &register);
    let plan = rawstride_ingest::plan(&new, options);
    Planned {
        shots: new,
        plan,
        earlier,
        note: register.problem(),
        register: Some((root, register)),
    }
}

/// The register's folder of `source` when the form copies new images only.
fn root_of(form: &ImportForm, source: &Path, register_root: RegisterRoot<'_>) -> Option<PathBuf> {
    if form.incremental {
        register_root(source)
    } else {
        None
    }
}

fn preview(
    form: &ImportForm,
    rescan: bool,
    cached_scan: &mut Option<(PathBuf, Arc<Vec<rawstride_ingest::Shot>>)>,
    register_root: RegisterRoot<'_>,
) -> Result<Preview, FieldError> {
    let validated = form.validate()?;
    let shots = shots(&validated.source, rescan, cached_scan).map_err(|message| FieldError {
        field: Field::Source,
        message,
    })?;
    let planned = plan_new(
        &shots,
        &validated.options,
        form.incremental,
        root_of(form, &validated.source, register_root),
    );
    Ok(Preview::new(
        &planned.shots,
        &planned.plan,
        planned.earlier,
        planned.note,
    ))
}

/// What one import is asked to do: the dialog's form, the settings at its start (T106), the
/// metadata template to write (T294) and where the card's register is (T158).
struct ImportRun<'a> {
    form: &'a ImportForm,
    options: EditOptions,
    template: Option<TemplateFile>,
    register_root: RegisterRoot<'a>,
}

fn run_import(
    id: RequestId,
    ImportRun {
        form,
        options,
        template,
        register_root,
    }: ImportRun<'_>,
    cancel: &AtomicBool,
    cached_scan: &mut Option<(PathBuf, Arc<Vec<rawstride_ingest::Shot>>)>,
    events: &mpsc::Sender<ImportEvent>,
    backend_instance: &mut Option<Box<dyn MetadataBackend>>,
    write: &WriteContext,
) -> ImportEvent {
    let started = Instant::now();
    let validated = match form.validate() {
        Ok(validated) => validated,
        Err(error) => {
            return ImportEvent::Done {
                id,
                done: ImportDone {
                    elapsed: Duration::ZERO,
                    error: Some(error.message),
                    ..ImportDone::default()
                },
            };
        }
    };
    let shots = match shots(&validated.source, true, cached_scan) {
        Ok(shots) => shots,
        Err(error) => {
            return ImportEvent::Done {
                id,
                done: ImportDone {
                    elapsed: started.elapsed(),
                    error: Some(error),
                    ..ImportDone::default()
                },
            };
        }
    };

    let planned = plan_new(
        &shots,
        &validated.options,
        form.incremental,
        root_of(form, &validated.source, register_root),
    );
    let plan = planned.plan;
    let _ = events.send(ImportEvent::Planned {
        id,
        images: planned_images(&plan, &validated.options.dest),
    });
    // A card that cannot be marked is said in the summary, and the import runs anyway (T158).
    let mut register_error = None;
    let mut writer = match &planned.register {
        Some((root, register)) => match rawstride_ingest::RegisterWriter::open(root, register) {
            Ok(writer) => Some(writer),
            Err(error) => {
                register_error = Some(error);
                None
            }
        },
        None => None,
    };
    let mut shot_writer = ShotWriter::new(
        &plan,
        &validated.options,
        template,
        IptcRuntime {
            id,
            options,
            cancel,
            events,
            backend_instance,
            write,
        },
    );
    let report = rawstride_ingest::execute_recording(
        &plan,
        &validated.options,
        cancel,
        writer.as_mut(),
        |progress| {
            let _ = events.send(ImportEvent::Progress {
                id,
                progress: progress.clone(),
            });
            shot_writer.file_done(progress.files_done);
        },
    );
    let ended = shot_writer.finish();
    // The register's file is closed before the card may be ejected.
    drop(writer);
    let register_error = register_error.or_else(|| report.register_error.clone());
    let destination_items: Vec<&rawstride_ingest::PlanItem> = plan
        .items
        .iter()
        .filter(|item| validated.options.dest.join(&item.rel).exists())
        .collect();

    let mut done = ImportDone {
        copied: report.copied,
        present: report.skipped_present,
        bytes: report.bytes,
        failed: report
            .failed
            .iter()
            .map(|(path, error)| {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                format!("{name}: {error}")
            })
            .collect(),
        iptc_errors: ended.iptc_errors,
        template_notices: ended.template_notices,
        kept_versions: ended.kept_versions,
        note: Box::new(ended.note),
        left_count: ended.left_count,
        // A cancel seen after the last file's progress call is not in the report.
        cancelled: report.cancelled || ended.cancelled,
        elapsed: started.elapsed(),
        folders: rawstride_ingest::folder_summary(&destination_items, &validated.options.dest),
        new_folders: new_folders(&plan, &validated.options.dest),
        error: None,
        earlier: planned.earlier,
        register_error,
        ..ImportDone::default()
    };
    if form.eject {
        if done.cancelled || !done.failed.is_empty() || done.error.is_some() {
            done.eject = Some(import_text(ImportText::EjectSkipped).to_string());
        } else {
            *cached_scan = None;
            let _ = events.send(ImportEvent::Ejecting { id });
            done.eject = Some(rawstride_ingest::eject(&validated.source));
        }
    }
    done.elapsed = started.elapsed();

    ImportEvent::Done { id, done }
}

/// The destination folders that got files from this import, each once, in the order the plan
/// first reaches them (T163). An item with `to_dest` was free before the copy, so a file there
/// afterwards was copied by this import; items copied only to the backup, or already present, add
/// no folder.
fn new_folders(plan: &rawstride_ingest::Plan, dest: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    for item in plan.items.iter().filter(|item| item.to_dest) {
        let target = dest.join(&item.rel);
        if !target.exists() {
            continue;
        }
        if let Some(folder) = target.parent()
            && !folders.iter().any(|known| known == folder)
        {
            folders.push(folder.to_path_buf());
        }
    }
    folders
}

struct IptcRuntime<'a> {
    id: RequestId,
    /// The settings of this import (T106).
    options: EditOptions,
    cancel: &'a AtomicBool,
    events: &'a mpsc::Sender<ImportEvent>,
    backend_instance: &'a mut Option<Box<dyn MetadataBackend>>,
    write: &'a WriteContext,
}

/// Whether `rel` names a companion file ([`rawstride_ingest::COMPANION_EXTENSIONS`], compared without
/// regard to case): it gets no template of its own and is not an image of a tab.
fn is_companion(rel: &Path) -> bool {
    rel.extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|extension| {
            rawstride_ingest::COMPANION_EXTENSIONS.contains(&extension.as_str())
        })
}

/// The destination images the import will put in place ([`ImportEvent::Planned`]): each plan
/// item copied to the destination that is not a companion, in plan order.
fn planned_images(plan: &rawstride_ingest::Plan, dest: &Path) -> Vec<PathBuf> {
    plan.items
        .iter()
        .filter(|item| item.to_dest && !is_companion(&item.rel))
        .map(|item| dest.join(&item.rel))
        .collect()
}

/// The shots of the items [`rawstride_ingest::execute_recording`] copies (`to_dest || to_backup`): those
/// items numbered from 0 in plan order, grouped into ranges of consecutive items whose `rel`
/// without its extension is equal (a shot's files share their folder and name,
/// [`rawstride_ingest::plan`]). `execute_recording` calls its progress closure once after each such item
/// with `files_done` raised by one, also when the item failed, and not for an item interrupted by
/// a cancel; so after the call with `files_done == range.end` the shot of `range` is finished.
/// Two shots next to each other that got the same name with other extensions (possible when the
/// name template has no `{seq}`) fall into one range; that only shows them together.
fn copy_shots(plan: &rawstride_ingest::Plan) -> Vec<Range<usize>> {
    let mut shots: Vec<Range<usize>> = Vec::new();
    let mut last_name: Option<PathBuf> = None;
    let copied = plan
        .items
        .iter()
        .filter(|item| item.to_dest || item.to_backup);
    for (index, item) in copied.enumerate() {
        let name = item.rel.with_extension("");
        match shots.last_mut() {
            Some(range) if last_name.as_ref() == Some(&name) => range.end = index + 1,
            _ => shots.push(index..index + 1),
        }
        last_name = Some(name);
    }
    shots
}

/// What is done for one finished shot (T258).
#[derive(Debug, Default, PartialEq, Eq)]
struct ShotTargets {
    /// The files the template is written to: for each copied item that is not a companion, its
    /// destination target and then its backup target, as it has them, in plan order.
    writes: Vec<PathBuf>,
    /// The destination targets of the copied items that are not companions
    /// ([`ImportEvent::Placed`]).
    placed: Vec<PathBuf>,
}

/// The targets of a finished shot's `items`. An item counts as copied when every target it has
/// exists, as `rawstride_ingest`'s report counts an item only when all its targets succeeded; an item
/// whose backup copy failed is not copied, so it gets no template and is not placed.
fn shot_targets(
    items: &[&rawstride_ingest::PlanItem],
    options: &rawstride_ingest::Options,
) -> ShotTargets {
    let mut targets = ShotTargets::default();
    for item in items {
        let dest = item.to_dest.then(|| options.dest.join(&item.rel));
        let backup = if item.to_backup {
            options.backup.as_ref().map(|backup| backup.join(&item.rel))
        } else {
            None
        };
        let copied = dest
            .iter()
            .chain(backup.iter())
            .all(|target| target.exists());
        if !copied || is_companion(&item.rel) {
            continue;
        }
        targets.writes.extend(dest.iter().cloned());
        targets.writes.extend(backup);
        targets.placed.extend(dest);
    }
    targets
}

/// What one template write given to the pool answers: the write's report with its note, or `Err`
/// with the reason it failed.
type TemplateAnswer = Result<(EditReport, Option<WriteNote>), String>;

/// What the template's writes of an import gave ([`ShotWriter::finish`]).
struct TemplateWrites {
    iptc_errors: Vec<String>,
    template_notices: Vec<String>,
    kept_versions: Vec<String>,
    note: NoteLines,
    left_count: Option<String>,
    /// Whether a cancel was seen.
    cancelled: bool,
}

/// What the template's writes to one image gave, to its file in the destination and in the backup.
#[derive(Debug, Default)]
struct ImageAnswer {
    is_left: bool,
    is_failed: bool,
    /// What has been told of the first file is not told again of the other.
    told: Vec<ToTell>,
}

/// A finished shot whose [`ImportEvent::Placed`] waits for its template writes, or for an earlier
/// shot's (T268).
struct HeldShot {
    /// The shot's number in this import, counted from 0 in shot order.
    number: usize,
    /// Its destination images ([`ShotTargets::placed`]); may be empty.
    placed: Vec<PathBuf>,
    /// Its template writes given to the pool and not yet answered.
    waiting: usize,
}

/// Writes the import's template to each shot's images when the shot is finished, and says which
/// images are in place (ADR 0026 §3.4, T258). Driven by [`rawstride_ingest::execute_recording`]'s
/// progress calls ([`ShotWriter::file_done`]).
///
/// With one write process ([`WriteContext::write_processes`]) each write runs on the import's
/// thread before the copy goes on. With more (ADR 0007 §9.6 point 2, T268), a finished shot's
/// writes are given to a [`WritePool`], started at the first write and kept for this import only,
/// and the copy goes on at once; answers are taken at each progress call and in
/// [`ShotWriter::finish`]. A shot's `Placed` is sent when all its writes have answered and every
/// earlier shot's has been sent, so the events keep shot order; none is sent after a cancel.
struct ShotWriter<'a> {
    /// The items `execute_recording` copies, in its order.
    items: Vec<&'a rawstride_ingest::PlanItem>,
    /// [`copy_shots`] of the plan.
    shots: Vec<Range<usize>>,
    /// The first shot not finished yet.
    next_shot: usize,
    options: &'a rawstride_ingest::Options,
    /// The import's metadata template (ADR 0017 U13-Q6, T294); `None` when there is none or its
    /// `fields` are empty, so no backend is started.
    template: Option<TemplateFile>,
    runtime: IptcRuntime<'a>,
    /// Set when the journal is missing or ExifTool cannot be used: listed once, and no template is
    /// written to any later shot of this import.
    writes_stopped: bool,
    /// Set when a cancel was seen: nothing more is done for this shot or any later one.
    cancelled: bool,
    iptc_errors: Vec<String>,
    /// One line for each notice of the template's writes, in the order they answered.
    template_notices: Vec<String>,
    /// One line for each write that kept another program's version of the sidecar.
    kept_versions: Vec<String>,
    /// The lines of the writes' notes.
    note: NoteLines,
    /// The images whose writes have answered, by their path below the destination and the backup,
    /// each once: whether something was left, and whether a write failed.
    answered_images: HashMap<PathBuf, ImageAnswer>,
    /// With more than one write process: the pool, once the first write was given (T268).
    pool: Option<WritePool<TemplateAnswer>>,
    /// Each write given to the pool and not answered: its shot's number and its target.
    tickets: HashMap<Ticket, (usize, PathBuf)>,
    /// The finished shots not yet placed, in shot order.
    held: VecDeque<HeldShot>,
    /// The number of the next finished shot.
    next_number: usize,
}

impl<'a> ShotWriter<'a> {
    fn new(
        plan: &'a rawstride_ingest::Plan,
        options: &'a rawstride_ingest::Options,
        template: Option<TemplateFile>,
        runtime: IptcRuntime<'a>,
    ) -> Self {
        Self {
            items: plan
                .items
                .iter()
                .filter(|item| item.to_dest || item.to_backup)
                .collect(),
            shots: copy_shots(plan),
            next_shot: 0,
            options,
            template: template.filter(|template| !template.fields.is_empty()),
            runtime,
            writes_stopped: false,
            cancelled: false,
            iptc_errors: Vec::new(),
            template_notices: Vec::new(),
            kept_versions: Vec::new(),
            note: NoteLines::default(),
            answered_images: HashMap::new(),
            pool: None,
            tickets: HashMap::new(),
            held: VecDeque::new(),
            next_number: 0,
        }
    }

    /// Whether the template's writes go to a pool (more than one write process, T268).
    fn pooled(&self) -> bool {
        self.runtime.write.write_processes > 1
    }

    /// Called after `execute_recording`'s progress call with `files_done`; finishes every shot
    /// whose last item that was. With a pool it first takes the answers waiting, and then places
    /// the shots that are ready.
    fn file_done(&mut self, files_done: usize) {
        let pooled = self.pooled();
        if pooled {
            self.cancel_seen();
            self.take_answers();
        }
        while let Some(range) = self.shots.get(self.next_shot).cloned() {
            if range.end > files_done {
                break;
            }
            self.next_shot += 1;
            if pooled {
                self.finish_shot_pooled(range);
            } else {
                self.finish_shot(range);
            }
        }
        if pooled {
            self.place_ready();
        }
    }

    /// The template's failures, its notices, the versions it kept and whether a cancel was seen.
    /// With a pool it first waits until every write given has answered or was discarded (a cancel seen meanwhile
    /// discards the writes not started), placing the shots that become ready unless a cancel was
    /// seen. When no pool was started (nothing was given to write), it does what it does with one
    /// process: a cancel after the last progress call is not counted, and the shots, which had no
    /// writes to wait for, were placed at the progress calls.
    fn finish(mut self) -> TemplateWrites {
        if self.pooled() && self.pool.is_some() {
            self.wait_for_writes();
        }
        let images = self.answered_images.values();
        let run = LeftInRun {
            left: images.clone().filter(|image| image.is_left).count(),
            failed: images
                .clone()
                .filter(|image| image.is_failed && !image.is_left)
                .count(),
            total: images.count(),
        };
        let left_count = run
            .to_tell()
            .map(|(incomplete, total)| not_complete_count_text(incomplete, total));
        if let Some(text) = &left_count {
            let _ = self
                .runtime
                .events
                .send(ImportEvent::LeftCount { text: text.clone() });
        }
        TemplateWrites {
            iptc_errors: self.iptc_errors,
            template_notices: self.template_notices,
            kept_versions: self.kept_versions,
            note: self.note,
            left_count,
            cancelled: self.cancelled,
        }
    }

    /// Whether a cancel was seen. When it is seen first, the pool's writes not started are
    /// discarded; the started ones finish.
    fn cancel_seen(&mut self) -> bool {
        if !self.cancelled && self.runtime.cancel.load(Ordering::Relaxed) {
            self.cancelled = true;
            if let Some(pool) = self.pool.as_ref() {
                pool.discard();
            }
        }
        self.cancelled
    }

    /// Takes every answer of the pool that is waiting, without blocking.
    fn take_answers(&mut self) {
        while let Some(answer) = self.pool.as_mut().and_then(WritePool::try_answer) {
            self.answered(answer);
        }
    }

    /// Waits for the pool's answers until none is outstanding.
    fn wait_for_writes(&mut self) {
        loop {
            self.cancel_seen();
            let answer = match self.pool.as_mut() {
                Some(pool) if pool.outstanding() > 0 => pool.answer_timeout(ANSWER_WAIT),
                _ => break,
            };
            if let Some(answer) = answer {
                self.answered(answer);
            }
            self.place_ready();
        }
        self.place_ready();
    }

    /// One answer of the pool, mapped to the lines a write on the import's thread gives
    /// ([`ShotWriter::write_template`]); a discarded write adds no line.
    fn answered(&mut self, (ticket, answer): (Ticket, JobAnswer<TemplateAnswer>)) {
        let Some((number, target)) = self.tickets.remove(&ticket) else {
            return;
        };
        let file = file_name(&target);
        match answer {
            JobAnswer::Done(Ok((report, note))) => self.written(&target, &report, note.as_ref()),
            JobAnswer::Discarded => {}
            JobAnswer::Done(Err(text)) | JobAnswer::Lost(text) => {
                self.image_answered(&target).is_failed = true;
                self.iptc_errors.push(format!("{file}: {text}"));
            }
            JobAnswer::TooOld(Ok(version)) => {
                self.stop_writes(exiftool_too_old_text(&file, version));
            }
            JobAnswer::TooOld(Err(text)) | JobAnswer::StartFailed(text) => {
                self.stop_writes(format!("{file}: {text}"));
            }
        }
        if let Some(shot) = self.held.iter_mut().find(|shot| shot.number == number) {
            shot.waiting = shot.waiting.saturating_sub(1);
        }
    }

    /// What is known of the image whose file is `target`.
    fn image_answered(&mut self, target: &Path) -> &mut ImageAnswer {
        let folders = [Some(&self.options.dest), self.options.backup.as_ref()];
        let below = folders
            .into_iter()
            .flatten()
            .find_map(|folder| target.strip_prefix(folder).ok());
        let image = below.unwrap_or(target).to_path_buf();
        self.answered_images.entry(image).or_default()
    }

    /// Lists the version a write to `target` kept and what its note says, which are also told at
    /// once, and each of its notices (U13-Q19).
    fn written(&mut self, target: &Path, report: &EditReport, note: Option<&WriteNote>) {
        let file = &file_name(target);
        let mut tell = note.map_or(Vec::new(), |note| note.to_tell(&report.notices));
        let image = self.image_answered(target);
        image.is_left |= tell.iter().any(ToTell::is_unsaved);
        tell.retain(|told| !image.told.contains(told));
        image.told.extend(tell.iter().cloned());
        if let Some(kept) = report.report.kept() {
            let text = template_version_kept_text(file, &file_name(kept));
            let _ = self
                .runtime
                .events
                .send(ImportEvent::VersionKept { text: text.clone() });
            self.kept_versions.push(text);
        }
        let lines = NoteLines::of(Some(file), &tell);
        if !lines.is_empty() {
            let _ = self.runtime.events.send(ImportEvent::SaveNote {
                lines: lines.clone(),
            });
            self.note.append(lines);
        }
        self.template_notices.extend(
            report
                .notices
                .iter()
                .map(|notice| template_notice_text(file, notice)),
        );
    }

    /// ExifTool cannot be used: `line` is listed once (later such answers add none), the writes
    /// not started are discarded and no later shot gets the template; the shots are still placed.
    fn stop_writes(&mut self, line: String) {
        if self.writes_stopped {
            return;
        }
        self.iptc_errors.push(line);
        self.writes_stopped = true;
        if let Some(pool) = self.pool.as_ref() {
            pool.discard();
        }
    }

    /// Sends `Placed` for the held shots at the front whose writes have all answered, in shot
    /// order; nothing after a cancel.
    fn place_ready(&mut self) {
        if self.cancel_seen() {
            return;
        }
        while self.held.front().is_some_and(|shot| shot.waiting == 0) {
            let Some(shot) = self.held.pop_front() else {
                break;
            };
            if !shot.placed.is_empty() {
                let _ = self.runtime.events.send(ImportEvent::Placed {
                    id: self.runtime.id,
                    images: shot.placed,
                });
            }
        }
    }

    /// [`ShotWriter::finish_shot`] with a pool: gives the shot's template writes to the pool and
    /// holds the shot until they have answered.
    fn finish_shot_pooled(&mut self, range: Range<usize>) {
        if self.cancel_seen() {
            return;
        }
        let Some(items) = self.items.get(range) else {
            return;
        };
        let targets = shot_targets(items, self.options);
        let number = self.next_number;
        self.next_number += 1;
        let mut waiting = 0;
        if self.template.is_some() {
            for target in &targets.writes {
                if self.writes_stopped || self.cancel_seen() {
                    break;
                }
                if self.submit_template(number, target) {
                    waiting += 1;
                }
            }
        }
        if self.cancelled {
            return;
        }
        self.held.push_back(HeldShot {
            number,
            placed: targets.placed,
            waiting,
        });
    }

    /// Gives the template's write to one target of shot `number` to the pool, starting the pool
    /// first if needed; whether it was given. Without the journal, or when the pool cannot be
    /// started, one line is listed and no later write is given, as in
    /// [`ShotWriter::write_template`].
    fn submit_template(&mut self, number: usize, target: &Path) -> bool {
        let Some(template) = self.template.as_ref() else {
            return false;
        };
        // Without the journal nothing may be written (§9.5); listed once, as a failed start.
        let Some(journal) = self.runtime.write.journal.as_ref() else {
            self.iptc_errors.push(format!(
                "{}: {}",
                file_name(target),
                write_reason_text(&WriteReason::NoJournal)
            ));
            self.writes_stopped = true;
            return false;
        };
        let template = template.clone();
        let journal = journal.clone();
        if self.pool.is_none() {
            let processes = self.runtime.write.write_processes;
            let started =
                WritePool::start_with_backend(Arc::clone(&self.runtime.write.backend), processes);
            match started {
                Ok(pool) => self.pool = Some(pool),
                Err(error) => {
                    self.iptc_errors
                        .push(format!("{}: {error}", file_name(target)));
                    self.writes_stopped = true;
                    return false;
                }
            }
        }
        let Some(pool) = self.pool.as_mut() else {
            return false;
        };
        let image = target.to_path_buf();
        let options = self.runtime.options;
        let checks = Arc::clone(&self.runtime.write.checks);
        // §9.5: the template is written to the verified copy with the safe write.
        let ticket = pool.submit(
            write_key(target),
            Box::new(move |tool: &mut dyn MetadataBackend| {
                let written = tool
                    .apply_template_file_safely(&image, &template, &options, &*checks, &journal);
                // As in [`ShotWriter::write_template`].
                let note = tool.take_write_note();
                written
                    .map(|report| (report, note))
                    .map_err(|error| template_failure_reason(&error))
            }),
        );
        self.tickets.insert(ticket, (number, target.to_path_buf()));
        true
    }

    fn finish_shot(&mut self, range: Range<usize>) {
        if self.cancel_seen() {
            return;
        }
        let Some(items) = self.items.get(range) else {
            return;
        };
        let targets = shot_targets(items, self.options);
        if self.template.is_some() {
            for target in &targets.writes {
                if self.writes_stopped {
                    break;
                }
                if self.cancel_seen() {
                    return;
                }
                self.write_template(target);
            }
        }
        if !targets.placed.is_empty() {
            let _ = self.runtime.events.send(ImportEvent::Placed {
                id: self.runtime.id,
                images: targets.placed,
            });
        }
    }

    /// Writes the template to one target with the safe write (§9.5); a failure is one line in
    /// `iptc_errors`, each notice of the write one line in `template_notices`.
    fn write_template(&mut self, target: &Path) {
        let Some(template) = self.template.as_ref() else {
            return;
        };
        // Without the journal nothing may be written (§9.5); listed once, as a failed start.
        let Some(journal) = self.runtime.write.journal.as_ref() else {
            self.iptc_errors.push(format!(
                "{}: {}",
                file_name(target),
                write_reason_text(&WriteReason::NoJournal)
            ));
            self.writes_stopped = true;
            return;
        };
        if self.runtime.backend_instance.is_none() {
            let mut tool = match self.runtime.write.backend.start() {
                Ok(tool) => tool,
                Err(error) => {
                    self.iptc_errors
                        .push(format!("{}: {error}", file_name(target)));
                    self.writes_stopped = true;
                    return;
                }
            };
            // §11, D9 (T101): an ExifTool older than 13.64, or one whose version cannot be read,
            // does not write the template. It is listed once, as a failed start, and not kept, so
            // the next import starts and asks again; the copied files stay.
            match tool.version() {
                Ok(version) if version >= MIN_EXIFTOOL_VERSION => {
                    *self.runtime.backend_instance = Some(tool);
                }
                Ok(version) => {
                    self.iptc_errors
                        .push(exiftool_too_old_text(&file_name(target), version));
                    self.writes_stopped = true;
                    return;
                }
                Err(error) => {
                    self.iptc_errors
                        .push(format!("{}: {error}", file_name(target)));
                    self.writes_stopped = true;
                    return;
                }
            }
        }
        let Some(tool) = self.runtime.backend_instance.as_mut() else {
            self.iptc_errors
                .push(exiftool_unavailable_text(&file_name(target)));
            self.writes_stopped = true;
            return;
        };
        // §9.5: the template is written to the verified copy with the safe write.
        let written = tool.apply_template_file_safely(
            target,
            template,
            &self.runtime.options,
            &*self.runtime.write.checks,
            journal,
        );
        // Taken also after a failure, so that the next write's is never this one's.
        let note = tool.take_write_note();
        // The next write starts a fresh instance if this one broke.
        if tool.is_broken() {
            *self.runtime.backend_instance = None;
        }
        match written {
            Ok(report) => self.written(target, &report, note.as_ref()),
            Err(error) => {
                self.iptc_errors.push(format!(
                    "{}: {}",
                    file_name(target),
                    template_failure_reason(&error)
                ));
                self.image_answered(target).is_failed = true;
            }
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[cfg(windows)]
    use rawstride_metadata::ExifTool;
    use rawstride_metadata::edit::{Edit, EditError};
    use rawstride_metadata::iim::Fallback;
    use rawstride_metadata::read::MetadataRead;
    use rawstride_metadata::safe_write::{
        Meanwhile, NoImageCheck, OriginalState, SafeWriteError, Stage, WriteReport,
    };
    use rawstride_metadata::{
        CameraData, CaptureTimeChange, CaptureTimeReport, FocusPoint, FolderValues, RatingChange,
        ToolVersion,
    };
    use std::fs;
    use std::io::Write as _;

    /// The small baseline JPEG of `rawstride-thumbcache`, shared as `rawstride-imagecheck` and `rawstride-libjpeg` do.
    #[cfg(windows)]
    #[path = "../../../../rawstride-thumbcache/src/jpeg_fixture.rs"]
    mod jpeg_fixture;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    /// Removes `path`, a folder or file the test made itself. The program's threads and ExifTool
    /// can keep a file open for a moment after the test has dropped them, so a removal that fails is
    /// tried again. The time limit, far above the 2 s ExifTool gets to end, only stops a removal that
    /// would never end; the test then says what is left and does not fail, since this also runs while
    /// a failed test unwinds.
    pub(crate) fn remove_when_closed(path: &Path) {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let removed = if path.is_dir() {
                std::fs::remove_dir_all(path)
            } else {
                std::fs::remove_file(path)
            };
            let error = match removed {
                Ok(()) => return,
                Err(error) => error,
            };
            if matches!(path.try_exists(), Ok(false)) {
                return;
            }
            if Instant::now() >= deadline {
                // Not `eprintln!`: its text is hidden when the test passes.
                let _ = writeln!(
                    std::io::stderr(),
                    "a test could not remove {}: {error}",
                    path.display()
                );
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

    struct TempDirs {
        root: PathBuf,
        source: PathBuf,
        dest: PathBuf,
    }

    impl TempDirs {
        fn new(tag: &str) -> Self {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "rawstride-import-worker-{tag}-{}-{id}",
                std::process::id()
            ));
            let source = root.join("source");
            let dest = root.join("destination");
            fs::create_dir_all(&source)
                .unwrap_or_else(|error| panic!("could not create {}: {error}", source.display()));
            Self { root, source, dest }
        }

        fn write_image(&self, name: &str, bytes: &[u8]) {
            let folder = self.source.join("DCIM").join("100TEST");
            fs::create_dir_all(&folder)
                .unwrap_or_else(|error| panic!("could not create {}: {error}", folder.display()));
            fs::write(folder.join(name), bytes)
                .unwrap_or_else(|error| panic!("could not write image: {error}"));
        }

        fn options(&self, folder: &str) -> rawstride_ingest::Options {
            rawstride_ingest::Options {
                dest: self.dest.clone(),
                backup: None,
                folder: rawstride_ingest::Template::parse(folder).unwrap(),
                name: rawstride_ingest::Template::parse("{name}").unwrap(),
                job: "Test".into(),
                first_seq: 1,
            }
        }

        fn form(&self, folder: &str) -> ImportForm {
            ImportForm {
                source: self.source.to_string_lossy().into_owned(),
                dest: self.dest.to_string_lossy().into_owned(),
                folder: folder.to_string(),
                name: "{name}".to_string(),
                incremental: false,
                ..ImportForm::default()
            }
        }
    }

    impl Drop for TempDirs {
        fn drop(&mut self) {
            remove_when_closed(&self.root);
        }
    }

    /// A temporary write journal (T91) in the test's own folder, removed with it.
    fn test_journal(dirs: &TempDirs) -> Journal {
        let folder = dirs.root.join("journal");
        Journal::open(&folder)
            .unwrap_or_else(|error| panic!("could not open {}: {error}", folder.display()))
    }

    /// The files in `folder` and below, as paths relative to it.
    fn files_below(folder: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let mut folders = vec![folder.to_path_buf()];
        while let Some(current) = folders.pop() {
            for entry in fs::read_dir(&current).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    files.push(path.strip_prefix(folder).unwrap().to_path_buf());
                }
            }
        }
        files.sort();
        files
    }

    fn next_event(worker: &ImportWorker) -> ImportEvent {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match worker.try_recv() {
                Ok(event) => return event,
                Err(TryRecvError::Disconnected) => panic!("worker disconnected unexpectedly"),
                Err(TryRecvError::Empty) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(TryRecvError::Empty) => panic!("worker did not answer in time"),
            }
        }
    }

    fn done_event(worker: &ImportWorker, id: RequestId) -> ImportDone {
        loop {
            match next_event(worker) {
                ImportEvent::Progress { id: event_id, .. }
                | ImportEvent::Planned { id: event_id, .. }
                | ImportEvent::Placed { id: event_id, .. } => assert_eq!(event_id, id),
                ImportEvent::Ejecting { id: event_id } => {
                    panic!("unexpected ejection event for request {event_id}")
                }
                ImportEvent::Done { id: event_id, done } => {
                    assert_eq!(event_id, id);
                    return done;
                }
                ImportEvent::Previewed { .. } => panic!("unexpected preview event"),
                ImportEvent::Cards { .. } => panic!("unexpected cards event"),
                ImportEvent::VersionKept { text } => panic!("unexpected kept version: {text}"),
                event @ (ImportEvent::SaveNote { .. } | ImportEvent::LeftCount { .. }) => {
                    panic!("nothing was left or kept: {event:?}")
                }
            }
        }
    }

    #[test]
    fn preview_reports_counts_and_rescan_controls_cache_reuse() {
        let dirs = TempDirs::new("preview-cache");
        dirs.write_image("A001.ARW", b"first image");
        let mut worker =
            ImportWorker::start(Some(test_journal(&dirs)), Arc::new(NoImageCheck)).unwrap();

        let id = worker.preview(dirs.form(""), false).unwrap();
        match next_event(&worker) {
            ImportEvent::Previewed {
                id: event_id,
                result: Ok(preview),
            } => {
                assert_eq!(event_id, id);
                assert_eq!((preview.shots, preview.files_to_copy), (1, 1));
            }
            event => panic!("unexpected preview result: {event:?}"),
        }

        dirs.write_image("A002.ARW", b"second image");
        let cached_id = worker.preview(dirs.form(""), false).unwrap();
        match next_event(&worker) {
            ImportEvent::Previewed {
                id,
                result: Ok(preview),
            } => {
                assert_eq!(id, cached_id);
                assert_eq!(preview.shots, 1);
            }
            event => panic!("unexpected cached preview: {event:?}"),
        }

        let rescan_id = worker.preview(dirs.form(""), true).unwrap();
        match next_event(&worker) {
            ImportEvent::Previewed {
                id,
                result: Ok(preview),
            } => {
                assert_eq!(id, rescan_id);
                assert_eq!(preview.shots, 2);
            }
            event => panic!("unexpected rescanned preview: {event:?}"),
        }
    }

    #[test]
    fn run_copies_reports_progress_and_summarizes_destination_folders() {
        let dirs = TempDirs::new("run");
        dirs.write_image("A001.ARW", b"image bytes");
        let mut worker =
            ImportWorker::start(Some(test_journal(&dirs)), Arc::new(NoImageCheck)).unwrap();
        let options = dirs.options("imported");

        let id = worker
            .run(dirs.form("imported"), EditOptions::default(), None)
            .unwrap();
        let mut progress_count = 0;
        let done = loop {
            match next_event(&worker) {
                ImportEvent::Progress {
                    id: event_id,
                    progress,
                } => {
                    assert_eq!(event_id, id);
                    assert_eq!(progress.files_total, 1);
                    progress_count += 1;
                }
                ImportEvent::Planned { id: event_id, .. }
                | ImportEvent::Placed { id: event_id, .. } => assert_eq!(event_id, id),
                ImportEvent::Ejecting { id: event_id } => {
                    panic!("unexpected ejection event for request {event_id}")
                }
                ImportEvent::Done { id: event_id, done } => {
                    assert_eq!(event_id, id);
                    break done;
                }
                ImportEvent::Previewed { .. } => panic!("unexpected preview event"),
                ImportEvent::Cards { .. } => panic!("unexpected cards event"),
                ImportEvent::VersionKept { text } => panic!("unexpected kept version: {text}"),
                event @ (ImportEvent::SaveNote { .. } | ImportEvent::LeftCount { .. }) => {
                    panic!("nothing was left or kept: {event:?}")
                }
            }
        };

        assert_eq!(progress_count, 1);
        assert_eq!((done.copied, done.present, done.bytes), (1, 0, 11));
        assert!(done.failed.is_empty());
        assert!(!done.cancelled);
        assert!(done.eject.is_none());
        assert!(done.error.is_none());
        assert_eq!(
            done.folders,
            vec![(
                options.dest.join("imported").to_string_lossy().into_owned(),
                1
            )]
        );
        assert_eq!(
            fs::read(options.dest.join("imported").join("A001.ARW")).unwrap(),
            b"image bytes"
        );
    }

    #[test]
    fn subsequent_run_reports_files_already_present() {
        let dirs = TempDirs::new("present");
        dirs.write_image("A001.ARW", b"image bytes");
        let mut worker =
            ImportWorker::start(Some(test_journal(&dirs)), Arc::new(NoImageCheck)).unwrap();

        let first = worker
            .run(dirs.form("imported"), EditOptions::default(), None)
            .unwrap();
        let first_done = done_event(&worker, first);
        assert_eq!(first_done.copied, 1);

        let second = worker
            .run(dirs.form("imported"), EditOptions::default(), None)
            .unwrap();
        let second_done = done_event(&worker, second);
        assert_eq!((second_done.copied, second_done.present), (0, 1));
    }

    #[test]
    fn missing_source_returns_validation_error() {
        let dirs = TempDirs::new("missing");
        let missing = dirs.root.join("missing");
        let mut worker =
            ImportWorker::start(Some(test_journal(&dirs)), Arc::new(NoImageCheck)).unwrap();
        let mut form = dirs.form("");
        form.source = missing.to_string_lossy().into_owned();
        let id = worker.preview(form, true).unwrap();

        match next_event(&worker) {
            ImportEvent::Previewed {
                id: event_id,
                result: Err(error),
            } => {
                assert_eq!(event_id, id);
                assert_eq!(error.field, Field::Source);
                assert_eq!(
                    error.message,
                    format!("The source {} does not exist.", missing.display())
                );
            }
            event => panic!("unexpected missing-source event: {event:?}"),
        }
    }

    #[test]
    fn invalid_form_returns_destination_error_from_preview() {
        let dirs = TempDirs::new("invalid-preview");
        let mut worker =
            ImportWorker::start(Some(test_journal(&dirs)), Arc::new(NoImageCheck)).unwrap();
        let mut form = dirs.form("");
        form.dest.clear();
        let id = worker.preview(form, true).unwrap();

        match next_event(&worker) {
            ImportEvent::Previewed {
                id: event_id,
                result: Err(error),
            } => {
                assert_eq!(event_id, id);
                assert_eq!(error.field, Field::Dest);
                assert_eq!(error.message, "Choose a destination.");
            }
            event => panic!("unexpected invalid preview event: {event:?}"),
        }
    }

    #[test]
    fn invalid_run_finishes_with_validation_error_without_copying() {
        let dirs = TempDirs::new("invalid-run");
        dirs.write_image("A001.ARW", b"image bytes");
        let mut worker =
            ImportWorker::start(Some(test_journal(&dirs)), Arc::new(NoImageCheck)).unwrap();
        let mut form = dirs.form("");
        form.dest.clear();
        let id = worker.run(form, EditOptions::default(), None).unwrap();

        let done = done_event(&worker, id);
        assert_eq!(done.error.as_deref(), Some("Choose a destination."));
        assert_eq!(done.copied, 0);
        assert!(!dirs.dest.exists());
    }

    /// T294 (was `empty_iptc_template_does_not_start_exiftool`): no template, and a template whose
    /// `fields` are empty, each start no ExifTool (a missing one would be listed) and give no
    /// IPTC error and no notice.
    #[test]
    fn no_template_and_an_empty_template_do_not_start_exiftool() {
        for (tag, template) in [
            ("no-template", None),
            ("empty-template", Some(TemplateFile::default())),
        ] {
            let dirs = TempDirs::new(tag);
            dirs.write_image("A001.ARW", b"image bytes");
            let missing_exiftool = dirs
                .root
                .join("missing-exiftool")
                .to_string_lossy()
                .into_owned();
            let mut worker = ImportWorker::start_with_exiftool(
                &missing_exiftool,
                Some(test_journal(&dirs)),
                Arc::new(NoImageCheck),
            )
            .unwrap();
            let id = worker
                .run(dirs.form(""), EditOptions::default(), template)
                .unwrap();

            let done = done_event(&worker, id);
            assert_eq!(done.copied, 1, "{tag}");
            assert!(done.iptc_errors.is_empty(), "{tag}: {:?}", done.iptc_errors);
            assert!(
                done.template_notices.is_empty(),
                "{tag}: {:?}",
                done.template_notices
            );
            assert!(dirs.dest.join("A001.ARW").exists(), "{tag}");
        }
    }

    #[test]
    fn unavailable_exiftool_reports_one_iptc_error_after_copying() {
        let dirs = TempDirs::new("iptc-start-error");
        dirs.write_image("A001.ARW", b"image bytes");
        let missing_exiftool = dirs
            .root
            .join("missing-exiftool")
            .to_string_lossy()
            .into_owned();
        let mut worker = ImportWorker::start_with_exiftool(
            &missing_exiftool,
            Some(test_journal(&dirs)),
            Arc::new(NoImageCheck),
        )
        .unwrap();
        let form = dirs.form("");
        let id = worker
            .run(form, EditOptions::default(), Some(creator_template()))
            .unwrap();

        let done = done_event(&worker, id);
        assert_eq!(done.copied, 1);
        assert!(done.failed.is_empty());
        assert_eq!(done.iptc_errors.len(), 1);
        assert!(
            done.iptc_errors[0].starts_with("A001.ARW: ExifTool: could not start "),
            "{:?}",
            done.iptc_errors
        );
        assert!(dirs.dest.join("A001.ARW").exists());
    }

    /// The test name of [`fake_exiftool_entry`], for libtest's `--exact` filter.
    const FAKE_ENTRY: &str = "import_worker::tests::fake_exiftool_entry";
    const FAKE_MODE_PREFIX: &str = "fake-exiftool-version=";

    /// The leading arguments that make this test program a fake ExifTool answering `-ver` with
    /// `version` (the pattern of `rawstride-metadata`'s `test_support`, T101). Everything after `--` is
    /// a test-name filter for libtest, including the `-stay_open True -@ -` that
    /// `ExifTool::start_with` appends; only `FAKE_ENTRY` matches.
    fn fake_exiftool_args(version: &str) -> Vec<String> {
        vec![
            "--ignored".into(),
            "--exact".into(),
            "--test-threads=1".into(),
            "--quiet".into(),
            "--".into(),
            FAKE_ENTRY.into(),
            format!("{FAKE_MODE_PREFIX}{version}"),
        ]
    }

    /// T268: the fake appends the file of each command but `-ver` (its last argument not starting
    /// with `-`) as one line to the file named after this prefix.
    const FAKE_LOG_PREFIX: &str = "fake-exiftool-log=";
    /// T268: the fake holds back its answer to a command naming a file with [`HOLD_MARKER`] until
    /// the file named after this prefix exists (at most a minute).
    const FAKE_HOLD_PREFIX: &str = "fake-exiftool-hold-until=";
    /// T268: the mark in a file name whose commands the fake holds back.
    const HOLD_MARKER: &str = "pwhold";

    /// [`fake_exiftool_args`] for a fake that logs each command's file to `log` and holds back
    /// commands for files with [`HOLD_MARKER`] until `hold_until` exists (T268).
    fn fake_exiftool_args_observed(version: &str, log: &Path, hold_until: &Path) -> Vec<String> {
        let mut args = fake_exiftool_args(version);
        args.push(format!("{FAKE_LOG_PREFIX}{}", log.display()));
        args.push(format!("{FAKE_HOLD_PREFIX}{}", hold_until.display()));
        args
    }

    /// The fake ExifTool started by the tests below: speaks the `-stay_open` protocol, answers
    /// `-ver` with the version of its arguments and every other command with "1 image files
    /// updated"; with [`FAKE_LOG_PREFIX`] and [`FAKE_HOLD_PREFIX`] it also logs and holds back
    /// commands (T268).
    #[test]
    #[ignore = "helper process for other tests; they start it, it is not a test itself"]
    fn fake_exiftool_entry() {
        use std::io::{BufRead, Write};

        let Some(version) =
            std::env::args().find_map(|arg| arg.strip_prefix(FAKE_MODE_PREFIX).map(str::to_owned))
        else {
            return;
        };
        let path_after = |prefix: &str| {
            std::env::args().find_map(|arg| arg.strip_prefix(prefix).map(PathBuf::from))
        };
        let log = path_after(FAKE_LOG_PREFIX);
        let hold_until = path_after(FAKE_HOLD_PREFIX);
        // Write through the raw handle: libtest only captures the print! macros.
        let mut out = std::io::stdout();
        let mut asks_version = false;
        let mut command: Vec<String> = Vec::new();
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if line == "False" {
                break;
            }
            if line == "-ver" {
                asks_version = true;
            }
            let Some(seq) = line.strip_prefix("-execute") else {
                command.push(line);
                continue;
            };
            let args = std::mem::take(&mut command);
            if !asks_version {
                if let Some(log) = &log
                    && let Some(file) = args.iter().rev().find(|arg| !arg.starts_with('-'))
                {
                    let mut logged = fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(log)
                        .unwrap();
                    logged.write_all(format!("{file}\n").as_bytes()).unwrap();
                }
                if let Some(hold_until) = &hold_until
                    && args.iter().any(|arg| arg.contains(HOLD_MARKER))
                {
                    let deadline = Instant::now() + Duration::from_secs(60);
                    while !hold_until.exists() && Instant::now() < deadline {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
            }
            let answer = if std::mem::take(&mut asks_version) {
                format!("{version}\n{{ready{seq}}}\n")
            } else {
                format!("    1 image files updated\n{{ready{seq}}}\n")
            };
            // As ExifTool: what `-echo4` asks for, on standard error before the ready marker.
            let stderr_end: String = args
                .windows(2)
                .filter(|pair| pair[0] == "-echo4")
                .map(|pair| format!("{}\n", pair[1]))
                .collect();
            if std::io::stderr()
                .write_all(stderr_end.as_bytes())
                .and_then(|()| out.write_all(answer.as_bytes()))
                .and_then(|()| out.flush())
                .is_err()
            {
                break;
            }
        }
        std::process::exit(0);
    }

    /// ADR 0007 §11, D9 (T101): an ExifTool that answers `-ver` with 12.40 writes no template;
    /// one line names its version, and the copied file stays as it was.
    #[test]
    fn a_too_old_exiftool_lists_one_line_and_writes_nothing() {
        let dirs = TempDirs::new("iptc-old-exiftool");
        dirs.write_image("A001.jpg", b"image bytes");
        let program = std::env::current_exe().unwrap();
        let args = fake_exiftool_args("12.40");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut worker = ImportWorker::start_with_exiftool_args(
            &program.to_string_lossy(),
            &args,
            Some(test_journal(&dirs)),
            Arc::new(NoImageCheck),
        )
        .unwrap();
        let form = dirs.form("");
        let id = worker
            .run(form, EditOptions::default(), Some(creator_template()))
            .unwrap();

        let done = done_event(&worker, id);
        assert_eq!(done.copied, 1);
        assert!(done.failed.is_empty());
        assert_eq!(
            done.iptc_errors,
            ["A001.jpg: ExifTool 12.40 is too old (at least 13.64 is needed)"]
        );
        assert_eq!(
            fs::read(dirs.dest.join("A001.jpg")).unwrap(),
            b"image bytes"
        );
        assert_eq!(files_below(&dirs.dest), [PathBuf::from("A001.jpg")]);
    }

    #[test]
    fn without_a_journal_the_template_is_not_written() {
        let dirs = TempDirs::new("iptc-no-journal");
        dirs.write_image("A001.jpg", b"image bytes");
        let missing_exiftool = dirs
            .root
            .join("missing-exiftool")
            .to_string_lossy()
            .into_owned();
        let mut worker =
            ImportWorker::start_with_exiftool(&missing_exiftool, None, Arc::new(NoImageCheck))
                .unwrap();
        let form = dirs.form("");
        let id = worker
            .run(form, EditOptions::default(), Some(creator_template()))
            .unwrap();

        let done = done_event(&worker, id);
        assert_eq!(done.copied, 1);
        assert_eq!(
            done.iptc_errors,
            ["A001.jpg: the write log could not be opened"]
        );
        assert_eq!(
            fs::read(dirs.dest.join("A001.jpg")).unwrap(),
            b"image bytes"
        );
        assert_eq!(files_below(&dirs.dest), [PathBuf::from("A001.jpg")]);
    }

    /// Needs ExifTool on PATH (the import worker starts `exiftool`); fails with an explanation
    /// when it is missing (docs/TESTING.md §4.5). The safe write uses Windows file operations.
    #[cfg(windows)]
    #[test]
    fn the_template_is_written_safely_to_an_imported_jpeg() {
        let mut exiftool = ExifTool::start()
            .and_then(|mut tool| tool.execute(&["-ver".to_string()]).map(|_| tool))
            .unwrap_or_else(|error| {
                panic!(
                    "ExifTool is required for this test but `exiftool` on PATH does not answer: \
                     {error}. Install ExifTool (docs/TESTING.md §4.5)."
                )
            });
        let dirs = TempDirs::new("iptc-safe-jpeg");
        dirs.write_image("A001.jpg", jpeg_fixture::SMALL);
        let journal_folder = dirs.root.join("journal");
        let journal = Journal::open(&journal_folder).unwrap();
        let mut worker = ImportWorker::start(Some(journal), Arc::new(NoImageCheck)).unwrap();
        let form = dirs.form("");
        let id = worker
            .run(form, EditOptions::default(), Some(creator_template()))
            .unwrap();

        let done = done_event(&worker, id);
        assert_eq!(done.copied, 1);
        assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
        let image = dirs.dest.join("A001.jpg");
        let read = exiftool
            .read_metadata(&image, rawstride_metadata::iim::Fallback::Windows1252)
            .unwrap();
        assert_eq!(
            read.reconciled
                .metadata
                .get("dc:creator")
                .map(|stored| stored.value.clone()),
            Some(rawstride_metadata::value::Value::List(vec![
                "Fotograf".to_string()
            ]))
        );
        let files = files_below(&dirs.dest);
        assert_eq!(files, [PathBuf::from("A001.jpg")]);
        assert!(
            !files
                .iter()
                .any(|file| file.to_string_lossy().contains("pwtmp")),
            "{files:?}"
        );
        assert_eq!(files_below(&journal_folder), Vec::<PathBuf>::new());
    }

    /// ExifTool on PATH for the tests below, or a failure with an explanation (docs/TESTING.md
    /// §4.5).
    #[cfg(windows)]
    fn required_exiftool() -> ExifTool {
        ExifTool::start()
            .and_then(|mut tool| tool.execute(&["-ver".to_string()]).map(|_| tool))
            .unwrap_or_else(|error| {
                panic!(
                    "ExifTool is required for this test but `exiftool` on PATH does not answer: \
                     {error}. Install ExifTool (docs/TESTING.md §4.5)."
                )
            })
    }

    /// Writes the JPEG fixture to the card as `A001.jpg` with `tags` already in it, written by
    /// ExifTool before the import.
    #[cfg(windows)]
    fn write_jpeg_with(dirs: &TempDirs, exiftool: &mut ExifTool, tags: &[&str]) {
        dirs.write_image("A001.jpg", jpeg_fixture::SMALL);
        let image = dirs.source.join("DCIM").join("100TEST").join("A001.jpg");
        let mut args: Vec<String> = tags.iter().map(|tag| tag.to_string()).collect();
        args.push("-overwrite_original".to_string());
        args.push(image.to_string_lossy().into_owned());
        let output = exiftool.execute(&args).unwrap();
        assert!(output.contains("1 image files updated"), "{output}");
    }

    /// Imports the card of `dirs` with `template` and the write journal of `dirs`, and reads the
    /// imported `A001.jpg` back.
    #[cfg(windows)]
    fn import_and_read(
        dirs: &TempDirs,
        exiftool: &mut ExifTool,
        template: TemplateFile,
    ) -> rawstride_metadata::read::MetadataRead {
        let journal = Journal::open(&dirs.root.join("journal")).unwrap();
        let mut worker = ImportWorker::start(Some(journal), Arc::new(NoImageCheck)).unwrap();
        let form = dirs.form("");
        let id = worker
            .run(form, EditOptions::default(), Some(template))
            .unwrap();

        let done = done_event(&worker, id);
        assert_eq!(done.copied, 1);
        assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
        exiftool
            .read_metadata(
                &dirs.dest.join("A001.jpg"),
                rawstride_metadata::iim::Fallback::Windows1252,
            )
            .unwrap()
    }

    /// T294 (replaces the test of the creator in Append): a template with Keywords and its + box
    /// adds its keyword after the keywords the file already had (ADR 0017 U13-Q12). Needs
    /// ExifTool on PATH; the safe write uses Windows file operations.
    #[cfg(windows)]
    #[test]
    fn a_template_with_keywords_and_its_plus_box_adds_to_the_files_keywords() {
        use rawstride_metadata::value::Value;

        let mut exiftool = required_exiftool();
        let dirs = TempDirs::new("template-add-keywords");
        write_jpeg_with(&dirs, &mut exiftool, &["-XMP-dc:Subject=Första"]);

        let template = TemplateFile::new(
            vec![(
                "dc:subject".to_string(),
                Value::List(vec!["Andra".to_string()]),
            )],
            vec!["dc:subject".to_string()],
        );
        assert_eq!(template.add, ["dc:subject"]);
        let read = import_and_read(&dirs, &mut exiftool, template);

        assert_eq!(
            read.reconciled
                .metadata
                .get("dc:subject")
                .map(|stored| stored.value.clone()),
            Some(Value::List(vec!["Första".to_string(), "Andra".to_string()]))
        );
    }

    /// Writes the JPEG fixture to the card as each of `names`.
    #[cfg(windows)]
    fn write_jpegs(dirs: &TempDirs, names: &[&str]) {
        for name in names {
            dirs.write_image(name, jpeg_fixture::SMALL);
        }
    }

    /// Imports the card of `dirs` with `template`, `options` and `processes` write processes, and
    /// the write journal of `dirs`.
    #[cfg(windows)]
    fn import_with_template(
        dirs: &TempDirs,
        template: TemplateFile,
        options: EditOptions,
        processes: usize,
    ) -> ImportDone {
        let journal = Journal::open(&dirs.root.join("journal")).unwrap();
        let mut worker =
            ImportWorker::start_with_processes(Some(journal), Arc::new(NoImageCheck), processes)
                .unwrap();
        let id = worker.run(dirs.form(""), options, Some(template)).unwrap();
        done_event(&worker, id)
    }

    /// A template with only Headline, `headline`.
    #[cfg(windows)]
    fn headline_template(headline: &str) -> TemplateFile {
        TemplateFile::new(
            vec![(
                "photoshop:Headline".to_string(),
                rawstride_metadata::value::Value::Text(headline.to_string()),
            )],
            Vec::new(),
        )
    }

    /// The Headline of the imported `name`, if it has one.
    #[cfg(windows)]
    fn imported_headline(
        exiftool: &mut ExifTool,
        dirs: &TempDirs,
        name: &str,
    ) -> Option<rawstride_metadata::value::Value> {
        exiftool
            .read_metadata(
                &dirs.dest.join(name),
                rawstride_metadata::iim::Fallback::Windows1252,
            )
            .unwrap()
            .reconciled
            .metadata
            .get("photoshop:Headline")
            .map(|stored| stored.value.clone())
    }

    /// T294 (ADR 0017 U13-Q9): Headline `{name}` gives each imported JPEG its own file name
    /// without the extension. Needs ExifTool on PATH; the safe write uses Windows file
    /// operations.
    #[cfg(windows)]
    #[test]
    fn a_name_variable_gives_each_imported_jpeg_its_own_name() {
        let mut exiftool = required_exiftool();
        let dirs = TempDirs::new("template-name");
        write_jpegs(&dirs, &["A001.jpg", "A002.jpg"]);

        let done = import_with_template(
            &dirs,
            headline_template("{name}"),
            EditOptions::default(),
            1,
        );

        assert_eq!(done.copied, 2);
        assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
        for (name, stem) in [("A001.jpg", "A001"), ("A002.jpg", "A002")] {
            assert_eq!(
                imported_headline(&mut exiftool, &dirs, name),
                Some(rawstride_metadata::value::Value::Text(stem.to_string())),
                "{name}"
            );
        }
    }

    /// T294 (U13-Q19): a Headline longer than IIM's 256 bytes, imported with IIM created, gives
    /// one notice line naming the file and the cut, with one write process and with two. Needs
    /// ExifTool on PATH; the safe write uses Windows file operations.
    #[cfg(windows)]
    #[test]
    fn a_headline_cut_in_iim_gives_one_notice_with_one_and_two_processes() {
        let _exiftool = required_exiftool();
        let create = EditOptions {
            settings: rawstride_metadata::write_plan::WriteSettings { create_iim: true },
            ..EditOptions::default()
        };
        for processes in [1, 2] {
            let dirs = TempDirs::new(&format!("template-notice-{processes}"));
            write_jpegs(&dirs, &["A001.jpg"]);

            let done = import_with_template(
                &dirs,
                headline_template(&"x".repeat(300)),
                create,
                processes,
            );

            assert_eq!(done.copied, 1, "{processes}");
            assert!(
                done.iptc_errors.is_empty(),
                "{processes}: {:?}",
                done.iptc_errors
            );
            assert_eq!(
                done.template_notices,
                ["A001.jpg: Headline was truncated in IIM; XMP has the whole text"],
                "{processes}"
            );
        }
    }

    /// T294 (U13-Q9 amended): Headline `{date}` on two JPEGs, only one with a DateTimeOriginal
    /// (the fixture has no date tag at all): one IPTC error names the other image and the reason,
    /// and the first image is written. Needs ExifTool on PATH; the safe write uses Windows file
    /// operations.
    #[cfg(windows)]
    #[test]
    fn a_date_variable_fails_only_on_the_image_without_a_capture_time() {
        let mut exiftool = required_exiftool();
        let dirs = TempDirs::new("template-date");
        write_jpegs(&dirs, &["A001.jpg", "A002.jpg"]);
        let card = dirs.source.join("DCIM").join("100TEST");
        let output = exiftool
            .execute(&[
                "-EXIF:DateTimeOriginal=2026:11:15 10:00:00".to_string(),
                "-overwrite_original".to_string(),
                card.join("A001.jpg").to_string_lossy().into_owned(),
            ])
            .unwrap();
        assert!(output.contains("1 image files updated"), "{output}");
        // A002 has no date tag `{date}` could fall back to.
        let dates = exiftool
            .execute(&[
                "-s".to_string(),
                "-AllDates".to_string(),
                card.join("A002.jpg").to_string_lossy().into_owned(),
            ])
            .unwrap();
        assert!(!dates.contains("DateTimeOriginal"), "{dates}");
        assert!(!dates.contains("CreateDate"), "{dates}");

        let done = import_with_template(
            &dirs,
            headline_template("{date}"),
            EditOptions::default(),
            1,
        );

        assert_eq!(done.copied, 2);
        assert_eq!(
            done.iptc_errors,
            ["A002.jpg: the image has no capture time for {date}"]
        );
        assert_eq!(
            imported_headline(&mut exiftool, &dirs, "A001.jpg"),
            Some(rawstride_metadata::value::Value::Text(
                "2026-11-15".to_string()
            ))
        );
        assert_eq!(imported_headline(&mut exiftool, &dirs, "A002.jpg"), None);
    }

    /// The IIM of the imported copy, as ExifTool lists it with `-IPTC:all -s` (one `Tag: value`
    /// line per IIM tag; nothing without IIM).
    #[cfg(windows)]
    fn iim_lines(exiftool: &mut ExifTool, image: &Path) -> String {
        exiftool
            .execute(&[
                "-IPTC:all".to_string(),
                "-s".to_string(),
                image.to_string_lossy().into_owned(),
            ])
            .unwrap()
    }

    /// Imports the JPEG fixture (which has no IIM) with Fotograf set and `options` (T106).
    #[cfg(windows)]
    fn import_creator_with(tag: &str, options: EditOptions) -> (TempDirs, PathBuf) {
        let dirs = TempDirs::new(tag);
        dirs.write_image("A001.jpg", jpeg_fixture::SMALL);
        let journal = Journal::open(&dirs.root.join("journal")).unwrap();
        let mut worker = ImportWorker::start(Some(journal), Arc::new(NoImageCheck)).unwrap();
        let form = dirs.form("");
        let id = worker.run(form, options, Some(creator_template())).unwrap();

        let done = done_event(&worker, id);
        assert_eq!(done.copied, 1);
        assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
        let image = dirs.dest.join("A001.jpg");
        (dirs, image)
    }

    /// The import's options decide whether IIM is created (ADR 0007 §5.2, T106): with
    /// `create_iim` the copy of a JPEG without IIM gets IIM By-line, with the default options it
    /// gets no IIM. Needs ExifTool on PATH; the safe write uses Windows file operations.
    #[cfg(windows)]
    #[test]
    fn the_imports_create_iim_setting_decides_whether_iim_is_written() {
        let mut exiftool = required_exiftool();
        let fixture = fixture_iim_lines(&mut exiftool);
        assert_eq!(fixture.trim(), "", "the JPEG fixture must have no IIM");

        let create = EditOptions {
            settings: rawstride_metadata::write_plan::WriteSettings { create_iim: true },
            ..EditOptions::default()
        };
        let (_created_dirs, created) = import_creator_with("iptc-create-iim", create);
        let lines = iim_lines(&mut exiftool, &created);
        assert!(
            lines
                .lines()
                .any(|line| line.starts_with("By-line") && line.ends_with(": Fotograf")),
            "{lines}"
        );

        let (_default_dirs, default) = import_creator_with("iptc-no-iim", EditOptions::default());
        assert_eq!(iim_lines(&mut exiftool, &default).trim(), "");
    }

    /// The IIM of the JPEG fixture itself, written to a temporary file.
    #[cfg(windows)]
    fn fixture_iim_lines(exiftool: &mut ExifTool) -> String {
        let dirs = TempDirs::new("iptc-fixture-iim");
        dirs.write_image("A001.jpg", jpeg_fixture::SMALL);
        iim_lines(
            exiftool,
            &dirs.source.join("DCIM").join("100TEST").join("A001.jpg"),
        )
    }

    /// A plan item for `rel` below the destination (and the backup).
    fn plan_item(
        dirs: &TempDirs,
        rel: &str,
        to_dest: bool,
        to_backup: bool,
    ) -> rawstride_ingest::PlanItem {
        rawstride_ingest::PlanItem {
            source: dirs.source.join(Path::new(rel).file_name().unwrap()),
            size: 10,
            modified: std::time::SystemTime::UNIX_EPOCH,
            rel: PathBuf::from(rel),
            to_dest,
            to_backup,
            renamed_for_conflict: false,
        }
    }

    /// Writes a file at `path`, making its folder.
    fn write_file(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"copied").unwrap();
    }

    /// T258 (rewritten from `iptc_targets`'s test): of a finished shot, the copied images get the
    /// template in the destination and the backup; companions and items not copied get none, and
    /// only the destination copies are placed.
    #[test]
    fn shot_targets_images_in_destination_and_backup_but_not_companions_or_failures() {
        let dirs = TempDirs::new("iptc-targets");
        let mut options = dirs.options("");
        let backup = dirs.root.join("backup");
        options.backup = Some(backup.clone());
        let items = [
            plan_item(&dirs, "A001.ARW", true, true),
            plan_item(&dirs, "A001.xmp", true, true),
            // Failed: its copy is not there.
            plan_item(&dirs, "A002.ARW", true, false),
        ];
        for target in [
            options.dest.join("A001.ARW"),
            backup.join("A001.ARW"),
            options.dest.join("A001.xmp"),
            backup.join("A001.xmp"),
        ] {
            write_file(&target);
        }
        let items: Vec<&rawstride_ingest::PlanItem> = items.iter().collect();

        assert_eq!(
            shot_targets(&items, &options),
            ShotTargets {
                writes: vec![options.dest.join("A001.ARW"), backup.join("A001.ARW")],
                placed: vec![options.dest.join("A001.ARW")],
            }
        );
    }

    /// T258 (rewritten for the template written per shot): a cancel seen at a shot's end writes
    /// nothing, starts no ExifTool and places nothing.
    #[test]
    fn cancellation_before_iptc_writes_nothing() {
        let dirs = TempDirs::new("iptc-cancel");
        let options = dirs.options("");
        let image = options.dest.join("A001.ARW");
        write_file(&image);
        let plan = rawstride_ingest::Plan {
            items: vec![plan_item(&dirs, "A001.ARW", true, false)],
        };
        let cancel = AtomicBool::new(true);
        let mut exiftool = None;
        let (events, receiver) = mpsc::channel();
        let write = WriteContext {
            backend: Arc::new(ExifToolFactory::new("missing-exiftool", &[])),
            journal: Some(test_journal(&dirs)),
            checks: Arc::new(NoImageCheck),
            write_processes: 1,
        };
        let mut shot_writer = ShotWriter::new(
            &plan,
            &options,
            Some(creator_template()),
            IptcRuntime {
                id: 1,
                options: EditOptions::default(),
                cancel: &cancel,
                events: &events,
                backend_instance: &mut exiftool,
                write: &write,
            },
        );

        shot_writer.file_done(1);
        let TemplateWrites {
            iptc_errors,
            cancelled,
            ..
        } = shot_writer.finish();

        assert!(cancelled);
        assert!(iptc_errors.is_empty());
        assert!(exiftool.is_none());
        assert!(image.exists());
        assert!(!image.with_extension("xmp").exists());
        assert_eq!(receiver.try_iter().count(), 0);
    }

    #[test]
    fn cancelled_run_with_eject_requested_does_not_attempt_ejection() {
        let dirs = TempDirs::new("eject-cancelled");
        dirs.write_image("A001.ARW", b"image bytes");
        let mut form = dirs.form("");
        form.eject = true;
        let cancel = AtomicBool::new(true);
        let (events, receiver) = mpsc::channel();
        let mut cached_scan = None;
        let mut exiftool = None;

        let ImportEvent::Done { done, .. } = run_import(
            7,
            ImportRun {
                form: &form,
                options: EditOptions::default(),
                template: None,
                register_root: &|_| None,
            },
            &cancel,
            &mut cached_scan,
            &events,
            &mut exiftool,
            &WriteContext {
                backend: Arc::new(ExifToolFactory::shipped()),
                journal: Some(test_journal(&dirs)),
                checks: Arc::new(NoImageCheck),
                write_processes: 1,
            },
        ) else {
            panic!("run_import did not return Done");
        };

        assert!(done.cancelled);
        assert_eq!(
            done.eject.as_deref(),
            Some("The card was not ejected because the import was not complete.")
        );
        assert!(
            receiver
                .try_iter()
                .all(|event| !matches!(event, ImportEvent::Ejecting { .. }))
        );
    }

    #[test]
    fn failed_run_with_eject_requested_does_not_attempt_ejection() {
        let dirs = TempDirs::new("eject-failed");
        dirs.write_image("A001.ARW", b"image bytes");
        fs::write(&dirs.dest, b"not a directory").unwrap();
        let mut form = dirs.form("");
        form.eject = true;
        let cancel = AtomicBool::new(false);
        let (events, receiver) = mpsc::channel();
        let mut cached_scan = None;
        let mut exiftool = None;

        let ImportEvent::Done { done, .. } = run_import(
            8,
            ImportRun {
                form: &form,
                options: EditOptions::default(),
                template: None,
                register_root: &|_| None,
            },
            &cancel,
            &mut cached_scan,
            &events,
            &mut exiftool,
            &WriteContext {
                backend: Arc::new(ExifToolFactory::shipped()),
                journal: Some(test_journal(&dirs)),
                checks: Arc::new(NoImageCheck),
                write_processes: 1,
            },
        ) else {
            panic!("run_import did not return Done");
        };

        assert!(!done.failed.is_empty());
        assert_eq!(
            done.eject.as_deref(),
            Some("The card was not ejected because the import was not complete.")
        );
        assert!(
            receiver
                .try_iter()
                .all(|event| !matches!(event, ImportEvent::Ejecting { .. }))
        );
    }

    #[test]
    fn cancel_during_many_file_run_leaves_no_partial_named_files() {
        let dirs = TempDirs::new("cancel");
        let bytes = vec![7; 1024 * 1024];
        for index in 0..96 {
            dirs.write_image(&format!("A{index:03}.ARW"), &bytes);
        }
        let mut worker =
            ImportWorker::start(Some(test_journal(&dirs)), Arc::new(NoImageCheck)).unwrap();
        let options = dirs.options("");
        let id = worker
            .run(dirs.form(""), EditOptions::default(), None)
            .unwrap();
        worker.cancel();

        let done = done_event(&worker, id);
        assert!(done.cancelled);
        assert!(done.error.is_none());
        let mut stack = vec![options.dest.clone()];
        while let Some(folder) = stack.pop() {
            if !folder.exists() {
                continue;
            }
            for entry in fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    assert!(
                        !path.to_string_lossy().ends_with(".pwpart"),
                        "partial copy remains: {}",
                        path.display()
                    );
                    assert_eq!(
                        fs::metadata(&path).unwrap().len(),
                        bytes.len() as u64,
                        "a final-named file must be complete"
                    );
                }
            }
        }
    }

    #[test]
    fn cards_answers_with_its_id() {
        let dirs = TempDirs::new("cards");
        let mut worker =
            ImportWorker::start(Some(test_journal(&dirs)), Arc::new(NoImageCheck)).unwrap();
        let id = worker.cards().unwrap();
        match next_event(&worker) {
            ImportEvent::Cards { id: event_id, .. } => assert_eq!(event_id, id),
            event => panic!("unexpected cards event: {event:?}"),
        }
    }

    #[test]
    fn dropping_worker_does_not_wait_for_a_copy() {
        let dirs = TempDirs::new("drop");
        dirs.write_image("A001.ARW", &vec![3; 16 * 1024 * 1024]);
        let mut worker =
            ImportWorker::start(Some(test_journal(&dirs)), Arc::new(NoImageCheck)).unwrap();
        worker
            .run(dirs.form(""), EditOptions::default(), None)
            .unwrap();

        let started = Instant::now();
        drop(worker);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "dropping the worker waited for the background operation"
        );
    }

    // ---------- copy new images only (ADR 0005 choice 6, T158) ----------

    /// The form of `dirs` with "copy new images only" on.
    fn incremental_form(dirs: &TempDirs, folder: &str) -> ImportForm {
        ImportForm {
            incremental: true,
            ..dirs.form(folder)
        }
    }

    /// `run_import` with the register in `root` (the test's own folder, never a drive's root).
    fn import_with_root(dirs: &TempDirs, form: &ImportForm, root: Option<&Path>) -> ImportDone {
        let cancel = AtomicBool::new(false);
        let (events, _receiver) = mpsc::channel();
        let mut cached_scan = None;
        let mut exiftool = None;
        let root = root.map(Path::to_path_buf);
        let register_root = move |_: &Path| root.clone();
        let ImportEvent::Done { done, .. } = run_import(
            9,
            ImportRun {
                form,
                options: EditOptions::default(),
                template: None,
                register_root: &register_root,
            },
            &cancel,
            &mut cached_scan,
            &events,
            &mut exiftool,
            &WriteContext {
                backend: Arc::new(ExifToolFactory::shipped()),
                journal: Some(test_journal(dirs)),
                checks: Arc::new(NoImageCheck),
                write_processes: 1,
            },
        ) else {
            panic!("run_import did not return Done");
        };
        done
    }

    /// `preview` with the register in `root`.
    fn preview_with_root(form: &ImportForm, root: Option<&Path>) -> Preview {
        let root = root.map(Path::to_path_buf);
        let register_root = move |_: &Path| root.clone();
        preview(form, true, &mut None, &register_root).unwrap()
    }

    fn register_text(dirs: &TempDirs) -> Option<String> {
        fs::read_to_string(dirs.source.join(rawstride_ingest::REGISTER_FILE)).ok()
    }

    #[test]
    fn a_second_import_with_the_box_on_copies_nothing_and_counts_the_earlier_files() {
        let dirs = TempDirs::new("incremental");
        dirs.write_image("A001.ARW", b"first image");
        dirs.write_image("A002.ARW", b"second image");

        let first = import_with_root(&dirs, &incremental_form(&dirs, "first"), Some(&dirs.source));
        assert_eq!((first.copied, first.present, first.earlier), (2, 0, 0));
        assert_eq!(first.register_error, None);
        let register = register_text(&dirs).expect("the register is written");
        assert!(register.contains("A001.ARW\t11\t"), "{register}");
        assert!(register.contains("A002.ARW\t12\t"), "{register}");

        // Another destination folder: only the register can leave the files out.
        let preview = preview_with_root(&incremental_form(&dirs, "second"), Some(&dirs.source));
        assert_eq!((preview.shots, preview.files_to_copy), (0, 0));
        assert_eq!(preview.earlier, 2);
        assert_eq!(preview.register_note, None);

        let second = import_with_root(
            &dirs,
            &incremental_form(&dirs, "second"),
            Some(&dirs.source),
        );
        assert_eq!((second.copied, second.present, second.earlier), (0, 0, 2));
        assert_eq!(second.register_error, None);
        assert!(!dirs.dest.join("second").exists());
    }

    #[test]
    fn a_second_import_with_the_box_off_checks_the_destination_as_before() {
        let dirs = TempDirs::new("incremental-off");
        dirs.write_image("A001.ARW", b"first image");
        dirs.write_image("A002.ARW", b"second image");
        let first = import_with_root(
            &dirs,
            &incremental_form(&dirs, "imported"),
            Some(&dirs.source),
        );
        assert_eq!(first.copied, 2);
        let register = register_text(&dirs);

        let preview = preview_with_root(&dirs.form("imported"), Some(&dirs.source));
        assert_eq!((preview.shots, preview.present, preview.earlier), (2, 2, 0));
        assert_eq!(preview.register_note, None);

        let second = import_with_root(&dirs, &dirs.form("imported"), Some(&dirs.source));
        assert_eq!((second.copied, second.present, second.earlier), (0, 2, 0));
        assert_eq!(second.register_error, None);
        assert_eq!(register_text(&dirs), register);
    }

    /// T166: a card whose images are at the destination already, imported without the register,
    /// is marked by a run that copies nothing.
    #[test]
    fn a_run_with_nothing_to_copy_marks_the_card_as_imported() {
        let dirs = TempDirs::new("incremental-mark");
        dirs.write_image("A001.ARW", b"first image");
        dirs.write_image("A002.ARW", b"second image");
        let first = import_with_root(&dirs, &dirs.form("imported"), Some(&dirs.source));
        assert_eq!(first.copied, 2);
        assert_eq!(register_text(&dirs), None);

        let preview = preview_with_root(&incremental_form(&dirs, "imported"), Some(&dirs.source));
        assert_eq!(
            (preview.files_to_copy, preview.present, preview.earlier),
            (0, 2, 0)
        );
        assert_eq!(preview.register_note, None);

        let marked = import_with_root(
            &dirs,
            &incremental_form(&dirs, "imported"),
            Some(&dirs.source),
        );
        assert_eq!((marked.copied, marked.present), (0, 2));
        assert_eq!(marked.register_error, None);
        let register = register_text(&dirs).expect("the register is written");
        assert!(register.contains("A001.ARW\t11\t"), "{register}");
        assert!(register.contains("A002.ARW\t12\t"), "{register}");

        let after = preview_with_root(&incremental_form(&dirs, "imported"), Some(&dirs.source));
        assert_eq!((after.earlier, after.present), (2, 0));
    }

    #[test]
    fn a_preview_without_a_register_root_says_every_image_is_copied() {
        let dirs = TempDirs::new("incremental-no-root");
        dirs.write_image("A001.ARW", b"first image");

        let preview = preview_with_root(&incremental_form(&dirs, ""), None);
        assert_eq!(
            (preview.shots, preview.files_to_copy, preview.earlier),
            (1, 1, 0)
        );
        assert_eq!(
            preview.register_note.as_deref(),
            Some(import_text(ImportText::NoRegisterRoot))
        );

        let done = import_with_root(&dirs, &incremental_form(&dirs, ""), None);
        assert_eq!((done.copied, done.earlier), (1, 0));
        assert_eq!(done.register_error, None);
        assert_eq!(register_text(&dirs), None);
    }

    #[test]
    fn a_foreign_register_is_noted_and_the_import_copies_everything() {
        let dirs = TempDirs::new("incremental-foreign");
        dirs.write_image("A001.ARW", b"first image");
        dirs.write_image("A002.ARW", b"second image");
        let foreign = "Another program's list\nDCIM/100TEST/A001.ARW\t11\t0\n";
        fs::write(dirs.source.join(rawstride_ingest::REGISTER_FILE), foreign).unwrap();
        let note = "The card could not be marked as imported: its file .rawstride-ingest.txt \
                    was not made by this version of RawStride.";

        let preview = preview_with_root(&incremental_form(&dirs, ""), Some(&dirs.source));
        assert_eq!(
            (preview.shots, preview.files_to_copy, preview.earlier),
            (2, 2, 0)
        );
        assert_eq!(preview.register_note.as_deref(), Some(note));

        let done = import_with_root(&dirs, &incremental_form(&dirs, ""), Some(&dirs.source));
        assert_eq!((done.copied, done.earlier), (2, 0));
        assert_eq!(done.register_error.as_deref(), Some(note));
        assert!(done.failed.is_empty());
        assert_eq!(register_text(&dirs).as_deref(), Some(foreign));
    }

    // ---------- every folder that got images opens (T163) ----------

    /// Noon UTC on 2026-11-15, -16 and -17, so `{date}` gives the same day in any time zone near UTC.
    const NOV_15: u64 = 1_794_744_000;
    const NOV_16: u64 = 1_794_830_400;
    const NOV_17: u64 = 1_794_916_800;

    /// Writes a source image whose file date is `seconds` after 1970 (the fake images have no Exif,
    /// so `{date}` takes the file's date, in UTC).
    fn write_image_dated(dirs: &TempDirs, name: &str, seconds: u64) {
        dirs.write_image(name, name.as_bytes());
        let path = dirs.source.join("DCIM").join("100TEST").join(name);
        let file = fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap_or_else(|error| panic!("could not open {}: {error}", path.display()));
        file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(seconds))
            .unwrap_or_else(|error| panic!("could not date {}: {error}", path.display()));
    }

    #[test]
    fn an_import_over_two_dates_lists_both_date_folders_oldest_first_each_once() {
        let dirs = TempDirs::new("new-folders");
        write_image_dated(&dirs, "A003.ARW", NOV_16);
        write_image_dated(&dirs, "A001.ARW", NOV_15);
        write_image_dated(&dirs, "A002.ARW", NOV_15 + 60);

        let done = import_with_root(&dirs, &dirs.form("{date}"), None);

        assert_eq!(done.copied, 3);
        assert_eq!(
            done.new_folders,
            vec![dirs.dest.join("2026-11-15"), dirs.dest.join("2026-11-16")]
        );
    }

    #[test]
    fn a_second_import_lists_only_the_folder_of_the_new_image() {
        let dirs = TempDirs::new("new-folders-again");
        write_image_dated(&dirs, "A001.ARW", NOV_15);
        write_image_dated(&dirs, "A002.ARW", NOV_16);
        let first = import_with_root(&dirs, &dirs.form("{date}"), None);
        assert_eq!(first.copied, 2);

        write_image_dated(&dirs, "A003.ARW", NOV_17);
        let second = import_with_root(&dirs, &dirs.form("{date}"), None);

        assert_eq!((second.copied, second.present), (1, 2));
        assert_eq!(second.new_folders, vec![dirs.dest.join("2026-11-17")]);
    }

    #[test]
    fn new_folders_are_those_of_destination_copies_that_exist_in_plan_order() {
        let dirs = TempDirs::new("new-folders-plan");
        let item = |rel: &str, to_dest: bool, to_backup: bool| rawstride_ingest::PlanItem {
            source: dirs.source.join(Path::new(rel).file_name().unwrap()),
            size: 1,
            modified: std::time::UNIX_EPOCH,
            rel: PathBuf::from(rel),
            to_dest,
            to_backup,
            renamed_for_conflict: false,
        };
        let plan = rawstride_ingest::Plan {
            items: vec![
                item("b/1.ARW", true, false),
                item("a/2.ARW", true, true),
                item("b/3.ARW", true, false),
                // Copied to the destination by this import, but its file is missing (a cancelled
                // or failed run).
                item("missing/4.ARW", true, false),
                // Already present, and copied only to the backup: their files exist, but this
                // import did not put them in the destination.
                item("present/5.ARW", false, false),
                item("backup/6.ARW", false, true),
            ],
        };
        for rel in [
            "b/1.ARW",
            "a/2.ARW",
            "b/3.ARW",
            "present/5.ARW",
            "backup/6.ARW",
        ] {
            let path = dirs.dest.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"copied").unwrap();
        }

        assert_eq!(
            new_folders(&plan, &dirs.dest),
            vec![dirs.dest.join("b"), dirs.dest.join("a")]
        );
    }

    // ---------- the template per shot, Planned and Placed (ADR 0026 §3.4, T258) ----------

    /// An event of an import, as the tests below compare them.
    #[derive(Debug, PartialEq, Eq)]
    enum Seen {
        Planned(Vec<PathBuf>),
        Progress(usize),
        Placed(Vec<PathBuf>),
        Ejecting,
    }

    /// `run_import` of `form` and `template` with `cancel` and `write`: the events it sent, and
    /// its summary.
    fn import_events(
        form: &ImportForm,
        template: Option<TemplateFile>,
        cancel: &AtomicBool,
        write: &WriteContext,
        backend_instance: &mut Option<Box<dyn MetadataBackend>>,
    ) -> (Vec<Seen>, ImportDone) {
        let (events, receiver) = mpsc::channel();
        let ImportEvent::Done { done, .. } = run_import(
            11,
            ImportRun {
                form,
                options: EditOptions::default(),
                template,
                register_root: &|_| None,
            },
            cancel,
            &mut None,
            &events,
            backend_instance,
            write,
        ) else {
            panic!("run_import did not return Done");
        };
        let seen = receiver
            .try_iter()
            .map(|event| match event {
                ImportEvent::Planned { id, images } => {
                    assert_eq!(id, 11);
                    Seen::Planned(images)
                }
                ImportEvent::Progress { id, progress } => {
                    assert_eq!(id, 11);
                    Seen::Progress(progress.files_done)
                }
                ImportEvent::Placed { id, images } => {
                    assert_eq!(id, 11);
                    assert!(!images.is_empty());
                    Seen::Placed(images)
                }
                ImportEvent::Ejecting { .. } => Seen::Ejecting,
                event => panic!("unexpected event: {event:?}"),
            })
            .collect();
        (seen, done)
    }

    /// A write context with the test journal, no image checks and a factory for the given program.
    fn write_context(dirs: &TempDirs, exiftool_program: Option<&str>) -> WriteContext {
        WriteContext {
            backend: Arc::new(
                exiftool_program.map_or_else(ExifToolFactory::shipped, |program| {
                    ExifToolFactory::new(program, &[])
                }),
            ),
            journal: Some(test_journal(dirs)),
            checks: Arc::new(NoImageCheck),
            write_processes: 1,
        }
    }

    /// Two shots on the card: `A001` with a RAW, its JPEG and its sidecar, then `A002`, a RAW.
    fn two_shots(dirs: &TempDirs) {
        write_image_dated(dirs, "A001.ARW", NOV_15);
        write_image_dated(dirs, "A001.JPG", NOV_15);
        write_image_dated(dirs, "A001.xmp", NOV_15);
        write_image_dated(dirs, "A002.ARW", NOV_15 + 60);
    }

    #[test]
    fn copy_shots_groups_each_shots_copied_items() {
        let dirs = TempDirs::new("copy-shots");
        let all = rawstride_ingest::Plan {
            items: vec![
                plan_item(&dirs, "A001.ARW", true, false),
                plan_item(&dirs, "A001.JPG", true, false),
                plan_item(&dirs, "A001.xmp", true, false),
                plan_item(&dirs, "A002.ARW", true, true),
            ],
        };
        assert_eq!(copy_shots(&all), vec![0..3, 3..4]);

        // The JPEG is present: it is not copied, and the shot stays one.
        let present = rawstride_ingest::Plan {
            items: vec![
                plan_item(&dirs, "A001.ARW", true, false),
                plan_item(&dirs, "A001.JPG", false, false),
                plan_item(&dirs, "A001.xmp", false, true),
                plan_item(&dirs, "A002.ARW", true, false),
            ],
        };
        assert_eq!(copy_shots(&present), vec![0..2, 2..3]);

        assert_eq!(
            copy_shots(&rawstride_ingest::Plan::default()),
            Vec::<Range<usize>>::new()
        );
    }

    #[test]
    fn a_run_over_two_shots_places_each_shot_after_its_last_file() {
        let dirs = TempDirs::new("placed-two-shots");
        two_shots(&dirs);
        let dest = &dirs.dest;

        let (seen, done) = import_events(
            &dirs.form(""),
            None,
            &AtomicBool::new(false),
            &write_context(&dirs, None),
            &mut None,
        );

        assert_eq!(
            seen,
            [
                Seen::Planned(vec![
                    dest.join("A001.ARW"),
                    dest.join("A001.JPG"),
                    dest.join("A002.ARW")
                ]),
                Seen::Progress(1),
                Seen::Progress(2),
                Seen::Progress(3),
                Seen::Placed(vec![dest.join("A001.ARW"), dest.join("A001.JPG")]),
                Seen::Progress(4),
                Seen::Placed(vec![dest.join("A002.ARW")]),
            ]
        );
        assert_eq!(done.copied, 4);
        assert!(done.failed.is_empty());
        assert!(!done.cancelled);
    }

    #[test]
    fn with_a_backup_planned_and_placed_name_only_destination_images() {
        let dirs = TempDirs::new("placed-backup");
        write_image_dated(&dirs, "A001.ARW", NOV_15);
        write_image_dated(&dirs, "A001.xmp", NOV_15);
        let backup = dirs.root.join("backup");
        let mut form = dirs.form("");
        form.backup_on = true;
        form.backup = backup.to_string_lossy().into_owned();

        let (seen, done) = import_events(
            &form,
            None,
            &AtomicBool::new(false),
            &write_context(&dirs, None),
            &mut None,
        );

        let image = dirs.dest.join("A001.ARW");
        assert_eq!(
            seen,
            [
                Seen::Planned(vec![image.clone()]),
                Seen::Progress(1),
                Seen::Progress(2),
                Seen::Placed(vec![image]),
            ]
        );
        assert_eq!(done.copied, 2);
        assert!(backup.join("A001.ARW").exists());
    }

    /// A shot whose files were copied in part: only its copied images are placed, and a shot with
    /// none copied is not.
    #[test]
    fn a_shot_places_only_its_copied_images() {
        let dirs = TempDirs::new("placed-partial");
        let options = dirs.options("");
        let plan = rawstride_ingest::Plan {
            items: vec![
                plan_item(&dirs, "A001.ARW", true, false),
                plan_item(&dirs, "A001.JPG", true, false),
                plan_item(&dirs, "A001.xmp", true, false),
                plan_item(&dirs, "A002.ARW", true, false),
            ],
        };
        // The JPEG and A002 could not be copied.
        write_file(&options.dest.join("A001.ARW"));
        write_file(&options.dest.join("A001.xmp"));
        let cancel = AtomicBool::new(false);
        let mut exiftool = None;
        let (events, receiver) = mpsc::channel();
        let write = write_context(&dirs, None);
        let mut shot_writer = ShotWriter::new(
            &plan,
            &options,
            None,
            IptcRuntime {
                id: 3,
                options: EditOptions::default(),
                cancel: &cancel,
                events: &events,
                backend_instance: &mut exiftool,
                write: &write,
            },
        );

        for files_done in 1..=4 {
            shot_writer.file_done(files_done);
        }
        let TemplateWrites {
            iptc_errors,
            cancelled,
            ..
        } = shot_writer.finish();

        let placed: Vec<Vec<PathBuf>> = receiver
            .try_iter()
            .map(|event| match event {
                ImportEvent::Placed { id: 3, images } => images,
                event => panic!("unexpected event: {event:?}"),
            })
            .collect();
        assert_eq!(placed, [vec![options.dest.join("A001.ARW")]]);
        assert!(iptc_errors.is_empty());
        assert!(!cancelled);
    }

    /// Every copy fails (the destination is a file): no shot is placed.
    #[test]
    fn a_shot_none_of_whose_files_was_copied_is_not_placed() {
        let dirs = TempDirs::new("placed-none");
        two_shots(&dirs);
        fs::write(&dirs.dest, b"not a directory").unwrap();

        let (seen, done) = import_events(
            &dirs.form(""),
            None,
            &AtomicBool::new(false),
            &write_context(&dirs, None),
            &mut None,
        );

        assert!(
            seen.iter().all(|seen| !matches!(seen, Seen::Placed(_))),
            "{seen:?}"
        );
        assert_eq!(done.failed.len(), 4);
    }

    /// The destination copy succeeds and the backup copy fails (the backup is a file): the image
    /// is not placed and gets no template.
    #[test]
    fn a_shot_whose_backup_copy_failed_is_not_placed() {
        let dirs = TempDirs::new("placed-backup-failed");
        write_image_dated(&dirs, "A001.ARW", NOV_15);
        let backup = dirs.root.join("backup");
        fs::write(&backup, b"not a directory").unwrap();
        let mut form = dirs.form("");
        form.backup_on = true;
        form.backup = backup.to_string_lossy().into_owned();
        let missing_exiftool = dirs.root.join("missing-exiftool");
        let mut exiftool = None;

        let (seen, done) = import_events(
            &form,
            Some(creator_template()),
            &AtomicBool::new(false),
            &write_context(&dirs, Some(&missing_exiftool.to_string_lossy())),
            &mut exiftool,
        );

        let image = dirs.dest.join("A001.ARW");
        assert_eq!(
            seen,
            [Seen::Planned(vec![image.clone()]), Seen::Progress(1)]
        );
        assert_eq!(done.copied, 0);
        assert_eq!(done.failed.len(), 1);
        assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
        assert!(exiftool.is_none());
        assert_eq!(fs::read(&image).unwrap(), b"A001.ARW");
    }

    /// ExifTool cannot start: one line in the IPTC errors, and every shot is placed anyway.
    #[test]
    fn an_unavailable_exiftool_is_listed_once_and_both_shots_are_placed() {
        let dirs = TempDirs::new("placed-no-exiftool");
        two_shots(&dirs);
        let form = dirs.form("");
        let missing_exiftool = dirs.root.join("missing-exiftool");

        let (seen, done) = import_events(
            &form,
            Some(creator_template()),
            &AtomicBool::new(false),
            &write_context(&dirs, Some(&missing_exiftool.to_string_lossy())),
            &mut None,
        );

        let placed: Vec<&Seen> = seen
            .iter()
            .filter(|seen| matches!(seen, Seen::Placed(_)))
            .collect();
        assert_eq!(
            placed,
            [
                &Seen::Placed(vec![dirs.dest.join("A001.ARW"), dirs.dest.join("A001.JPG")]),
                &Seen::Placed(vec![dirs.dest.join("A002.ARW")]),
            ]
        );
        assert_eq!(done.iptc_errors.len(), 1, "{:?}", done.iptc_errors);
        assert!(
            done.iptc_errors[0].starts_with("A001.ARW: ExifTool: could not start "),
            "{:?}",
            done.iptc_errors
        );
        assert_eq!(done.copied, 4);
    }

    /// A cancel before the first shot is finished: the plan is said, nothing is placed and no
    /// template is written (ExifTool is not started).
    #[test]
    fn a_run_cancelled_before_its_first_shot_plans_but_places_nothing() {
        let dirs = TempDirs::new("placed-cancel-first");
        two_shots(&dirs);
        let form = dirs.form("");
        let mut exiftool = None;

        let (seen, done) = import_events(
            &form,
            Some(creator_template()),
            &AtomicBool::new(true),
            &write_context(&dirs, Some("missing-exiftool")),
            &mut exiftool,
        );

        assert_eq!(
            seen,
            [Seen::Planned(vec![
                dirs.dest.join("A001.ARW"),
                dirs.dest.join("A001.JPG"),
                dirs.dest.join("A002.ARW")
            ])]
        );
        assert!(done.cancelled);
        assert!(done.iptc_errors.is_empty());
        assert!(exiftool.is_none());
    }

    /// An image check that sets `cancel` when the safe write releases the image, so a cancel
    /// comes in the middle of a shot's template writes.
    #[cfg(windows)]
    struct CancelOnRelease(Arc<AtomicBool>);

    #[cfg(windows)]
    impl ImageCheck for CancelOnRelease {
        fn release(&self, _image: &Path) {
            self.0.store(true, std::sync::atomic::Ordering::Relaxed);
        }

        fn release_for_move(&self, _image: &Path) {}

        fn check_copy(
            &self,
            _original: &Path,
            _copy: &Path,
            _kind: rawstride_metadata::reconcile::FileKind,
        ) -> Result<(), String> {
            Ok(())
        }
    }

    /// A cancel set while the destination copy gets the template: the backup copy gets none, the
    /// shot is not placed, and the import is cancelled. Needs ExifTool on PATH; the safe write
    /// uses Windows file operations.
    #[cfg(windows)]
    #[test]
    fn a_cancel_during_a_shots_template_writes_places_nothing() {
        let _exiftool = required_exiftool();
        let dirs = TempDirs::new("placed-cancel-template");
        dirs.write_image("A001.jpg", jpeg_fixture::SMALL);
        let backup = dirs.root.join("backup");
        let mut form = dirs.form("");
        form.backup_on = true;
        form.backup = backup.to_string_lossy().into_owned();
        let cancel = Arc::new(AtomicBool::new(false));
        let write = WriteContext {
            backend: Arc::new(ExifToolFactory::shipped()),
            journal: Some(Journal::open(&dirs.root.join("journal")).unwrap()),
            checks: Arc::new(CancelOnRelease(Arc::clone(&cancel))),
            write_processes: 1,
        };

        let (seen, done) =
            import_events(&form, Some(creator_template()), &cancel, &write, &mut None);

        assert_eq!(
            seen,
            [
                Seen::Planned(vec![dirs.dest.join("A001.jpg")]),
                Seen::Progress(1)
            ]
        );
        assert!(done.cancelled);
        assert_eq!(done.copied, 1);
        assert_eq!(
            fs::read(backup.join("A001.jpg")).unwrap(),
            jpeg_fixture::SMALL
        );
    }

    /// A RAW with its sidecar on the card: the sidecar is copied, the template is in the
    /// destination's sidecar afterwards, and only the RAW is placed. Needs ExifTool on PATH; the
    /// safe write uses Windows file operations.
    #[cfg(windows)]
    #[test]
    fn a_raw_with_a_card_sidecar_gets_the_template_in_the_copied_sidecar() {
        let mut exiftool = required_exiftool();
        let dirs = TempDirs::new("placed-raw-sidecar");
        dirs.write_image("A001.ARW", b"not really a raw file");
        let card_sidecar = dirs.source.join("DCIM").join("100TEST").join("A001.xmp");
        let output = exiftool
            .execute(&[
                "-XMP-xmp:Rating=3".to_string(),
                card_sidecar.to_string_lossy().into_owned(),
            ])
            .unwrap();
        assert!(output.contains("1 image files created"), "{output}");
        let form = dirs.form("");
        let write = WriteContext {
            backend: Arc::new(ExifToolFactory::shipped()),
            journal: Some(Journal::open(&dirs.root.join("journal")).unwrap()),
            checks: Arc::new(NoImageCheck),
            write_processes: 1,
        };

        let (seen, done) = import_events(
            &form,
            Some(creator_template()),
            &AtomicBool::new(false),
            &write,
            &mut None,
        );

        assert_eq!(done.copied, 2);
        assert!(done.failed.is_empty(), "{:?}", done.failed);
        assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
        let placed: Vec<&Seen> = seen
            .iter()
            .filter(|seen| matches!(seen, Seen::Placed(_)))
            .collect();
        assert_eq!(placed, [&Seen::Placed(vec![dirs.dest.join("A001.ARW")])]);
        let sidecar = dirs.dest.join("A001.xmp");
        let creator = exiftool
            .execute(&[
                "-XMP-dc:Creator".to_string(),
                "-s3".to_string(),
                sidecar.to_string_lossy().into_owned(),
            ])
            .unwrap();
        assert_eq!(creator.trim(), "Fotograf");
        assert_eq!(
            files_below(&dirs.dest),
            [PathBuf::from("A001.ARW"), PathBuf::from("A001.xmp")]
        );
    }

    /// With the app's own options RawStride writes the template in the copied sidecar (T731): what it does
    /// not change is there byte for byte, which ExifTool's own form of the file would not give.
    #[cfg(windows)]
    #[test]
    fn with_the_apps_options_the_copied_sidecar_keeps_every_other_byte() {
        let mut exiftool = required_exiftool();
        let theirs = "<z:Own   z:a = '1' >\n<!-- theirs --></z:Own>";
        let place = "<Iptc4xmpExt:LocationCreated><rdf:Bag><rdf:li rdf:parseType='Resource'>\
            <Iptc4xmpExt:City>Lund</Iptc4xmpExt:City><z:Venue>Hall</z:Venue></rdf:li></rdf:Bag>\
            </Iptc4xmpExt:LocationCreated>";
        let start = format!(
            "<x:xmpmeta xmlns:x='adobe:ns:meta/'>\
             <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
             <rdf:Description rdf:about='' \
             xmlns:Iptc4xmpExt='http://iptc.org/std/Iptc4xmpExt/2008-02-29/' \
             xmlns:z='http://example.com/z/'>{place}{theirs}\
             </rdf:Description></rdf:RDF></x:xmpmeta>"
        );
        let dirs = TempDirs::new("app-options");
        dirs.write_image("A001.ARW", b"not really a raw file");
        dirs.write_image("A001.xmp", start.as_bytes());
        let mut worker =
            ImportWorker::start(Some(test_journal(&dirs)), Arc::new(NoImageCheck)).unwrap();
        let options = crate::Settings::default().edit_options();
        let id = worker
            .run(dirs.form(""), options, Some(creator_template()))
            .unwrap();

        let done = done_event(&worker, id);

        assert!(done.failed.is_empty(), "{:?}", done.failed);
        assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
        let sidecar = dirs.dest.join("A001.xmp");
        let now = fs::read_to_string(&sidecar).unwrap();
        assert!(now.contains(theirs) && now.contains(place), "{now}");
        let creator = exiftool
            .execute(&[
                "-XMP-dc:Creator".to_string(),
                "-s3".to_string(),
                sidecar.to_string_lossy().into_owned(),
            ])
            .unwrap();
        assert_eq!(creator.trim(), "Fotograf");
        assert_eq!(
            fs::read(dirs.dest.join("A001.ARW")).unwrap(),
            b"not really a raw file"
        );
    }

    // ---------- the template through several write processes (ADR 0007 §9.6 point 2, T268) ----------

    /// How long the tests below wait for a condition.
    const POOL_LIMIT: Duration = Duration::from_secs(20);

    /// Waits until `done` holds, at most [`POOL_LIMIT`]; fails with `what` otherwise.
    fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
        let deadline = Instant::now() + POOL_LIMIT;
        while !done() {
            assert!(Instant::now() < deadline, "timed out waiting until {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The file names in the observed fake's `log`, in the order logged.
    fn logged(log: &Path) -> Vec<String> {
        fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .map(|line| file_name(Path::new(line)))
            .collect()
    }

    /// A write context with `processes` write processes over the observed fake answering `-ver`
    /// with `version`, its log and the file that lets held commands answer, both in `dirs`.
    fn observed_write(
        dirs: &TempDirs,
        version: &str,
        processes: usize,
    ) -> (WriteContext, PathBuf, PathBuf) {
        let log = dirs.root.join("fake-log.txt");
        let hold_until = dirs.root.join("fake-go");
        let program = std::env::current_exe().unwrap();
        let args = fake_exiftool_args_observed(version, &log, &hold_until);
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        let write = WriteContext {
            backend: Arc::new(ExifToolFactory::new(&program.to_string_lossy(), &args)),
            journal: Some(test_journal(dirs)),
            checks: Arc::new(NoImageCheck),
            write_processes: processes,
        };
        (write, log, hold_until)
    }

    /// A plan of one copied destination JPEG per name (each its own shot), the files in place.
    fn copied_jpegs(
        dirs: &TempDirs,
        names: &[&str],
    ) -> (rawstride_ingest::Plan, rawstride_ingest::Options) {
        let options = dirs.options("");
        let items = names
            .iter()
            .map(|name| {
                write_file(&options.dest.join(name));
                plan_item(dirs, name, true, false)
            })
            .collect();
        (rawstride_ingest::Plan { items }, options)
    }

    /// A template that writes the creator (T294: a template file of the field the tests set in
    /// the dialog's form before).
    fn creator_template() -> TemplateFile {
        TemplateFile::new(
            vec![(
                "dc:creator".to_string(),
                rawstride_metadata::value::Value::List(vec!["Fotograf".to_string()]),
            )],
            Vec::new(),
        )
    }

    #[derive(Default)]
    struct FakeBackendFactory {
        starts: AtomicUsize,
        writes: Arc<Mutex<Vec<String>>>,
        /// How often a note of a write was taken.
        notes_taken: Arc<AtomicUsize>,
        break_first: bool,
        /// A write of `A001.jpg` keeps another program's version, and the two after it are stopped
        /// by one.
        meanwhile: bool,
        /// The note of a successful write to a file of that name (T730).
        notes: HashMap<&'static str, WriteNote>,
    }

    impl BackendFactory for FakeBackendFactory {
        fn start(&self) -> rawstride_metadata::Result<Box<dyn MetadataBackend>> {
            let start = self.starts.fetch_add(1, Ordering::Relaxed);
            Ok(Box::new(FakeImportBackend {
                writes: Arc::clone(&self.writes),
                notes_taken: Arc::clone(&self.notes_taken),
                break_after_write: self.break_first && start == 0,
                broken: false,
                meanwhile: self.meanwhile,
                notes: self.notes.clone(),
                last: None,
            }))
        }
    }

    struct FakeImportBackend {
        writes: Arc<Mutex<Vec<String>>>,
        notes_taken: Arc<AtomicUsize>,
        break_after_write: bool,
        broken: bool,
        meanwhile: bool,
        notes: HashMap<&'static str, WriteNote>,
        /// The file written last, until its note is taken.
        last: Option<String>,
    }

    fn unexpected_backend_call() -> rawstride_metadata::Error {
        rawstride_metadata::Error::ExifTool("unexpected call to the import test backend".into())
    }

    impl MetadataBackend for FakeImportBackend {
        fn version(&mut self) -> rawstride_metadata::Result<ToolVersion> {
            Ok(ToolVersion {
                major: 13,
                minor: 64,
            })
        }

        fn is_broken(&self) -> bool {
            self.broken
        }

        fn read_folder_values(
            &mut self,
            _images: &[PathBuf],
        ) -> rawstride_metadata::Result<FolderValues> {
            Err(unexpected_backend_call())
        }

        fn read_metadata(
            &mut self,
            _image: &Path,
            _fallback: Fallback,
        ) -> rawstride_metadata::Result<MetadataRead> {
            Err(unexpected_backend_call())
        }

        fn read_metadata_many(
            &mut self,
            images: &[PathBuf],
            _fallback: Fallback,
        ) -> Vec<(PathBuf, rawstride_metadata::Result<MetadataRead>)> {
            images
                .iter()
                .map(|image| (image.clone(), Err(unexpected_backend_call())))
                .collect()
        }

        fn read_focus_point(
            &mut self,
            _image: &Path,
        ) -> rawstride_metadata::Result<Option<FocusPoint>> {
            Err(unexpected_backend_call())
        }

        fn read_camera_data(&mut self, _image: &Path) -> rawstride_metadata::Result<CameraData> {
            Err(unexpected_backend_call())
        }

        fn write_rating_safely(
            &mut self,
            _image: &Path,
            _change: &RatingChange,
            _options: &EditOptions,
            _checks: &dyn ImageCheck,
            _journal: &Journal,
        ) -> Result<WriteReport, EditError> {
            Err(EditError::Read(unexpected_backend_call()))
        }

        fn write_orientation_safely(
            &mut self,
            _image: &Path,
            _orientation: u16,
            _options: &EditOptions,
            _checks: &dyn ImageCheck,
            _journal: &Journal,
        ) -> Result<WriteReport, EditError> {
            Err(EditError::Read(unexpected_backend_call()))
        }

        fn write_capture_time_safely(
            &mut self,
            _image: &Path,
            _change: &CaptureTimeChange,
            _options: &EditOptions,
            _checks: &dyn ImageCheck,
            _journal: &Journal,
        ) -> Result<CaptureTimeReport, EditError> {
            Err(EditError::Read(unexpected_backend_call()))
        }

        fn write_edits_safely(
            &mut self,
            _image: &Path,
            _edits: &[Edit],
            _options: &EditOptions,
            _checks: &dyn ImageCheck,
            _journal: &Journal,
        ) -> Result<EditReport, EditError> {
            Err(EditError::Read(unexpected_backend_call()))
        }

        fn apply_template_file_safely(
            &mut self,
            image: &Path,
            _template: &TemplateFile,
            _options: &EditOptions,
            _checks: &dyn ImageCheck,
            _journal: &Journal,
        ) -> Result<EditReport, EditError> {
            if self.broken {
                return Err(EditError::Read(unexpected_backend_call()));
            }
            self.writes.lock().unwrap().push(file_name(image));
            self.last = Some(file_name(image));
            self.broken = self.break_after_write;
            let report = match file_name(image).as_str() {
                "A001.jpg" if self.meanwhile => WriteReport::WrittenAndKept {
                    target: image.to_path_buf(),
                    kept: image.with_file_name("A001.pwbak-1.xmp"),
                },
                "A002.jpg" if self.meanwhile => return Err(stopped(image, Meanwhile::Changed)),
                "A003.jpg" if self.meanwhile => return Err(stopped(image, Meanwhile::Removed)),
                _ => WriteReport::Unchanged,
            };
            Ok(EditReport {
                report,
                notices: Vec::new(),
            })
        }

        fn take_write_note(&mut self) -> Option<rawstride_metadata::WriteNote> {
            self.notes_taken.fetch_add(1, Ordering::Relaxed);
            self.notes.get(self.last.take()?.as_str()).cloned()
        }
    }

    fn stopped(image: &Path, meanwhile: Meanwhile) -> EditError {
        EditError::Write(SafeWriteError {
            file: image.to_path_buf(),
            stage: Stage::Replace,
            original: OriginalState::Intact,
            reason: "the reason".to_string(),
            locked: false,
            meanwhile: Some(meanwhile),
            left_over: false,
        })
    }

    /// With one process and with a pool: the kept version is told when its write has answered, and
    /// again in the finished import; the other images are written all the same.
    #[test]
    fn a_kept_version_and_a_stopped_write_are_told_with_one_process_and_with_a_pool() {
        for processes in [1, 2] {
            let dirs = TempDirs::new(&format!("meanwhile-{processes}"));
            for name in ["A001.jpg", "A002.jpg", "A003.jpg", "A004.jpg"] {
                dirs.write_image(name, name.as_bytes());
            }
            let factory = Arc::new(FakeBackendFactory {
                meanwhile: true,
                ..FakeBackendFactory::default()
            });
            let mut worker = ImportWorker::start_with_backend(
                factory.clone(),
                Some(test_journal(&dirs)),
                Arc::new(NoImageCheck),
                processes,
            )
            .unwrap();
            worker
                .run(
                    dirs.form(""),
                    EditOptions::default(),
                    Some(creator_template()),
                )
                .unwrap();
            let mut told = Vec::new();
            let mut done = loop {
                match next_event(&worker) {
                    ImportEvent::VersionKept { text } => told.push(text),
                    ImportEvent::Done { done, .. } => break done,
                    _ => {}
                }
            };
            assert_eq!(
                told,
                [
                    "A001.jpg: saved, but another program changed the file at the same moment; \
                     its version is kept as A001.pwbak-1.xmp"
                ]
            );
            assert_eq!(done.kept_versions, told, "{processes}");
            done.iptc_errors.sort();
            assert_eq!(
                done.iptc_errors,
                [
                    "A002.jpg: another program was saving the file at the same time; nothing was \
                     saved",
                    "A003.jpg: another program removed the file while it was being saved; \
                     nothing was saved",
                ]
            );
            assert_eq!(factory.writes.lock().unwrap().len(), 4);
            // How each was made is taken too, also of the two that failed (T728).
            assert_eq!(factory.notes_taken.load(Ordering::Relaxed), 4);
        }
    }

    /// What a template's write says of `text` in a list that it left, or in an entry it wrote.
    fn note_of(text: &str, is_left: bool) -> WriteNote {
        use rawstride_metadata::{
            Detail, EntryDetails, LeftList, LeftReason, Report, SidecarWriter,
        };
        let property = "Iptc4xmpExt:LocationCreated";
        let details = vec![Detail {
            name: "Venue".into(),
            text: text.into(),
            known: None,
            is_empty: false,
        }];
        let mut report = Report::default();
        if is_left {
            report.left.push(LeftList {
                property,
                texts: Vec::new(),
                field: None,
                reason: LeftReason::WouldBeLost,
                details,
                is_unreadable: false,
                is_only_position: false,
            });
        } else {
            report.kept.push(EntryDetails {
                property,
                texts: vec!["Umeå".into()],
                outer_texts: 0,
                field: None,
                details,
            });
        }
        WriteNote {
            writer: Some(SidecarWriter::RawStride),
            refusal: None,
            report,
        }
    }

    /// With one process and with a pool, with and without a backup: each image's lines are told
    /// once, when its write has answered, and again in the finished import. The number of images
    /// comes last and counts an image once, also when it was written in the backup too, and the
    /// failed ones with those that were left (T730).
    #[test]
    fn what_a_templates_write_kept_and_left_is_told_once_for_each_image() {
        for (processes, has_backup, second_is_left) in [
            (1, false, true),
            (2, false, true),
            (1, true, true),
            (2, true, true),
            (1, true, false),
            (2, false, false),
        ] {
            let what = format!("{processes}-{has_backup}-{second_is_left}");
            let dirs = TempDirs::new(&format!("notes-{what}"));
            for name in ["A001.jpg", "A002.jpg", "A004.jpg", "A005.jpg", "A006.jpg"] {
                dirs.write_image(name, name.as_bytes());
            }
            let factory = Arc::new(FakeBackendFactory {
                // A002 fails.
                meanwhile: true,
                notes: HashMap::from([
                    ("A002.jpg", note_of("never told", true)),
                    ("A004.jpg", note_of("Umeå", true)),
                    ("A005.jpg", note_of("Lund", second_is_left)),
                ]),
                ..FakeBackendFactory::default()
            });
            let mut worker = ImportWorker::start_with_backend(
                factory.clone(),
                Some(test_journal(&dirs)),
                Arc::new(NoImageCheck),
                processes,
            )
            .unwrap();
            let mut form = dirs.form("");
            if has_backup {
                form.backup_on = true;
                form.backup = dirs.root.join("backup").to_string_lossy().into_owned();
            }
            worker
                .run(form, EditOptions::default(), Some(creator_template()))
                .unwrap();
            let mut told = NoteLines::default();
            let mut count = None;
            let done = loop {
                match next_event(&worker) {
                    ImportEvent::SaveNote { lines } => {
                        assert_eq!(count, None, "{what}: the number comes last");
                        told.append(lines);
                    }
                    ImportEvent::LeftCount { text } => {
                        assert_eq!(count.replace(text), None, "{what}: once");
                    }
                    ImportEvent::Done { done, .. } => break done,
                    _ => {}
                }
            };
            let writes = if has_backup { 10 } else { 5 };
            assert_eq!(factory.writes.lock().unwrap().len(), writes, "{what}");
            assert_eq!(*done.note, told, "{what}");
            assert_eq!(done.left_count, count, "{what}");
            let left = |file: &str, text: &str| {
                format!(
                    "{file}: Location Created was not saved, because \"Venue: {text}\" would have \
                     been lost. The other changes were saved."
                )
            };
            told.unsaved.sort();
            if second_is_left {
                let expected = [left("A004.jpg", "Umeå"), left("A005.jpg", "Lund")];
                assert_eq!(told.unsaved, expected, "{what}");
                assert_eq!(told.other, [""; 0], "{what}");
                let expected = "3 of 5 images were not saved completely.";
                assert_eq!(count.as_deref(), Some(expected), "{what}");
            } else {
                assert_eq!(told.unsaved, [left("A004.jpg", "Umeå")], "{what}");
                let kept = "A005.jpg: Location Created (Umeå) kept \"Venue: Lund\", which RawStride does \
                            not know. To remove it, remove the whole entry.";
                assert_eq!(told.other, [kept], "{what}");
                assert_eq!(count, None, "{what}: only one was left");
            }
        }
    }

    #[test]
    fn a_broken_import_backend_is_replaced_before_the_next_write() {
        let dirs = TempDirs::new("backend-restart");
        dirs.write_image("A001.jpg", b"first image");
        dirs.write_image("A002.jpg", b"second image");
        let factory = Arc::new(FakeBackendFactory {
            break_first: true,
            ..FakeBackendFactory::default()
        });
        let mut worker = ImportWorker::start_with_backend(
            factory.clone(),
            Some(test_journal(&dirs)),
            Arc::new(NoImageCheck),
            1,
        )
        .unwrap();
        let id = worker
            .run(
                dirs.form(""),
                EditOptions::default(),
                Some(creator_template()),
            )
            .unwrap();

        let done = done_event(&worker, id);
        assert_eq!(done.copied, 2);
        assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
        assert_eq!(factory.starts.load(Ordering::Relaxed), 2);
        assert_eq!(
            factory.writes.lock().unwrap().as_slice(),
            ["A001.jpg", "A002.jpg"]
        );
    }

    #[test]
    fn a_healthy_import_backend_is_reused_across_imports() {
        let first = TempDirs::new("backend-first-import");
        let second = TempDirs::new("backend-second-import");
        first.write_image("A001.jpg", b"first image");
        first.write_image("A002.jpg", b"second image");
        second.write_image("B001.jpg", b"third image");
        second.write_image("B002.jpg", b"fourth image");
        let factory = Arc::new(FakeBackendFactory::default());
        let mut worker = ImportWorker::start_with_backend(
            factory.clone(),
            Some(test_journal(&first)),
            Arc::new(NoImageCheck),
            1,
        )
        .unwrap();

        for dirs in [&first, &second] {
            let id = worker
                .run(
                    dirs.form(""),
                    EditOptions::default(),
                    Some(creator_template()),
                )
                .unwrap();
            let done = done_event(&worker, id);
            assert_eq!(done.copied, 2);
            assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
            assert_eq!(factory.starts.load(Ordering::Relaxed), 1);
        }
        assert_eq!(
            factory.writes.lock().unwrap().as_slice(),
            ["A001.jpg", "A002.jpg", "B001.jpg", "B002.jpg"],
        );
    }

    #[test]
    fn the_import_pool_writes_with_the_supplied_backend_factory() {
        let dirs = TempDirs::new("backend-pooled-import");
        dirs.write_image("A001.jpg", b"first image");
        dirs.write_image("A002.jpg", b"second image");
        let factory = Arc::new(FakeBackendFactory::default());
        let write = WriteContext {
            backend: factory.clone(),
            journal: Some(test_journal(&dirs)),
            checks: Arc::new(NoImageCheck),
            write_processes: 4,
        };
        let mut backend_instance = None;
        let (_, done) = import_events(
            &dirs.form(""),
            Some(creator_template()),
            &AtomicBool::new(false),
            &write,
            &mut backend_instance,
        );

        assert_eq!(done.copied, 2);
        assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
        assert!(backend_instance.is_none());
        let mut writes = factory.writes.lock().unwrap().clone();
        writes.sort();
        assert_eq!(writes, ["A001.jpg", "A002.jpg"]);
    }

    /// The images of the `Placed` events in `receiver`, in the order sent.
    fn placed_events(receiver: &Receiver<ImportEvent>) -> Vec<Vec<PathBuf>> {
        receiver
            .try_iter()
            .map(|event| match event {
                ImportEvent::Placed { id: 5, images } => images,
                event => panic!("unexpected event: {event:?}"),
            })
            .collect()
    }

    /// With two processes a shot's `Placed` waits for its template write: none while the write
    /// is held back (the copy goes on), and it comes once the write has answered.
    #[test]
    fn with_two_processes_a_shot_is_placed_after_its_template_write_answered() {
        let dirs = TempDirs::new("pool-placed-after-write");
        let (plan, options) = copied_jpegs(&dirs, &["A001pwhold.jpg"]);
        let (write, log, hold_until) = observed_write(&dirs, "13.64", 2);
        let cancel = AtomicBool::new(false);
        let mut exiftool = None;
        let (events, receiver) = mpsc::channel();
        let mut shot_writer = ShotWriter::new(
            &plan,
            &options,
            Some(creator_template()),
            IptcRuntime {
                id: 5,
                options: EditOptions::default(),
                cancel: &cancel,
                events: &events,
                backend_instance: &mut exiftool,
                write: &write,
            },
        );

        shot_writer.file_done(1);
        wait_until("the write started", || logged(&log) == ["A001pwhold.jpg"]);
        for _ in 0..20 {
            shot_writer.take_answers();
            shot_writer.place_ready();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(placed_events(&receiver), Vec::<Vec<PathBuf>>::new());
        assert_eq!(shot_writer.tickets.len(), 1);

        fs::write(&hold_until, b"").unwrap();
        let TemplateWrites {
            iptc_errors,
            cancelled,
            ..
        } = shot_writer.finish();

        assert_eq!(
            placed_events(&receiver),
            [vec![options.dest.join("A001pwhold.jpg")]]
        );
        // The fake's answer to the safe write's read is not metadata: the write fails, and the
        // image is placed anyway, as with one process.
        assert_eq!(iptc_errors.len(), 1, "{iptc_errors:?}");
        assert!(
            iptc_errors[0].starts_with("A001pwhold.jpg: "),
            "{iptc_errors:?}"
        );
        assert!(!cancelled);
        assert!(exiftool.is_none());
    }

    /// The second shot's write answers while the first shot's is held back: the second shot
    /// waits, and both are placed in shot order.
    #[test]
    fn with_two_processes_shots_are_placed_in_shot_order_when_a_later_write_answers_first() {
        let dirs = TempDirs::new("pool-placed-order");
        let (plan, options) = copied_jpegs(&dirs, &["A001pwhold.jpg", "A002.jpg"]);
        let (write, log, hold_until) = observed_write(&dirs, "13.64", 2);
        let cancel = AtomicBool::new(false);
        let mut exiftool = None;
        let (events, receiver) = mpsc::channel();
        let mut shot_writer = ShotWriter::new(
            &plan,
            &options,
            Some(creator_template()),
            IptcRuntime {
                id: 5,
                options: EditOptions::default(),
                cancel: &cancel,
                events: &events,
                backend_instance: &mut exiftool,
                write: &write,
            },
        );

        shot_writer.file_done(1);
        shot_writer.file_done(2);
        // The fake logs a held write when its process gets to it, which on a slow machine can
        // come after the second shot's write has answered: both are waited for.
        wait_until(
            "the second shot's write answered and the first shot's started",
            || {
                shot_writer.take_answers();
                shot_writer.place_ready();
                shot_writer.tickets.len() == 1
                    && logged(&log).contains(&"A001pwhold.jpg".to_string())
            },
        );
        assert_eq!(placed_events(&receiver), Vec::<Vec<PathBuf>>::new());

        fs::write(&hold_until, b"").unwrap();
        let TemplateWrites {
            iptc_errors,
            cancelled,
            ..
        } = shot_writer.finish();

        assert_eq!(
            placed_events(&receiver),
            [
                vec![options.dest.join("A001pwhold.jpg")],
                vec![options.dest.join("A002.jpg")],
            ]
        );
        assert_eq!(iptc_errors.len(), 2, "{iptc_errors:?}");
        assert!(!cancelled);
    }

    /// A cancel while two writes run (held back) and one waits: the waiting write and the shot
    /// finished after the cancel are never started and add no line, the running writes finish,
    /// and no shot is placed, not even the one whose write had answered and that waited for the
    /// first shot.
    #[test]
    fn with_two_processes_a_cancel_starts_no_write_and_places_nothing_more() {
        let dirs = TempDirs::new("pool-cancel");
        let (plan, options) = copied_jpegs(
            &dirs,
            &[
                "A001pwhold.jpg",
                "A002.jpg",
                "A003pwhold.jpg",
                "A004.jpg",
                "A005.jpg",
            ],
        );
        let (write, log, hold_until) = observed_write(&dirs, "13.64", 2);
        let cancel = AtomicBool::new(false);
        let mut exiftool = None;
        let (events, receiver) = mpsc::channel();
        let mut shot_writer = ShotWriter::new(
            &plan,
            &options,
            Some(creator_template()),
            IptcRuntime {
                id: 5,
                options: EditOptions::default(),
                cancel: &cancel,
                events: &events,
                backend_instance: &mut exiftool,
                write: &write,
            },
        );

        // A001 and A003 hold both processes; A002 has answered; A004 waits.
        shot_writer.file_done(4);
        wait_until("A001 and A003 run and A002 answered", || {
            shot_writer.take_answers();
            let logged = logged(&log);
            logged.contains(&"A001pwhold.jpg".to_string())
                && logged.contains(&"A003pwhold.jpg".to_string())
                && shot_writer.tickets.len() == 3
        });
        assert_eq!(placed_events(&receiver), Vec::<Vec<PathBuf>>::new());

        cancel.store(true, Ordering::Relaxed);
        shot_writer.file_done(5);
        fs::write(&hold_until, b"").unwrap();
        let TemplateWrites {
            iptc_errors,
            cancelled,
            ..
        } = shot_writer.finish();

        assert!(cancelled);
        assert_eq!(placed_events(&receiver), Vec::<Vec<PathBuf>>::new());
        let mut started = logged(&log);
        started.sort();
        assert_eq!(started, ["A001pwhold.jpg", "A002.jpg", "A003pwhold.jpg"]);
        let mut failed: Vec<String> = iptc_errors
            .iter()
            .map(|line| line.split(": ").next().unwrap_or_default().to_string())
            .collect();
        failed.sort();
        assert_eq!(failed, ["A001pwhold.jpg", "A002.jpg", "A003pwhold.jpg"]);
    }

    /// With two processes an ExifTool older than the lowest version is listed once with its
    /// version (whichever process answers first), writes nothing, and every shot is placed in
    /// shot order.
    #[test]
    fn with_two_processes_a_too_old_exiftool_is_listed_once_and_the_shots_are_placed() {
        let dirs = TempDirs::new("pool-too-old");
        let names = ["A001.jpg", "A002.jpg", "A003.jpg", "A004.jpg"];
        for (minute, name) in (0u64..).zip(names) {
            write_image_dated(&dirs, name, NOV_15 + 60 * minute);
        }
        let form = dirs.form("");
        let (write, _log, _hold_until) = observed_write(&dirs, "12.40", 2);

        let (seen, done) = import_events(
            &form,
            Some(creator_template()),
            &AtomicBool::new(false),
            &write,
            &mut None,
        );

        let placed: Vec<&Seen> = seen
            .iter()
            .filter(|seen| matches!(seen, Seen::Placed(_)))
            .collect();
        let expected: Vec<Seen> = names
            .iter()
            .map(|name| Seen::Placed(vec![dirs.dest.join(name)]))
            .collect();
        assert_eq!(placed, expected.iter().collect::<Vec<_>>());
        assert_eq!(done.iptc_errors.len(), 1, "{:?}", done.iptc_errors);
        let version = rawstride_metadata::ToolVersion {
            major: 12,
            minor: 40,
        };
        assert!(
            names
                .iter()
                .any(|name| done.iptc_errors[0] == exiftool_too_old_text(name, version)),
            "{:?}",
            done.iptc_errors
        );
        assert_eq!(done.copied, 4);
        for name in names {
            assert_eq!(fs::read(dirs.dest.join(name)).unwrap(), name.as_bytes());
        }
    }

    /// With two processes and no template no pool is started, and a cancel that comes after the
    /// last progress call is not counted, as with one process: every shot placed, not cancelled.
    #[test]
    fn with_two_processes_and_no_template_a_cancel_after_the_last_file_is_not_counted() {
        let dirs = TempDirs::new("pool-late-cancel");
        let (plan, options) = copied_jpegs(&dirs, &["A001.jpg", "A002.jpg"]);
        let (write, _log, _hold_until) = observed_write(&dirs, "13.64", 2);
        let cancel = AtomicBool::new(false);
        let mut exiftool = None;
        let (events, receiver) = mpsc::channel();
        let mut shot_writer = ShotWriter::new(
            &plan,
            &options,
            None,
            IptcRuntime {
                id: 5,
                options: EditOptions::default(),
                cancel: &cancel,
                events: &events,
                backend_instance: &mut exiftool,
                write: &write,
            },
        );

        shot_writer.file_done(1);
        shot_writer.file_done(2);
        cancel.store(true, Ordering::Relaxed);
        assert!(shot_writer.pool.is_none());
        let TemplateWrites {
            iptc_errors,
            cancelled,
            ..
        } = shot_writer.finish();

        assert!(!cancelled);
        assert!(iptc_errors.is_empty(), "{iptc_errors:?}");
        assert_eq!(
            placed_events(&receiver),
            [
                vec![options.dest.join("A001.jpg")],
                vec![options.dest.join("A002.jpg")],
            ]
        );
    }

    /// With two processes and no journal nothing is written: one line, and both shots placed.
    #[test]
    fn with_two_processes_and_no_journal_one_line_and_every_shot_is_placed() {
        let dirs = TempDirs::new("pool-no-journal");
        two_shots(&dirs);
        let form = dirs.form("");
        let (mut write, log, _hold_until) = observed_write(&dirs, "13.64", 2);
        write.journal = None;

        let (seen, done) = import_events(
            &form,
            Some(creator_template()),
            &AtomicBool::new(false),
            &write,
            &mut None,
        );

        let placed: Vec<&Seen> = seen
            .iter()
            .filter(|seen| matches!(seen, Seen::Placed(_)))
            .collect();
        assert_eq!(
            placed,
            [
                &Seen::Placed(vec![dirs.dest.join("A001.ARW"), dirs.dest.join("A001.JPG")]),
                &Seen::Placed(vec![dirs.dest.join("A002.ARW")]),
            ]
        );
        assert_eq!(
            done.iptc_errors,
            ["A001.ARW: the write log could not be opened"]
        );
        assert_eq!(logged(&log), Vec::<String>::new());
    }

    /// An import of six JPEGs with two write processes: the template is in every file, no
    /// temporary file is left and the journal is empty. Needs ExifTool on PATH; the safe write
    /// uses Windows file operations.
    #[cfg(windows)]
    #[test]
    fn with_two_processes_the_template_is_written_safely_to_six_imported_jpegs() {
        let mut exiftool = required_exiftool();
        let dirs = TempDirs::new("pool-six-jpegs");
        let names: Vec<String> = (1..=6).map(|n| format!("A{n:03}.jpg")).collect();
        for name in &names {
            dirs.write_image(name, jpeg_fixture::SMALL);
        }
        let journal_folder = dirs.root.join("journal");
        let journal = Journal::open(&journal_folder).unwrap();
        let mut worker =
            ImportWorker::start_with_processes(Some(journal), Arc::new(NoImageCheck), 2).unwrap();
        let form = dirs.form("");
        let id = worker
            .run(form, EditOptions::default(), Some(creator_template()))
            .unwrap();

        let done = done_event(&worker, id);

        assert_eq!(done.copied, 6);
        assert!(done.iptc_errors.is_empty(), "{:?}", done.iptc_errors);
        for name in &names {
            let read = exiftool
                .read_metadata(
                    &dirs.dest.join(name),
                    rawstride_metadata::iim::Fallback::Windows1252,
                )
                .unwrap();
            assert_eq!(
                read.reconciled
                    .metadata
                    .get("dc:creator")
                    .map(|stored| stored.value.clone()),
                Some(rawstride_metadata::value::Value::List(vec![
                    "Fotograf".to_string()
                ])),
                "{name}"
            );
        }
        let expected: Vec<PathBuf> = names.iter().map(PathBuf::from).collect();
        assert_eq!(files_below(&dirs.dest), expected);
        assert_eq!(files_below(&journal_folder), Vec::<PathBuf>::new());
    }
}
