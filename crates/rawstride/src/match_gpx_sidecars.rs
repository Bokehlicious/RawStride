//! Which RAW files share their sidecar with another RAW file, among the images of the Match GPX
//! Track window (ADR 0028 L7-Q38), and the looking for the other files on the disk (L7-Q40).

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

use rawstride_metadata::{sidecar_path, supports_sidecar};

use crate::deletes::{same_path, same_path_key};

/// The sidecars that belong to more than one RAW file.
#[derive(Debug)]
pub struct SharedSidecars(HashSet<Vec<String>>);

impl SharedSidecars {
    /// Those of `files`, which are absolute paths. A file given twice counts once, also when it is
    /// spelled in another way.
    pub fn among(files: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut first_files = HashMap::new();
        let mut shared = HashSet::new();
        for file in files.into_iter().filter(|file| supports_sidecar(file)) {
            match first_files.entry(same_path_key(&sidecar_path(&file))) {
                Entry::Vacant(place) => {
                    place.insert(file);
                }
                Entry::Occupied(first) => {
                    if !same_path(first.get(), &file) {
                        shared.insert(first.key().clone());
                    }
                }
            }
        }
        Self(shared)
    }

    /// Whether another of the files has the sidecar of `image`, one of them.
    pub fn has(&self, image: &Path) -> bool {
        supports_sidecar(image) && self.0.contains(&same_path_key(&sidecar_path(image)))
    }
}

/// Gives the files of a folder; `files_in_folder` except in tests.
pub type ListFolder = Arc<dyn Fn(&Path) -> io::Result<Vec<PathBuf>> + Send + Sync>;

/// The files of `folder` itself, not those of its subfolders. One entry that cannot be read is an
/// error for all of them.
pub fn files_in_folder(folder: &Path) -> io::Result<Vec<PathBuf>> {
    only_files(fs::read_dir(folder)?.map(|entry| {
        let entry = entry?;
        Ok((entry.path(), entry.file_type()?.is_dir()))
    }))
}

/// The paths of `entries` that are not folders.
fn only_files(
    entries: impl Iterator<Item = io::Result<(PathBuf, bool)>>,
) -> io::Result<Vec<PathBuf>> {
    entries
        .filter_map(|entry| match entry {
            Ok((_, true)) => None,
            Ok((path, false)) => Some(Ok(path)),
            Err(error) => Some(Err(error)),
        })
        .collect()
}

/// What was found in one folder, `None` when it could not be read.
type Found = Option<SharedSidecars>;

/// A folder to look in, and the images there that wait for it.
struct Folder {
    path: PathBuf,
    images: Vec<PathBuf>,
}

/// The looking in the images' folders, on a thread of its own. Dropping it stops the looking
/// between two folders.
pub(crate) struct FolderLook {
    /// The images of each folder that has no answer yet, by the numbers they were given with. The
    /// answers come in this order.
    waiting: VecDeque<Vec<usize>>,
    answers: Receiver<Found>,
}

impl fmt::Debug for FolderLook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FolderLook").finish_non_exhaustive()
    }
}

impl FolderLook {
    /// Looks once in each folder that holds one of `images`, which are absolute paths with a number
    /// each. `wake` is called from the thread at every answer and when it ends.
    pub(crate) fn start<'a>(
        images: impl Iterator<Item = (usize, &'a Path)>,
        list: ListFolder,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let (look, work) = Self::prepare(images, list, wake);
        // A thread that cannot start drops the work, and `take` sees that no answer comes.
        let _ = thread::Builder::new()
            .name("gpx-folders".into())
            .spawn(work);
        look
    }

