//! The GPX files of the Match GPX Track window, read and prepared in the background (ADR 0028 L7).

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use rawstride_map::{GpxError, GpxFile, GpxTime, GpxTrack, TrackMatcher};

/// Files read at the same time: one near the size limit needs about 150 MB while it is read.
const MAX_READS: usize = 3;

/// Reads one GPX file; `read_gpx` except in tests.
pub type ReadGpx = Arc<dyn Fn(&Path) -> Result<GpxFile, GpxError> + Send + Sync>;
type Wake = Arc<dyn Fn() + Send + Sync>;

/// Tells one adding of a file from every other, also of the same file.
type FileId = u64;

#[derive(Debug)]
pub struct ListedGpx {
    pub path: PathBuf,
    pub state: GpxState,
    id: FileId,
    /// A thread has been started for it.
    started: bool,
}

impl ListedGpx {
    /// Tells this adding of the file from every other in the same window.
    pub fn id(&self) -> u64 {
        self.id
    }
}

#[derive(Debug)]
pub enum GpxState {
    Reading,
    Refused(GpxError),
    Usable(UsableGpx),
}

#[derive(Debug)]
pub struct UsableGpx {
    /// At least one, each with at least one point.
    pub tracks: Arc<Vec<GpxTrack>>,
    /// Points left out because their time or position could not be used.
    pub skipped: usize,
    pub earliest: GpxTime,
    pub latest: GpxTime,
}

impl UsableGpx {
    fn new(file: GpxFile) -> Result<Self, GpxError> {
        let times = || {
            file.tracks
                .iter()
                .flat_map(|track| &track.points)
                .map(|point| point.time)
        };
        let (Some(earliest), Some(latest)) = (times().min(), times().max()) else {
            return Err(GpxError::NoUsablePoint {
                skipped: file.skipped,
            });
        };
        Ok(Self {
            tracks: Arc::new(file.tracks),
            skipped: file.skipped,
            earliest,
            latest,
        })
    }
}

struct Prepared {
    /// The files the tracks are from, in order.
    files: Vec<FileId>,
    matcher: TrackMatcher,
}

struct ToPrepare {
    files: Vec<FileId>,
    tracks: Vec<Arc<Vec<GpxTrack>>>,
}

enum Answer {
    Read(FileId, Result<UsableGpx, GpxError>),
    Prepared(Prepared),
}

/// Dropping it leaves a read under way to end by itself, unheard.
pub(crate) struct GpxFiles {
    /// In the order they were added.
    files: Vec<ListedGpx>,
    last_id: FileId,
    read: ReadGpx,
    wake: Wake,
    reply: Sender<Answer>,
    answers: Receiver<Answer>,
    prepare: Sender<ToPrepare>,
    /// The files last sent to be prepared.
    requested: Vec<FileId>,
    prepared: Option<Prepared>,
}

impl fmt::Debug for GpxFiles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpxFiles").finish_non_exhaustive()
    }
}

impl GpxFiles {
    pub(crate) fn start(read: ReadGpx, wake: Wake) -> io::Result<Self> {
        let (reply, answers) = mpsc::channel();
        let (prepare, waiting) = mpsc::channel();
        let (prepared, woken) = (reply.clone(), wake.clone());
        thread::Builder::new()
            .name("gpx-tracks".into())
            .spawn(move || prepare_tracks(&waiting, &prepared, &*woken))?;
        Ok(Self {
            files: Vec::new(),
            last_id: 0,
            read,
            wake,
            reply,
            answers,
            prepare,
            requested: Vec::new(),
            prepared: None,
        })
    }