    fn prepare<'a>(
        images: impl Iterator<Item = (usize, &'a Path)>,
        list: ListFolder,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> (Self, impl FnOnce() + Send + 'static) {
        let mut folders: Vec<Folder> = Vec::new();
        let mut waiting: VecDeque<Vec<usize>> = VecDeque::new();
        let mut places = HashMap::new();
        for (number, image) in images {
            // Only a root has no folder, and it cannot be listed as one either.
            let path = image.parent().unwrap_or(image);
            let place = *places.entry(same_path_key(path)).or_insert_with(|| {
                folders.push(Folder {
                    path: path.to_path_buf(),
                    images: Vec::new(),
                });
                waiting.push_back(Vec::new());
                folders.len() - 1
            });
            if let (Some(folder), Some(numbers)) = (folders.get_mut(place), waiting.get_mut(place))
            {
                folder.images.push(image.to_path_buf());
                numbers.push(number);
            }
        }
        let (answers, taken) = mpsc::channel();
        let reply = Reply {
            answers: Some(answers),
            wake,
        };
        let look = Self {
            waiting,
            answers: taken,
        };
        (look, move || look_in(folders, &list, &reply))
    }

    /// The images whose folder has been looked in since the last call, with what was found there.
    /// When the thread has ended, the folders without an answer count as not read.
    pub(crate) fn take(&mut self) -> Vec<(Vec<usize>, Found)> {
        let mut taken = Vec::new();
        loop {
            match self.answers.try_recv() {
                Ok(found) => {
                    taken.extend(self.waiting.pop_front().map(|numbers| (numbers, found)));
                }
                Err(TryRecvError::Empty) => return taken,
                Err(TryRecvError::Disconnected) => {
                    taken.extend(self.waiting.drain(..).map(|numbers| (numbers, None)));
                    return taken;
                }
            }
        }
    }
}

/// The thread's way back. However the thread ends, the window is woken when no answer can come any
/// more.
struct Reply {
    /// `None` only while it is dropped.
    answers: Option<Sender<Found>>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Reply {
    /// False when nobody waits for the answer any more.
    fn send(&self, found: Found) -> bool {
        let sent = self.answers.as_ref().map(|answers| answers.send(found));
        let heard = matches!(sent, Some(Ok(())));
        if heard {
            (self.wake)();
        }
        heard
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        self.answers = None;
        (self.wake)();
    }
}

fn look_in(folders: Vec<Folder>, list: &ListFolder, reply: &Reply) {
    for Folder { path, images } in folders {
        // The images too: one that is gone from its folder still shares its sidecar.
        let found = list(&path)
            .ok()
            .map(|files| SharedSidecars::among(images.into_iter().chain(files)));
        if !reply.send(found) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::match_gpx_files::tests::DEADLINE;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    /// Which of `names` share their sidecar with another of them.
    fn sharing<'a>(names: &[&'a str]) -> Vec<&'a str> {
        let shared = SharedSidecars::among(paths(names));
        let mut sharing = names.to_vec();
        sharing.retain(|name| shared.has(Path::new(name)));
        sharing
    }

    #[test]
    fn raw_files_of_one_name_in_one_folder_share_a_sidecar() {
        let pair = ["/a/TN1.ARW", "/a/TN1.NEF"];
        assert_eq!(sharing(&pair), pair);
        let with_others = ["/a/TN1.ARW", "/a/TN2.ARW", "/a/TN1.NEF", "/a/TN3.NEF"];
        assert_eq!(sharing(&with_others), pair);
        let three = ["/a/TN1.ARW", "/a/TN1.NEF", "/a/TN1.CR3"];
        assert_eq!(sharing(&three), three);
        // Another folder, and names that only begin alike.
        assert_eq!(sharing(&["/a/TN1.ARW", "/b/TN1.NEF"]), [""; 0]);
        assert_eq!(sharing(&["/a/TN1.ARW", "/a/b/TN1.NEF"]), [""; 0]);
        assert_eq!(sharing(&["/a/TN1.ARW", "/a/TN1.x.NEF"]), [""; 0]);
    }

    #[test]
    fn only_files_with_a_sidecar_of_their_own_kind_share_one() {
        // RAW+JPEG, and what else is written in the file itself or not at all.
        for other in ["JPG", "jpeg", "DNG", "TIF", "xmp", "txt"] {
            let other = format!("/a/TN1.{other}");
            assert_eq!(sharing(&["/a/TN1.ARW", &other]), [""; 0], "{other}");
        }
        let all = ["/a/TN1.ARW", "/a/TN1.JPG", "/a/TN1.NEF"];
        assert_eq!(sharing(&all), ["/a/TN1.ARW", "/a/TN1.NEF"]);
        assert!(!SharedSidecars::among(paths(&all)).has(Path::new("/a/TN1.JPG")));
    }