    /// False when the file is there already. One that was refused may have been mended since: it is
    /// read again, as a new file in the old one's place (L7-Q59).
    pub(crate) fn add(&mut self, path: PathBuf) -> bool {
        let mut files = self.files.iter_mut();
        let there = files.find(|file| is_same(&file.path, &path));
        if there
            .as_ref()
            .is_some_and(|file| !matches!(file.state, GpxState::Refused(_)))
        {
            return false;
        }
        self.last_id += 1;
        let new = ListedGpx {
            path,
            state: GpxState::Reading,
            id: self.last_id,
            started: false,
        };
        match there {
            Some(refused) => *refused = new,
            None => self.files.push(new),
        }
        self.go_on();
        true
    }

    /// False when the file is not there.
    pub(crate) fn remove(&mut self, path: &Path) -> bool {
        let before = self.files.len();
        self.files.retain(|file| !is_same(&file.path, path));
        self.go_on();
        self.files.len() != before
    }

    pub(crate) fn listed(&self) -> &[ListedGpx] {
        &self.files
    }

    /// Takes the answers that have come.
    pub(crate) fn poll(&mut self) {
        while let Ok(answer) = self.answers.try_recv() {
            match answer {
                Answer::Read(id, read) => {
                    if let Some(file) = self.files.iter_mut().find(|file| file.id == id) {
                        file.state = read.map_or_else(GpxState::Refused, GpxState::Usable);
                    }
                }
                Answer::Prepared(prepared) => self.prepared = Some(prepared),
            }
        }
        self.go_on();
    }

    /// The tracks of exactly the present files, with those files.
    pub(crate) fn matcher(&self) -> Option<(&[FileId], &TrackMatcher)> {
        let usable = self.usable()?;
        self.prepared
            .as_ref()
            .filter(|prepared| !usable.is_empty() && prepared.files == usable)
            .map(|prepared| (prepared.files.as_slice(), &prepared.matcher))
    }

    /// Whether a file is still being read or the tracks prepared.
    pub(crate) fn calculating(&self) -> bool {
        self.matcher().is_none() && self.usable().is_none_or(|usable| !usable.is_empty())
    }

    /// Whether no file is there, or none of them has tracks and none is being read.
    pub(crate) fn without_tracks(&self) -> bool {
        self.usable().is_some_and(|usable| usable.is_empty())
    }

    /// The files with tracks, or `None` while any file is being read.
    fn usable(&self) -> Option<Vec<FileId>> {
        let mut usable = Vec::new();
        for file in &self.files {
            match file.state {
                GpxState::Reading => return None,
                GpxState::Refused(_) => {}
                GpxState::Usable(_) => usable.push(file.id),
            }
        }
        Some(usable)
    }

    /// Starts what can be done next: reads that wait, or else preparing the tracks.
    fn go_on(&mut self) {
        // A file taken away does not count, so one that hangs never holds up the others for good.
        let mut reading = self
            .files
            .iter()
            .filter(|file| file.started && matches!(file.state, GpxState::Reading))
            .count();
        for file in self.files.iter_mut().filter(|file| !file.started) {
            if reading >= MAX_READS {
                break;
            }
            file.started = true;
            match start_reading(file, &self.read, &self.reply, &self.wake) {
                Ok(()) => reading += 1,
                Err(error) => file.state = GpxState::Refused(GpxError::Unreadable(error)),
            }
        }

        let Some(usable) = self.usable() else {
            return;
        };
        if self
            .prepared
            .as_ref()
            .is_some_and(|prepared| prepared.files != usable)
        {
            self.prepared = None;
        }
        if usable.is_empty() || self.prepared.is_some() || self.requested == usable {
            return;
        }
        let tracks = self.files.iter().filter_map(|file| match &file.state {
            GpxState::Usable(usable) => Some(usable.tracks.clone()),
            _ => None,
        });
        let request = ToPrepare {
            files: usable.clone(),
            tracks: tracks.collect(),
        };
        if self.prepare.send(request).is_ok() {
            self.requested = usable;
        }
    }
}

fn start_reading(
    file: &ListedGpx,
    read: &ReadGpx,
    reply: &Sender<Answer>,
    wake: &Wake,
) -> io::Result<()> {
    let (id, path) = (file.id, file.path.clone());
    let (read, reply, wake) = (read.clone(), reply.clone(), wake.clone());
    thread::Builder::new()
        .name("gpx-read".into())
        .spawn(move || {
            let answer = read(&path).and_then(UsableGpx::new);
            if reply.send(Answer::Read(id, answer)).is_ok() {
                wake();
            }
        })
        .map(drop)
}

fn prepare_tracks(waiting: &Receiver<ToPrepare>, reply: &Sender<Answer>, wake: &dyn Fn()) {
    while let Ok(first) = waiting.recv() {
        let ToPrepare { files, tracks } = waiting.try_iter().last().unwrap_or(first);
        let matcher = match tracks.as_slice() {
            [one] => TrackMatcher::new(one),
            several => {
                let all: Vec<GpxTrack> = several
                    .iter()
                    .flat_map(|tracks| tracks.iter().cloned())
                    .collect();
                TrackMatcher::new(&all)
            }
        };
        drop(tracks);
        let prepared = Prepared { files, matcher };
        if reply.send(Answer::Prepared(prepared)).is_err() {
            return;
        }
        wake();
    }
}