    #[test]
    fn letter_case_makes_no_other_name_and_no_other_file() {
        let pair = ["/Trip/tn1.arw", "/trip/TN1.NEF"];
        assert_eq!(sharing(&pair), pair);
        let swedish = ["/a/Åre.ARW", "/a/åre.NEF"];
        assert_eq!(sharing(&swedish), swedish);
        // The same file twice is not another file.
        assert_eq!(sharing(&["/a/Å1.ARW", "/A/å1.arw", "/a/Å1.ARW"]), [""; 0]);
        // Nor does it hide one.
        let twice = ["/a/TN1.ARW", "/a/tn1.arw", "/a/TN1.NEF"];
        assert_eq!(sharing(&twice), twice);
    }

    /// A folder in the system's folder for temporary files, removed when it is dropped.
    struct TestFolder(PathBuf);

    impl TestFolder {
        fn new(name: &str) -> Self {
            let name = format!("rawstride-gpx-sidecars-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for TestFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_folder_gives_its_own_files_and_a_missing_one_an_error() {
        let folder = TestFolder::new("list");
        let path = |name: &str| folder.0.join(name);
        // A folder can have a RAW file's name.
        for sub in ["sub", "TN2.NEF"] {
            fs::create_dir(path(sub)).unwrap();
        }
        for file in ["TN1.ARW", "notes.txt", "sub/TN1.NEF"] {
            fs::write(path(file), b"x").unwrap();
        }
        let mut files = files_in_folder(&folder.0).unwrap();
        files.sort();
        assert_eq!(files, [path("TN1.ARW"), path("notes.txt")]);
        assert!(files_in_folder(&path("gone")).is_err());
    }

    #[test]
    fn one_entry_that_cannot_be_read_is_an_error_for_the_folder() {
        let file = |name: &str| Ok((PathBuf::from(name), false));
        let entries = [file("a.arw"), Ok(("b".into(), true)), file("c.nef")];
        let files = only_files(entries.into_iter()).unwrap();
        assert_eq!(files, paths(&["a.arw", "c.nef"]));
        let entries = [file("a.arw"), Err(io::Error::other("bad")), file("c.nef")];
        assert!(only_files(entries.into_iter()).is_err());
    }

    /// The test's side of the thread.
    struct Looking {
        listed: Arc<Mutex<Vec<PathBuf>>>,
        woken: Receiver<()>,
        wake: Arc<dyn Fn() + Send + Sync>,
    }

    impl Looking {
        fn new() -> Self {
            let (wake, woken) = mpsc::channel();
            Self {
                listed: Arc::default(),
                woken,
                wake: Arc::new(move || {
                    let _ = wake.send(());
                }),
            }
        }

        /// A disk where each folder holds `TN1.NEF`, except that `/bad` cannot be read and that
        /// `/end` ends the thread.
        fn list(&self) -> ListFolder {
            let listed = self.listed.clone();
            Arc::new(move |folder| {
                listed.lock().unwrap().push(folder.to_path_buf());
                match folder.to_str() {
                    Some("/bad") => Err(io::Error::other("no access")),
                    Some("/end") => panic!("the thread ends without an answer"),
                    _ => Ok(vec![folder.join("TN1.NEF")]),
                }
            })
        }

        fn listed(&self) -> Vec<PathBuf> {
            self.listed.lock().unwrap().clone()
        }

        /// The images with an answer: whether each shares its sidecar, `None` when its folder was
        /// not read. It looks for answers only when woken.
        fn answers(&self, look: &mut FolderLook, images: &[&str]) -> Vec<(usize, Option<bool>)> {
            let mut answers = Vec::new();
            loop {
                for (numbers, found) in look.take() {
                    answers.extend(numbers.into_iter().map(|number| {
                        let image = Path::new(images[number]);
                        (number, found.as_ref().map(|found| found.has(image)))
                    }));
                }
                if answers.len() == images.len() {
                    return answers;
                }
                self.woken.recv_timeout(DEADLINE).unwrap_or_else(|error| {
                    let listed = self.listed();
                    panic!("no more answers: {error}; {answers:?}, looked in {listed:?}")
                });
            }
        }
    }

    fn numbered<'a>(images: &'a [&'a str]) -> impl Iterator<Item = (usize, &'a Path)> {
        images.iter().map(Path::new).enumerate()
    }

    #[test]
    fn each_folder_is_looked_in_once_and_answers_for_its_own_images() {
        let looking = Looking::new();
        let images = [
            "/a/TN1.ARW",
            "/bad/TN1.ARW",
            "/a/TN2.ARW",
            "/b/TN1.ARW",
            "/A/tn1.cr3",
        ];
        let mut look = FolderLook::start(numbered(&images), looking.list(), looking.wake.clone());
        let answers = looking.answers(&mut look, &images);
        let expected = [
            (0, Some(true)),
            (2, Some(false)),
            (4, Some(true)),
            (1, None),
            (3, Some(true)),
        ];
        assert_eq!(answers, expected);
        assert_eq!(looking.listed(), paths(&["/a", "/bad", "/b"]));
        assert!(look.take().is_empty(), "each answer is given once");
    }

    #[test]
    fn an_image_that_its_folder_does_not_list_still_counts() {
        // The listing has TN1.NEF only.
        let looking = Looking::new();
        let images = ["/a/TN1.ARW", "/b/TN1.NEF"];
        let mut look = FolderLook::start(numbered(&images), looking.list(), looking.wake.clone());
        let answers = looking.answers(&mut look, &images);
        assert_eq!(answers, [(0, Some(true)), (1, Some(false))]);
    }

    #[test]
    fn a_thread_that_ends_early_leaves_the_rest_as_not_read_and_wakes() {
        let looking = Looking::new();
        let images = ["/a/TN1.ARW", "/end/TN1.ARW", "/b/TN1.ARW"];
        let mut look = FolderLook::start(numbered(&images), looking.list(), looking.wake.clone());
        let answers = looking.answers(&mut look, &images);
        assert_eq!(answers, [(0, Some(true)), (1, None), (2, None)]);
        assert_eq!(looking.listed(), paths(&["/a", "/end"]));
    }

    #[test]
    fn a_thread_that_cannot_start_leaves_every_folder_as_not_read_and_wakes() {
        let looking = Looking::new();
        let images = ["/a/TN1.ARW", "/b/TN1.ARW"];
        let (mut look, work) =
            FolderLook::prepare(numbered(&images), looking.list(), looking.wake.clone());
        assert!(look.take().is_empty());
        // What the system does with the work of a thread that it cannot start.
        drop(work);
        assert!(looking.woken.try_recv().is_ok(), "not woken");
        let answers = looking.answers(&mut look, &images);
        assert_eq!(answers, [(0, None), (1, None)]);
        assert!(looking.listed().is_empty());
    }

    #[test]
    fn dropped_the_looking_ends_between_two_folders() {
        let images = ["/a/TN1.ARW", "/b/TN1.ARW", "/c/TN1.ARW"];
        let looking = Looking::new();
        let list = looking.list();
        // The window is closed while the second folder is looked in.
        let window: Arc<Mutex<Option<FolderLook>>> = Arc::default();
        let open = window.clone();
        let closing: ListFolder = Arc::new(move |folder| {
            if folder == Path::new("/b") {
                drop(open.lock().unwrap().take());
            }
            list(folder)
        });
        let (look, work) = FolderLook::prepare(numbered(&images), closing, looking.wake.clone());
        *window.lock().unwrap() = Some(look);
        work();
        assert!(window.lock().unwrap().is_none());
        assert_eq!(looking.listed(), paths(&["/a", "/b"]));
    }
}