/// The same file, also with other letter case (Windows).
fn is_same(a: &Path, b: &Path) -> bool {
    let lower = |path: &Path| path.to_str().map(|text| PathBuf::from(text.to_lowercase()));
    a == b || lower(a).is_some_and(|a| Some(a) == lower(b))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use rawstride_map::{GpxPoint, LatLon};

    use super::*;

    pub(crate) const DEADLINE: Duration = Duration::from_secs(30);

    /// A read that waits for the test's answer.
    pub(crate) struct Asked {
        pub path: PathBuf,
        answer: Sender<Result<GpxFile, GpxError>>,
    }

    impl Asked {
        pub(crate) fn answer(self, result: Result<GpxFile, GpxError>) {
            self.answer.send(result).unwrap();
        }
    }

    /// The test's side of the threads.
    pub(crate) struct Threads {
        asked: Receiver<Asked>,
        pub woken: Receiver<()>,
    }

    impl Threads {
        pub(crate) fn next_read(&self) -> Asked {
            self.asked
                .recv_timeout(DEADLINE)
                .expect("no file was asked for")
        }

        /// The next reads by the end of their file names: threads start in any order.
        pub(crate) fn reads<const N: usize>(&self, names: [&str; N]) -> [Asked; N] {
            let mut asked: Vec<_> = names.iter().map(|_| self.next_read()).collect();
            names.map(|name| {
                let at = asked.iter().position(|asked| asked.path.ends_with(name));
                asked.swap_remove(at.unwrap_or_else(|| panic!("{name} was not asked for")))
            })
        }

        pub(crate) fn wait(&self, what: &str) {
            if let Err(error) = self.woken.recv_timeout(DEADLINE) {
                panic!("waited for {what}: {error}");
            }
        }
    }

    pub(crate) fn threads() -> (ReadGpx, Wake, Threads) {
        let (ask, asked) = mpsc::channel();
        let ask = Mutex::new(ask);
        let read = move |path: &Path| {
            let (answer, answered) = mpsc::channel();
            let path = path.to_path_buf();
            let _ = ask.lock().unwrap().send(Asked { path, answer });
            // A test that ends without answering lets the thread end.
            answered.recv().unwrap_or(Err(GpxError::Damaged))
        };
        let (wake, woken) = mpsc::channel();
        let wake = move || {
            let _ = wake.send(());
        };
        (Arc::new(read), Arc::new(wake), Threads { asked, woken })
    }

    pub(crate) fn point(seconds: i64, lat: f64, altitude: Option<f64>) -> GpxPoint {
        GpxPoint {
            time: GpxTime { seconds, nanos: 0 },
            position: LatLon { lat, lon: 18.0 },
            altitude,
        }
    }

    pub(crate) fn gpx(points: Vec<GpxPoint>) -> GpxFile {
        GpxFile {
            tracks: vec![GpxTrack { points }],
            skipped: 0,
        }
    }

    fn started() -> (GpxFiles, Threads) {
        let (read, wake, threads) = threads();
        (GpxFiles::start(read, wake).unwrap(), threads)
    }

    fn wait_until_done(files: &mut GpxFiles, threads: &Threads) {
        files.poll();
        while files.calculating() {
            threads.wait(&format!(
                "the tracks, with these files: {:?}",
                files.listed()
            ));
            files.poll();
        }
    }

    fn wait_until_read(files: &mut GpxFiles, threads: &Threads) {
        files.poll();
        while files.usable().is_none() {
            threads.wait(&format!(
                "the reads, with these files: {:?}",
                files.listed()
            ));
            files.poll();
        }
    }

    fn names(files: &GpxFiles) -> Vec<&str> {
        let listed = files.listed().iter();
        listed.map(|file| file.path.to_str().unwrap()).collect()
    }

    #[test]
    fn the_same_file_counts_once_also_with_other_letter_case() {
        let (mut files, threads) = started();
        assert!(files.add("Trip/Dag Ö.gpx".into()));
        assert!(!files.add("Trip/Dag Ö.gpx".into()));
        assert!(!files.add("trip/DAG ö.GPX".into()));
        assert!(files.add("Trip/Day 2.gpx".into()));
        assert_eq!(names(&files), ["Trip/Dag Ö.gpx", "Trip/Day 2.gpx"]);
        threads.reads(["Dag Ö.gpx", "Day 2.gpx"]);
        assert!(threads.asked.try_recv().is_err());

        assert!(files.remove(Path::new("TRIP/dag ö.gpx")));
        assert!(!files.remove(Path::new("Trip/Dag Ö.gpx")));
        assert_eq!(names(&files), ["Trip/Day 2.gpx"]);
    }

    #[test]
    fn a_read_file_shows_its_tracks_times_and_skipped_points() {
        let (mut files, threads) = started();
        files.add("a.gpx".into());
        assert!(matches!(files.listed()[0].state, GpxState::Reading));
        assert!(files.calculating());
        let mut file = gpx(vec![point(500, 59.0, None), point(100, 59.0, None)]);
        file.tracks.push(GpxTrack {
            points: vec![point(900, 60.0, None), point(300, 60.0, None)],
        });
        file.skipped = 7;
        threads.next_read().answer(Ok(file.clone()));
        wait_until_done(&mut files, &threads);
        let GpxState::Usable(usable) = &files.listed()[0].state else {
            panic!("not read: {:?}", files.listed());
        };
        assert_eq!(*usable.tracks, file.tracks);
        assert_eq!(usable.skipped, 7);
        assert_eq!((usable.earliest.seconds, usable.latest.seconds), (100, 900));
    }

    #[test]
    fn a_damaged_file_keeps_its_error_and_the_good_one_is_used() {
        let (mut files, threads) = started();
        files.add("good.gpx".into());
        files.add("bad.gpx".into());
        let [good, bad] = threads.reads(["good.gpx", "bad.gpx"]);
        bad.answer(Err(GpxError::Damaged));
        good.answer(Ok(gpx(vec![point(0, 59.0, None)])));
        wait_until_done(&mut files, &threads);
        assert!(matches!(files.listed()[0].state, GpxState::Usable(_)));
        assert!(matches!(
            files.listed()[1].state,
            GpxState::Refused(GpxError::Damaged)
        ));
        assert!(files.matcher().is_some());

        // Without the good one there is nothing to wait for and nothing to match with.
        files.remove(Path::new("good.gpx"));
        assert!(!files.calculating());
        assert!(files.matcher().is_none());
    }

    #[test]
    fn a_file_added_again_is_read_again_and_the_late_answer_thrown_away() {
        let (mut files, threads) = started();
        files.add("a.gpx".into());
        let late = threads.next_read();
        files.remove(Path::new("a.gpx"));
        assert!(!files.calculating());
        files.add("a.gpx".into());
        let new = threads.next_read();

        late.answer(Ok(gpx(vec![point(1, 1.0, None)])));
        threads.wait("the late answer");
        files.poll();
        assert!(matches!(files.listed()[0].state, GpxState::Reading));
        assert!(files.matcher().is_none() && files.calculating());

        let file = gpx(vec![point(2, 2.0, None)]);
        new.answer(Ok(file.clone()));
        wait_until_done(&mut files, &threads);
        assert!(matches!(
            &files.listed()[0].state,
            GpxState::Usable(usable) if *usable.tracks == file.tracks
        ));
    }

    fn refused_with(file: &ListedGpx) -> &GpxError {
        let GpxState::Refused(error) = &file.state else {
            panic!("not refused: {file:?}");
        };
        error
    }

    #[test]
    fn a_refused_file_added_again_is_read_again_in_its_own_place() {
        let (mut files, threads) = started();
        for name in ["a.gpx", "bad.gpx", "c.gpx"] {
            files.add(name.into());
        }
        let [a, bad, c] = threads.reads(["a.gpx", "bad.gpx", "c.gpx"]);
        a.answer(Ok(gpx(vec![point(0, 59.0, None)])));
        bad.answer(Err(GpxError::Damaged));
        c.answer(Ok(gpx(vec![point(20, 59.0, None)])));
        wait_until_done(&mut files, &threads);
        let ids = |files: &GpxFiles| files.listed().iter().map(ListedGpx::id).collect::<Vec<_>>();
        let before = ids(&files);
        assert_eq!(files.matcher().unwrap().0, [before[0], before[2]]);

        // Refused once more, with another error.
        assert!(files.add("bad.gpx".into()));
        assert_eq!(names(&files), ["a.gpx", "bad.gpx", "c.gpx"]);
        assert!(matches!(files.listed()[1].state, GpxState::Reading));
        assert!(files.matcher().is_none() && files.calculating());
        threads.next_read().answer(Err(GpxError::NoTrack));
        wait_until_done(&mut files, &threads);
        assert!(matches!(
            refused_with(&files.listed()[1]),
            GpxError::NoTrack
        ));
        assert_eq!(files.matcher().unwrap().0, [before[0], before[2]]);

        // Mended.
        assert!(files.add("bad.gpx".into()));
        threads
            .next_read()
            .answer(Ok(gpx(vec![point(10, 59.0, None)])));
        wait_until_done(&mut files, &threads);
        assert_eq!(names(&files), ["a.gpx", "bad.gpx", "c.gpx"]);
        assert!(matches!(
            &files.listed()[1].state,
            GpxState::Usable(usable) if usable.earliest.seconds == 10
        ));
        let after = ids(&files);
        assert_eq!((after[0], after[2]), (before[0], before[2]));
        assert!(!before.contains(&after[1]));
        assert_eq!(files.matcher().unwrap().0, after);
    }

    #[test]
    fn a_late_answer_is_not_taken_for_a_refused_file_that_is_read_again() {
        let (mut files, threads) = started();
        files.add("a.gpx".into());
        let first = threads.next_read();
        files.remove(Path::new("a.gpx"));
        files.add("a.gpx".into());
        threads.next_read().answer(Err(GpxError::Damaged));
        wait_until_read(&mut files, &threads);
        assert!(matches!(
            refused_with(&files.listed()[0]),
            GpxError::Damaged
        ));
        assert!(files.add("a.gpx".into()));
        let last = threads.next_read();

        first.answer(Ok(gpx(vec![point(1, 1.0, None)])));
        threads.wait("the answer of the very first read");
        files.poll();
        assert!(matches!(files.listed()[0].state, GpxState::Reading));

        last.answer(Ok(gpx(vec![point(3, 3.0, None)])));
        wait_until_done(&mut files, &threads);
        assert!(matches!(
            &files.listed()[0].state,
            GpxState::Usable(usable) if usable.earliest.seconds == 3
        ));
    }

    #[test]
    fn a_usable_file_and_one_being_read_are_not_read_again() {
        let (mut files, threads) = started();
        files.add("usable.gpx".into());
        threads
            .next_read()
            .answer(Ok(gpx(vec![point(0, 59.0, None)])));
        wait_until_done(&mut files, &threads);
        files.add("reading.gpx".into());
        let reading = threads.next_read();
        let ids = |files: &GpxFiles| files.listed().iter().map(ListedGpx::id).collect::<Vec<_>>();
        let before = ids(&files);

        assert!(!files.add("usable.gpx".into()));
        assert!(!files.add("reading.gpx".into()));
        // A file read again has a new id, whether its thread has begun or not.
        assert_eq!(ids(&files), before);
        assert!(matches!(files.listed()[0].state, GpxState::Usable(_)));
        assert!(matches!(files.listed()[1].state, GpxState::Reading));
        // Its answer is still taken.
        reading.answer(Ok(gpx(vec![point(5, 59.0, None)])));
        wait_until_done(&mut files, &threads);
        assert_eq!(files.matcher().unwrap().0, before);
    }

    #[test]
    fn a_few_files_are_read_at_a_time_and_a_hanging_one_taken_away_makes_room() {
        let (mut files, threads) = started();
        for number in 0..=MAX_READS {
            files.add(format!("{number}.gpx").into());
        }
        let hanging: Vec<_> = (0..MAX_READS).map(|_| threads.next_read()).collect();
        assert!(!files.files[MAX_READS].started);
        files.remove(&hanging[0].path);
        assert!(
            threads
                .next_read()
                .path
                .ends_with(format!("{MAX_READS}.gpx"))
        );
    }

    #[test]
    fn a_file_that_cannot_be_used_does_not_prepare_the_tracks_again() {
        let (mut files, threads) = started();
        files.add("a.gpx".into());
        threads
            .next_read()
            .answer(Ok(gpx(vec![point(0, 59.0, None)])));
        wait_until_done(&mut files, &threads);
        files.add("b.gpx".into());
        assert!(files.matcher().is_none() && files.calculating());
        threads.next_read().answer(Err(GpxError::NoTrack));
        wait_until_read(&mut files, &threads);
        assert!(files.matcher().is_some() && !files.calculating());
    }

    #[test]
    fn a_file_taken_away_takes_its_tracks_at_once_and_the_others_are_prepared_again() {
        let (mut files, threads) = started();
        files.add("a.gpx".into());
        files.add("b.gpx".into());
        for asked in threads.reads(["a.gpx", "b.gpx"]) {
            asked.answer(Ok(gpx(vec![point(0, 59.0, None)])));
        }
        wait_until_done(&mut files, &threads);
        let both = files.matcher().unwrap().0.to_vec();
        // New tracks are only taken in by `poll`, so nothing here depends on the thread.
        files.remove(Path::new("a.gpx"));
        assert!(files.matcher().is_none() && files.calculating());
        wait_until_done(&mut files, &threads);
        assert_eq!(files.matcher().unwrap().0, &both[1..]);
    }

    #[test]
    fn closing_does_not_wait_for_a_file_being_read_and_its_answer_wakes_nobody() {
        let (mut files, threads) = started();
        files.add("a.gpx".into());
        let asked = threads.next_read();
        let (closed, is_closed) = mpsc::channel();
        thread::spawn(move || {
            drop(files);
            closed.send(()).unwrap();
        });
        is_closed
            .recv_timeout(DEADLINE)
            .expect("closing waited for the file being read");

        asked.answer(Ok(gpx(vec![point(0, 59.0, None)])));
        // The threads own the wake callback, so the channel is cut off when the last one has ended.
        assert_eq!(
            threads.woken.recv_timeout(DEADLINE),
            Err(mpsc::RecvTimeoutError::Disconnected),
            "a wake after closing, or a thread that never ends"
        );
    }
}
