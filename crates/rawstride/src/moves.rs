//! Moving rejected and picked images to subfolders (ADR 0017 §2.6, step U9b, U9-Q5–U9-Q9; T172):
//! where an image goes, when its move may be sent, a batch's answers gathered into one undo step,
//! and the undo list. Plain Rust without I/O (GR11); the metadata worker moves the files (T170),
//! the shell connects it (T173, T174). The texts are in `moves_text.rs`.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::ops::Bound;
use std::path::{Path, PathBuf};

use rawstride_metadata::{Moved, Rating};

use crate::deletes::same_path_key;
use crate::folder_change::{at_or_under, followed_path, part_under};

/// The folder name rejected images are moved to, in the image's own folder (not translated).
pub const REJECTED_FOLDER: &str = "_rejected";
/// The folder name picked images are moved to, in the image's own folder (not translated).
pub const PICKED_FOLDER: &str = "_picked";

/// The most steps the undo list keeps (U9-Q8).
pub const UNDO_STEPS: usize = 20;

/// Which key moves the image: X (rejected) or P (picked), U9-Q6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    Reject,
    Pick,
}

impl MoveKind {
    /// The name of the subfolder this kind moves to.
    pub fn folder_name(self) -> &'static str {
        match self {
            MoveKind::Reject => REJECTED_FOLDER,
            MoveKind::Pick => PICKED_FOLDER,
        }
    }
}

/// The folder `image` is moved to: its own folder joined with the kind's name. `None` when the
/// image has no folder or an empty one (the shell passes absolute paths), or when its folder's
/// own name is `_rejected` or `_picked`, compared without regard to case (U9-Q9: there the keys
/// only set the rating).
pub fn target_folder(image: &Path, kind: MoveKind) -> Option<PathBuf> {
    let folder = image
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())?;
    if let Some(name) = folder.file_name() {
        let name = name.to_string_lossy();
        if name.eq_ignore_ascii_case(REJECTED_FOLDER) || name.eq_ignore_ascii_case(PICKED_FOLDER) {
            return None;
        }
    }
    Some(folder.join(kind.folder_name()))
}

/// One image of a finished batch whose move succeeded: the files moved (the image and its
/// companion files) and, for an X, the rating it had before (`RatingStore::current_rating`), so the
/// undo can restore it. `restore` is `None` for P, which changes no rating.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovedImage {
    pub image: PathBuf,
    pub moved: Vec<Moved>,
    pub restore: Option<Rating>,
}

/// What a finished batch gives: the images moved (one undo step) and the images that could not be
/// moved, with the reason.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchResult {
    pub moved: Vec<MovedImage>,
    pub failed: Vec<(PathBuf, String)>,
}

#[derive(Clone, Debug)]
struct BatchImage {
    image: PathBuf,
    target: PathBuf,
    restore: Option<Rating>,
    answer: Option<Result<Vec<Moved>, String>>,
}

/// Where the entries of one path are: each is in one of the lists until it is answered or skipped,
/// both in the batch's order.
#[derive(Clone, Debug, Default)]
struct PathEntries {
    unsent: VecDeque<usize>,
    /// Sent and without an answer; the first unsent entry is sent first, so all come before
    /// `unsent`.
    sent: VecDeque<usize>,
    /// The entries not skipped, answered or not.
    held: usize,
}

/// The moves of one key press (U9-Q7): each image is moved all or nothing on its own, and the
/// whole batch becomes one undo step.
#[derive(Clone, Debug)]
pub struct Batch {
    kind: MoveKind,
    images: Vec<BatchImage>,
    /// Compared as given.
    by_path: HashMap<PathBuf, PathEntries>,
    /// Every path's `unsent` together.
    unsent: BTreeSet<usize>,
    /// The entries without an answer and not skipped.
    remaining: usize,
}

impl Batch {
    /// A batch of `kind` of `(image, target folder, rating to restore)`, in the order they are
    /// sent.
    pub fn new(kind: MoveKind, images: Vec<(PathBuf, PathBuf, Option<Rating>)>) -> Batch {
        let mut by_path: HashMap<PathBuf, PathEntries> = HashMap::new();
        for (index, (image, _, _)) in images.iter().enumerate() {
            let entries = by_path.entry(image.clone()).or_default();
            entries.unsent.push_back(index);
            entries.held += 1;
        }
        Batch {
            kind,
            by_path,
            unsent: (0..images.len()).collect(),
            remaining: images.len(),
            images: images
                .into_iter()
                .map(|(image, target, restore)| BatchImage {
                    image,
                    target,
                    restore,
                    answer: None,
                })
                .collect(),
        }
    }

    /// The key that made the batch (T178).
    pub fn kind(&self) -> MoveKind {
        self.kind
    }

    /// Whether `image` is one of the batch's images and is not skipped, compared as given (T178).
    /// A skipped image is no longer held, so a later X that rejects it again queues a new batch
    /// for it; an image whose move failed stays held (its answer may be a JPG that its RAW
    /// partner moved along).
    pub fn contains(&self, image: &Path) -> bool {
        self.by_path
            .get(image)
            .is_some_and(|entries| entries.held != 0)
    }

    /// The images not yet sent or skipped whose path has a rating write still waiting
    /// (`is_waiting`; the shell passes `is_pending`: queued, or sent without an answer, T178) left
    /// out, with their targets, in the batch's order. An image with a waiting write waits, so its
    /// move reaches the worker after that write's answer (T170 point 4). Marks nothing: `sent` does.
    pub fn to_send(&self, is_waiting: impl Fn(&Path) -> bool) -> Vec<(PathBuf, PathBuf)> {
        self.sendable(None, is_waiting)
            .map(|(_, entry)| (entry.image.clone(), entry.target.clone()))
            .collect()
    }

    /// The first image `to_send` would give after the entry `after` (`None` starts from the first),
    /// with its entry's index, so one image at a time can be sent, skipped or answered between the
    /// calls.
    pub fn next_to_send(
        &self,
        after: Option<usize>,
        is_waiting: impl Fn(&Path) -> bool,
    ) -> Option<(usize, PathBuf, PathBuf)> {
        self.sendable(after, is_waiting)
            .next()
            .map(|(index, entry)| (index, entry.image.clone(), entry.target.clone()))
    }

    fn sendable(
        &self,
        after: Option<usize>,
        is_waiting: impl Fn(&Path) -> bool,
    ) -> impl Iterator<Item = (usize, &BatchImage)> {
        self.unsent
            .range((
                after.map_or(Bound::Unbounded, Bound::Excluded),
                Bound::Unbounded,
            ))
            .filter_map(|&index| Some((index, self.images.get(index)?)))
            .filter(move |(_, entry)| !is_waiting(&entry.image))
    }

    /// Marks `image` as sent once the worker took its move; a full queue leaves it for the next
    /// `to_send`. An image not in the batch changes nothing.
    pub fn sent(&mut self, image: &Path) {
        if let Some(entries) = self.by_path.get_mut(image)
            && let Some(index) = entries.unsent.pop_front()
        {
            entries.sent.push_back(index);
            self.unsent.remove(&index);
        }
    }

    /// Leaves `image` out: it is not sent and needs no answer, and `finish` lists it in neither
    /// list (T178). An image not in the batch, or one already sent or answered, changes nothing.
    pub fn skip(&mut self, image: &Path) {
        if let Some(entries) = self.by_path.get_mut(image)
            && let Some(index) = entries.unsent.pop_front()
        {
            entries.held -= 1;
            self.unsent.remove(&index);
            self.remaining -= 1;
        }
    }

    /// Records the worker's answer for `image`, for its first entry without one, sent or not. An
    /// image not in the batch, or one that has its answer already, changes nothing.
    pub fn answered(&mut self, image: &Path, result: Result<Vec<Moved>, String>) {
        if let Some(entries) = self.by_path.get_mut(image)
            && let Some(index) = entries
                .sent
                .pop_front()
                .or_else(|| entries.unsent.pop_front())
            && let Some(entry) = self.images.get_mut(index)
        {
            entry.answer = Some(result);
            self.unsent.remove(&index);
            self.remaining -= 1;
        }
    }

    /// Whether every image has its answer or was skipped.
    pub fn done(&self) -> bool {
        self.remaining == 0
    }

    /// The batch's result, in the batch's order: the images moved and the images that failed. An
    /// image that another image of the batch moved as its partner (its path is a `from` in another
    /// answer's moves, for example the JPG of a marked RAW+JPEG pair) is not a failure: its own
    /// answer is dropped, and it is in `moved` with no moves of its own and its `restore`, so the
    /// undo restores its rating too. An image without an answer yet, or skipped, is in neither
    /// list.
    pub fn finish(self) -> BatchResult {
        let mut result = BatchResult::default();
        // Only a failure asks for its partner, and a failure has no moves of its own.
        let froms: HashSet<&Path> = self
            .images
            .iter()
            .filter_map(|entry| entry.answer.as_ref()?.as_ref().ok())
            .flatten()
            .map(|moved| moved.from.as_path())
            .collect();
        let partners: Vec<bool> = self
            .images
            .iter()
            .map(|entry| froms.contains(entry.image.as_path()))
            .collect();
        for (entry, partner) in self.images.into_iter().zip(partners) {
            match entry.answer {
                Some(Ok(moved)) => result.moved.push(MovedImage {
                    image: entry.image,
                    moved,
                    restore: entry.restore,
                }),
                // Moved with another image: no files of its own to move back, but its rating
                // before the key is restored by the undo as well (review of T172).
                Some(Err(_)) if partner => result.moved.push(MovedImage {
                    image: entry.image,
                    moved: Vec::new(),
                    restore: entry.restore,
                }),
                Some(Err(reason)) => result.failed.push((entry.image, reason)),
                None => {}
            }
        }
        result
    }
}

/// The folders a step's files went to (ADR 0017 U9b, T183): the parent of every `Moved::to` of
/// every image (the image and its companion files, as moved), an empty parent left out, each
/// folder once, compared as given, in the order first met. The tabs open on them are listed again
/// after a batch and an undo.
pub fn moved_to_folders(images: &[MovedImage]) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    for folder in images
        .iter()
        .flat_map(|image| image.moved.iter())
        .filter_map(|moved| moved.to.parent())
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        if !folders.iter().any(|known| known == folder) {
            folders.push(folder.to_path_buf());
        }
    }
    folders
}

/// Which change a folder step undoes (ADR 0035 §2.7): a rename puts the old name back, a move
/// puts the folder back in its old parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderStepKind {
    Rename,
    Move,
}

/// A folder renamed or moved within one drive (ADR 0035 §2.7, FO-Q13, T639): `old` as the shell
/// sent it (its spelling on disk), `new` from the worker's answer, and the kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderStep {
    pub old: PathBuf,
    pub new: PathBuf,
    pub kind: FolderStepKind,
}

/// One step of the undo list: the images of one batch, or one folder change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UndoStep {
    Images(Vec<MovedImage>),
    Folder(FolderStep),
}

/// The moves that can be undone (U9-Q8): at most `UNDO_STEPS` steps, one per batch or folder
/// change (ADR 0035 §2.7), for the running session only; one list for the whole program, not per
/// tab.
#[derive(Clone, Debug, Default)]
pub struct UndoMoves {
    steps: VecDeque<UndoStep>,
}

impl UndoMoves {
    /// Adds a step of images; an empty step is not pushed, and a step past `UNDO_STEPS` drops the
    /// oldest of either kind.
    pub fn push(&mut self, step: Vec<MovedImage>) {
        if step.is_empty() {
            return;
        }
        self.push_step(UndoStep::Images(step));
    }

    /// Adds a folder step (ADR 0035 §2.7, T639), after a successful change, or again after its
    /// undo was refused before anything was sent; past `UNDO_STEPS` the oldest step of either kind
    /// is dropped.
    pub fn push_folder(&mut self, step: FolderStep) {
        self.push_step(UndoStep::Folder(step));
    }

    fn push_step(&mut self, step: UndoStep) {
        while self.steps.len() >= UNDO_STEPS {
            let _ = self.steps.pop_front();
        }
        self.steps.push_back(step);
    }

    /// Takes the newest step, of either kind.
    pub fn pop(&mut self) -> Option<UndoStep> {
        self.steps.pop_back()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// Forgets the files a delete sent to the Recycle Bin (ADR 0018 §2.10, T187), compared with
    /// `same_path`: in each step, every image with a `Moved::to` among `deleted` is dropped, then
    /// a partner's entry with no moves of its own whose image is a `Moved::from` of an entry
    /// dropped in the same step; a step left empty is dropped. The dropped entries' `restore`
    /// ratings are lost: the files are gone. A folder step stays as it is: a delete sends files,
    /// never a folder (T639).
    pub fn forget_deleted(&mut self, deleted: &[PathBuf]) {
        let deleted: HashSet<_> = deleted.iter().map(|file| same_path_key(file)).collect();
        self.forget(
            |moved| deleted.contains(&same_path_key(&moved.to)),
            |_| false,
        );
    }

    /// Forgets what a deleted folder makes impossible to undo (ADR 0035 §2.10, FO-Q41;
    /// `folder_change::at_or_under`). An image leaves its step when one of its files is in
    /// `folder` now or would go back into it, with the partners that have no move of their own
    /// (as in `forget_deleted`); a step left empty is dropped. A folder step is dropped when the
    /// folder it moved is in `folder` now, or would go back into it or to its name. The other
    /// steps keep their order.
    pub fn folder_deleted(&mut self, folder: &Path) {
        self.forget(
            |moved| at_or_under(&moved.to, folder) || at_or_under(&moved.from, folder),
            |step| at_or_under(&step.new, folder) || at_or_under(&step.old, folder),
        );
    }

    /// Drops every image with a move that `move_gone` names, then a partner's entry with no moves
    /// of its own whose image is a `Moved::from` of an entry dropped in the same step, the steps
    /// left empty, and the folder steps that `folder_gone` names.
    fn forget(
        &mut self,
        move_gone: impl Fn(&Moved) -> bool,
        folder_gone: impl Fn(&FolderStep) -> bool,
    ) {
        self.steps.retain_mut(|step| match step {
            UndoStep::Images(images) => {
                let mut froms = HashSet::new();
                images.retain(|entry| {
                    let gone = entry.moved.iter().any(&move_gone);
                    if gone {
                        froms.extend(entry.moved.iter().map(|moved| same_path_key(&moved.from)));
                    }
                    !gone
                });
                images.retain(|entry| {
                    !(entry.moved.is_empty() && froms.contains(&same_path_key(&entry.image)))
                });
                !images.is_empty()
            }
            UndoStep::Folder(step) => !folder_gone(step),
        });
    }

    /// Makes the steps follow the folder `old`, renamed or moved to `new` (ADR 0035 §2.6;
    /// `folder_change::followed_path`). In every image step, the image and each `Moved`'s `from`
    /// and `to` are rewritten each on its own where they are at or under `old`, since they differ
    /// when a `_rejected` or `_picked` folder itself is renamed or moved (`from` outside it, `to`
    /// inside). In every folder step (T639 point 2), the new path is rewritten where it is at or
    /// under `old`, and the old path only where it lies strictly under `old` (a parent's change):
    /// the old path names a place left empty, so a folder changed exactly there later is another
    /// folder, or the same one in another letter case, and the name to restore stays as it is.
    /// Nothing else changes.
    pub fn folder_moved(&mut self, old: &Path, new: &Path) {
        let follow = |path: &mut PathBuf| {
            if let Some(followed) = followed_path(path, old, new) {
                *path = followed;
            }
        };
        for step in &mut self.steps {
            match step {
                UndoStep::Images(images) => {
                    for entry in images {
                        follow(&mut entry.image);
                        for moved in &mut entry.moved {
                            follow(&mut moved.from);
                            follow(&mut moved.to);
                        }
                    }
                }
                UndoStep::Folder(folder) => {
                    follow(&mut folder.new);
                    if let Some(rest) = part_under(&folder.old, old)
                        && !rest.as_os_str().is_empty()
                    {
                        folder.old = new.join(rest);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(from: &str, to: &str) -> Moved {
        Moved {
            from: PathBuf::from(from),
            to: PathBuf::from(to),
        }
    }

    #[test]
    fn moved_to_folders_gives_each_folder_once() {
        let image = |name: &str, moved: Vec<Moved>| MovedImage {
            image: PathBuf::from(name),
            moved,
            restore: None,
        };
        let one = vec![
            image(
                "D:/x/a.ARW",
                vec![
                    moved("D:/x/a.ARW", "D:/x/_rejected/a.ARW"),
                    moved("D:/x/a.xmp", "D:/x/_rejected/a.xmp"),
                ],
            ),
            image(
                "D:/x/b.ARW",
                vec![
                    moved("D:/x/b.ARW", "D:/x/_rejected/b.ARW"),
                    moved("D:/x/b.JPG", "D:/x/_rejected/b.JPG"),
                ],
            ),
        ];
        assert_eq!(
            moved_to_folders(&one),
            vec![PathBuf::from("D:/x/_rejected")]
        );

        // An image of a second folder adds its own `_rejected` after the first.
        let mut two = one.clone();
        two.push(image(
            "D:/y/c.ARW",
            vec![moved("D:/y/c.ARW", "D:/y/_rejected/c.ARW")],
        ));
        assert_eq!(
            moved_to_folders(&two),
            vec![
                PathBuf::from("D:/x/_rejected"),
                PathBuf::from("D:/y/_rejected")
            ]
        );

        assert!(moved_to_folders(&[]).is_empty());
    }

    #[test]
    fn the_target_is_the_kinds_folder_in_the_images_own_folder() {
        let image = Path::new("D:/Foton/2026/IMG_001.ARW");
        assert_eq!(
            target_folder(image, MoveKind::Reject),
            Some(PathBuf::from("D:/Foton/2026").join("_rejected"))
        );
        assert_eq!(
            target_folder(image, MoveKind::Pick),
            Some(PathBuf::from("D:/Foton/2026").join("_picked"))
        );
    }

    #[test]
    fn inside_a_rejected_or_picked_folder_nothing_is_moved() {
        for folder in ["_rejected", "_Picked", "_REJECTED", "_picked"] {
            let image = PathBuf::from("D:/Foton").join(folder).join("IMG_001.ARW");
            assert_eq!(target_folder(&image, MoveKind::Reject), None, "{folder}");
            assert_eq!(target_folder(&image, MoveKind::Pick), None, "{folder}");
        }
        // A folder whose name only starts with it is an ordinary folder.
        let image = Path::new("D:/Foton/_rejected old/IMG_001.ARW");
        assert_eq!(
            target_folder(image, MoveKind::Pick),
            Some(PathBuf::from("D:/Foton/_rejected old").join("_picked"))
        );
    }

    #[test]
    fn an_image_without_a_folder_has_no_target() {
        assert_eq!(
            target_folder(Path::new("IMG_001.ARW"), MoveKind::Reject),
            None
        );
        assert_eq!(target_folder(Path::new(""), MoveKind::Pick), None);
    }

    #[test]
    fn to_send_waits_for_a_queued_write_and_never_gives_a_sent_image_again() {
        let a = PathBuf::from("D:/x/a.ARW");
        let b = PathBuf::from("D:/x/b.ARW");
        let target = PathBuf::from("D:/x/_rejected");
        let mut batch = Batch::new(
            MoveKind::Reject,
            vec![
                (a.clone(), target.clone(), Some(Rating::default())),
                (b.clone(), target.clone(), Some(Rating::default())),
            ],
        );

        // a has a rating write waiting: only b may go.
        let queued_a = |path: &Path| path == a;
        assert_eq!(batch.to_send(queued_a), vec![(b.clone(), target.clone())]);
        // `to_send` marks nothing: a full queue leaves b for the next call.
        assert_eq!(batch.to_send(queued_a), vec![(b.clone(), target.clone())]);
        batch.sent(&b);
        assert!(batch.to_send(queued_a).is_empty());

        // The write left the queue: a goes now, b never again.
        assert_eq!(batch.to_send(|_| false), vec![(a.clone(), target.clone())]);
        batch.sent(&a);
        assert!(batch.to_send(|_| false).is_empty());
        assert!(!batch.done());
    }

    #[test]
    fn finish_sorts_the_answers_and_drops_a_partner_moved_by_another_image() {
        let raw = PathBuf::from("D:/x/IMG_001.ARW");
        let jpg = PathBuf::from("D:/x/IMG_001.JPG");
        let other = PathBuf::from("D:/x/IMG_002.ARW");
        let locked = PathBuf::from("D:/x/IMG_003.ARW");
        let target = PathBuf::from("D:/x/_rejected");
        let stars = Rating {
            stars: Some(3),
            label: None,
        };
        let jpg_before = Rating {
            stars: Some(2),
            label: None,
        };
        let mut batch = Batch::new(
            MoveKind::Reject,
            vec![
                (raw.clone(), target.clone(), Some(stars.clone())),
                (jpg.clone(), target.clone(), Some(jpg_before.clone())),
                (other.clone(), target.clone(), None),
                (locked.clone(), target.clone(), None),
            ],
        );
        for image in [&raw, &jpg, &other, &locked] {
            batch.sent(image);
        }
        let raw_moves = vec![
            moved("D:/x/IMG_001.ARW", "D:/x/_rejected/IMG_001.ARW"),
            moved("D:/x/IMG_001.JPG", "D:/x/_rejected/IMG_001.JPG"),
            moved("D:/x/IMG_001.ARW.xmp", "D:/x/_rejected/IMG_001.ARW.xmp"),
        ];
        let other_moves = vec![moved("D:/x/IMG_002.ARW", "D:/x/_rejected/IMG_002.ARW")];
        batch.answered(&raw, Ok(raw_moves.clone()));
        assert!(!batch.done());
        // The JPG went with its RAW: its own answer fails, and is not a failure.
        batch.answered(&jpg, Err("the file is missing".to_owned()));
        batch.answered(&other, Ok(other_moves.clone()));
        batch.answered(
            &locked,
            Err("the file is open in another program".to_owned()),
        );
        assert!(batch.done());

        let result = batch.finish();
        assert_eq!(
            result.moved,
            vec![
                MovedImage {
                    image: raw,
                    moved: raw_moves,
                    restore: Some(stars),
                },
                // The JPG has no moves of its own, but the undo restores its rating.
                MovedImage {
                    image: jpg,
                    moved: Vec::new(),
                    restore: Some(jpg_before),
                },
                MovedImage {
                    image: other,
                    moved: other_moves,
                    restore: None,
                },
            ]
        );
        assert_eq!(
            result.failed,
            vec![(locked, "the file is open in another program".to_owned())]
        );
    }

    #[test]
    fn a_failed_image_is_not_dropped_for_its_own_moves() {
        // Only another image's moves make a failed answer a partner.
        let a = PathBuf::from("D:/x/a.ARW");
        let mut batch = Batch::new(
            MoveKind::Pick,
            vec![(a.clone(), PathBuf::from("D:/x/_picked"), None)],
        );
        batch.answered(&a, Err("no".to_owned()));
        assert_eq!(batch.finish().failed, vec![(a, "no".to_owned())]);
    }

    #[test]
    fn kind_gives_the_kind_passed_to_new() {
        for kind in [MoveKind::Reject, MoveKind::Pick] {
            assert_eq!(Batch::new(kind, Vec::new()).kind(), kind);
        }
    }

    #[test]
    fn a_skipped_image_is_not_sent_and_is_in_neither_list() {
        let a = PathBuf::from("D:/x/a.ARW");
        let b = PathBuf::from("D:/x/b.ARW");
        let target = PathBuf::from("D:/x/_rejected");
        let mut batch = Batch::new(
            MoveKind::Reject,
            vec![
                (a.clone(), target.clone(), Some(Rating::default())),
                (b.clone(), target.clone(), Some(Rating::default())),
            ],
        );
        batch.skip(&a);
        assert_eq!(batch.to_send(|_| false), vec![(b.clone(), target.clone())]);
        // A skipped image takes no `sent` and no answer.
        batch.sent(&a);
        batch.answered(&a, Ok(vec![moved("D:/x/a.ARW", "D:/x/_rejected/a.ARW")]));
        assert!(
            batch
                .to_send(|_| false)
                .iter()
                .all(|(image, _)| *image != a)
        );
        batch.sent(&b);
        assert!(!batch.done());
        let b_moves = vec![moved("D:/x/b.ARW", "D:/x/_rejected/b.ARW")];
        batch.answered(&b, Ok(b_moves.clone()));
        assert!(batch.done());

        let result = batch.finish();
        assert_eq!(
            result.moved,
            vec![MovedImage {
                image: b,
                moved: b_moves,
                restore: Some(Rating::default()),
            }]
        );
        assert!(result.failed.is_empty());
    }

    #[test]
    fn skip_of_an_image_already_sent_changes_nothing() {
        let a = PathBuf::from("D:/x/a.ARW");
        let mut batch = Batch::new(
            MoveKind::Pick,
            vec![(a.clone(), PathBuf::from("D:/x/_picked"), None)],
        );
        batch.sent(&a);
        batch.skip(&a);
        assert!(!batch.done(), "still waits for its answer");
        batch.answered(&a, Err("no".to_owned()));
        assert!(batch.done());
        assert_eq!(batch.finish().failed, vec![(a, "no".to_owned())]);
    }

    #[test]
    fn contains_is_true_for_each_image_of_the_batch_only() {
        let a = PathBuf::from("D:/x/a.ARW");
        let b = PathBuf::from("D:/x/b.ARW");
        let target = PathBuf::from("D:/x/_picked");
        let batch = Batch::new(
            MoveKind::Pick,
            vec![(a.clone(), target.clone(), None), (b.clone(), target, None)],
        );
        assert!(batch.contains(&a));
        assert!(batch.contains(&b));
        assert!(!batch.contains(Path::new("D:/x/c.ARW")));
    }

    #[test]
    fn contains_is_false_for_a_skipped_image_and_true_for_a_failed_one() {
        let a = PathBuf::from("D:/x/a.ARW");
        let b = PathBuf::from("D:/x/b.ARW");
        let c = PathBuf::from("D:/x/c.ARW");
        let target = PathBuf::from("D:/x/_rejected");
        let mut batch = Batch::new(
            MoveKind::Reject,
            vec![
                (a.clone(), target.clone(), Some(Rating::default())),
                (b.clone(), target.clone(), Some(Rating::default())),
                (c.clone(), target, Some(Rating::default())),
            ],
        );
        batch.skip(&a);
        assert!(!batch.contains(&a), "a skipped image is no longer held");
        assert!(batch.contains(&b));
        assert!(batch.contains(&c));

        batch.sent(&b);
        batch.answered(&b, Err("the file is open in another program".to_owned()));
        assert!(batch.contains(&b), "a failed image stays held");
        assert!(batch.contains(&c));
    }

    fn step(name: usize) -> Vec<MovedImage> {
        vec![MovedImage {
            image: PathBuf::from(format!("D:/x/{name}.ARW")),
            moved: Vec::new(),
            restore: None,
        }]
    }

    #[test]
    fn the_undo_list_keeps_twenty_steps_and_drops_the_oldest() {
        let mut undo = UndoMoves::default();
        assert!(undo.is_empty());
        for name in 1..=UNDO_STEPS + 1 {
            undo.push(step(name));
        }
        let mut popped = Vec::new();
        while let Some(step) = undo.pop() {
            popped.push(step);
        }
        assert_eq!(popped.len(), UNDO_STEPS);
        assert_eq!(
            popped.first(),
            Some(&UndoStep::Images(step(UNDO_STEPS + 1)))
        );
        // Step 1 was dropped; step 2 is the oldest kept.
        assert_eq!(popped.last(), Some(&UndoStep::Images(step(2))));
        assert!(undo.is_empty());
    }

    #[test]
    fn an_empty_step_is_not_pushed() {
        let mut undo = UndoMoves::default();
        undo.push(Vec::new());
        assert!(undo.is_empty());
        undo.push(step(1));
        undo.push(Vec::new());
        assert_eq!(undo.pop(), Some(UndoStep::Images(step(1))));
        assert_eq!(undo.pop(), None);
    }

    #[test]
    fn forget_deleted_drops_a_deleted_image_keeps_the_others_and_drops_an_empty_step() {
        let entry = |name: &str| MovedImage {
            image: PathBuf::from(format!("D:/x/{name}")),
            moved: vec![moved(
                &format!("D:/x/{name}"),
                &format!("D:/x/_rejected/{name}"),
            )],
            restore: None,
        };
        let mut undo = UndoMoves::default();
        undo.push(vec![entry("a.ARW")]);
        undo.push(vec![entry("b.ARW"), entry("c.ARW")]);

        // In other case, as the delete's answer may give it.
        undo.forget_deleted(&[
            PathBuf::from("d:/x/_REJECTED/a.arw"),
            PathBuf::from("D:/x/_rejected/b.ARW"),
        ]);
        assert_eq!(undo.pop(), Some(UndoStep::Images(vec![entry("c.ARW")])));
        assert_eq!(undo.pop(), None, "a's step was left empty and dropped");
    }

    #[test]
    fn forget_deleted_keeps_the_same_from_in_another_step() {
        let raw = PathBuf::from("D:/x/a.ARW");
        let jpg = MovedImage {
            image: PathBuf::from("D:/x/a.JPG"),
            moved: Vec::new(),
            restore: None,
        };
        let step = |folder| {
            vec![
                MovedImage {
                    image: raw.clone(),
                    moved: vec![
                        moved("D:/x/a.ARW", &format!("D:/x/{folder}/a.ARW")),
                        moved("D:/x/a.JPG", &format!("D:/x/{folder}/a.JPG")),
                    ],
                    restore: None,
                },
                jpg.clone(),
            ]
        };
        let mut undo = UndoMoves::default();
        undo.push(step("first"));
        undo.push(step("second"));
        undo.forget_deleted(&[PathBuf::from("d:/X/FIRST/a.jpg")]);
        assert_eq!(undo.pop(), Some(UndoStep::Images(step("second"))));
        assert!(undo.is_empty());
    }

    #[test]
    fn a_renamed_rejected_folder_rewrites_a_steps_to_but_not_its_from() {
        let root = std::env::current_dir().unwrap().join("fo4a-moves");
        let shoot = root.join("Shoot");
        let elsewhere = root.join("Other");
        let path = |folder: &Path, name: &str| folder.join(name).to_string_lossy().into_owned();
        let entry = |folder: &Path, target: &Path| MovedImage {
            image: folder.join("a.ARW"),
            moved: vec![
                moved(&path(folder, "a.ARW"), &path(target, "a.ARW")),
                moved(&path(folder, "a.JPG"), &path(target, "a.JPG")),
            ],
            restore: Some(Rating::default()),
        };
        let old = shoot.join(REJECTED_FOLDER);
        let new = shoot.join("Rejected 2024");
        let mut undo = UndoMoves::default();
        undo.push(vec![entry(&elsewhere, &elsewhere.join(REJECTED_FOLDER))]);
        undo.push(vec![entry(&shoot, &old)]);

        undo.folder_moved(&old, &new);
        let step = undo.pop().unwrap();
        assert_eq!(
            step,
            UndoStep::Images(vec![MovedImage {
                image: shoot.join("a.ARW"),
                moved: vec![
                    moved(&path(&shoot, "a.ARW"), &path(&new, "a.ARW")),
                    moved(&path(&shoot, "a.JPG"), &path(&new, "a.JPG")),
                ],
                restore: Some(Rating::default()),
            }]),
            "the image and each from stay, each to follows"
        );
        assert_eq!(
            undo.pop(),
            Some(UndoStep::Images(vec![entry(
                &elsewhere,
                &elsewhere.join(REJECTED_FOLDER)
            )])),
            "a step elsewhere is unchanged"
        );
    }

    #[test]
    fn a_moved_shoot_folder_rewrites_the_image_and_both_ends() {
        let root = std::env::current_dir().unwrap().join("fo4a-moves");
        let old = root.join("Shoot");
        let new = root.join("Archive").join("Shoot");
        let mut undo = UndoMoves::default();
        let file = |folder: &Path, name: &str| folder.join(name).to_string_lossy().into_owned();
        undo.push(vec![MovedImage {
            image: old.join("a.ARW"),
            moved: vec![moved(
                &file(&old, "a.ARW"),
                &file(&old.join(PICKED_FOLDER), "a.ARW"),
            )],
            restore: None,
        }]);
        undo.folder_moved(&old, &new);
        assert_eq!(
            undo.pop(),
            Some(UndoStep::Images(vec![MovedImage {
                image: new.join("a.ARW"),
                moved: vec![moved(
                    &file(&new, "a.ARW"),
                    &file(&new.join(PICKED_FOLDER), "a.ARW"),
                )],
                restore: None,
            }]))
        );
    }

    fn folder_step(old: &Path, new: &Path, kind: FolderStepKind) -> FolderStep {
        FolderStep {
            old: old.to_path_buf(),
            new: new.to_path_buf(),
            kind,
        }
    }

    #[test]
    fn folder_and_image_steps_share_one_list_newest_first_and_the_oldest_is_dropped() {
        let root = std::env::current_dir().unwrap().join("fo4a-undo");
        let folder = |n: usize| {
            folder_step(
                &root.join(format!("A{n}")),
                &root.join(format!("B{n}")),
                FolderStepKind::Rename,
            )
        };
        let mut undo = UndoMoves::default();
        // The oldest step is a folder step: dropped past UNDO_STEPS like an image step.
        undo.push_folder(folder(0));
        for name in 1..UNDO_STEPS {
            if name % 2 == 0 {
                undo.push_folder(folder(name));
            } else {
                undo.push(step(name));
            }
        }
        undo.push(step(UNDO_STEPS));
        let mut popped = Vec::new();
        while let Some(step) = undo.pop() {
            popped.push(step);
        }
        assert_eq!(popped.len(), UNDO_STEPS);
        assert_eq!(popped.first(), Some(&UndoStep::Images(step(UNDO_STEPS))));
        // Newest first: each step where it was pushed, whatever its kind.
        let expected: Vec<UndoStep> = (1..=UNDO_STEPS)
            .rev()
            .map(|name| {
                if name % 2 == 0 && name < UNDO_STEPS {
                    UndoStep::Folder(folder(name))
                } else {
                    UndoStep::Images(step(name))
                }
            })
            .collect();
        assert_eq!(popped, expected);
        assert_eq!(popped.last(), Some(&UndoStep::Images(step(1))));
        assert!(
            !popped.contains(&UndoStep::Folder(folder(0))),
            "the oldest folder step was dropped"
        );

        // A folder step then an image step: the image step comes first.
        undo.push_folder(folder(1));
        undo.push(step(1));
        assert_eq!(undo.pop(), Some(UndoStep::Images(step(1))));
        assert_eq!(undo.pop(), Some(UndoStep::Folder(folder(1))));
        assert!(undo.is_empty());
    }

    #[test]
    fn folder_moved_rewrites_a_folder_steps_paths_each_on_its_own() {
        let root = std::env::current_dir().unwrap().join("fo4a-undo");
        let parent = root.join("Photos");
        let old = parent.join("Summer");
        let new = parent.join("Summer 2024");
        let mut undo = UndoMoves::default();
        undo.push_folder(folder_step(&old, &new, FolderStepKind::Rename));

        // A change of the folder itself (at the new path): only the new path follows.
        let renamed = parent.join("Holiday");
        undo.folder_moved(&new, &renamed);
        assert_eq!(
            undo.pop(),
            Some(UndoStep::Folder(folder_step(
                &old,
                &renamed,
                FolderStepKind::Rename
            )))
        );

        // A parent's change: both paths follow.
        undo.push_folder(folder_step(&old, &new, FolderStepKind::Move));
        let archive = root.join("Archive");
        undo.folder_moved(&parent, &archive);
        assert_eq!(
            undo.pop(),
            Some(UndoStep::Folder(folder_step(
                &archive.join("Summer"),
                &archive.join("Summer 2024"),
                FolderStepKind::Move
            )))
        );

        // Another folder renamed to the old path's name, then renamed again: the old path stays.
        undo.push_folder(folder_step(&old, &new, FolderStepKind::Rename));
        undo.folder_moved(&parent.join("Other"), &old);
        undo.folder_moved(&old, &parent.join("Elsewhere"));
        // A change of letter case exactly at the old path: the old path stays too.
        undo.folder_moved(&old, &parent.join("SUMMER"));
        assert_eq!(
            undo.pop(),
            Some(UndoStep::Folder(folder_step(
                &old,
                &new,
                FolderStepKind::Rename
            )))
        );

        // A change of letter case of the folder itself follows at the new path.
        undo.push_folder(folder_step(&old, &new, FolderStepKind::Rename));
        let upper = parent.join("SUMMER 2024");
        undo.folder_moved(&new, &upper);
        assert_eq!(
            undo.pop(),
            Some(UndoStep::Folder(folder_step(
                &old,
                &upper,
                FolderStepKind::Rename
            )))
        );
    }

    #[test]
    fn forget_deleted_leaves_a_folder_step() {
        let root = std::env::current_dir().unwrap().join("fo4a-undo");
        let old = root.join("Summer");
        let new = root.join("Autumn");
        let mut undo = UndoMoves::default();
        undo.push_folder(folder_step(&old, &new, FolderStepKind::Rename));
        undo.forget_deleted(&[new.clone(), new.join("a.ARW"), old.clone()]);
        assert_eq!(
            undo.pop(),
            Some(UndoStep::Folder(folder_step(
                &old,
                &new,
                FolderStepKind::Rename
            )))
        );
    }

    #[test]
    fn forget_deleted_drops_a_raw_and_jpg_step_whole() {
        let raw = PathBuf::from("D:/x/IMG_001.ARW");
        let jpg = PathBuf::from("D:/x/IMG_001.JPG");
        let target = PathBuf::from("D:/x/_rejected");
        let mut batch = Batch::new(
            MoveKind::Reject,
            vec![
                (raw.clone(), target.clone(), Some(Rating::default())),
                (jpg.clone(), target, Some(Rating::default())),
            ],
        );
        batch.answered(
            &raw,
            Ok(vec![
                moved("D:/x/IMG_001.ARW", "D:/x/_rejected/IMG_001.ARW"),
                moved("D:/x/IMG_001.JPG", "D:/x/_rejected/IMG_001.JPG"),
            ]),
        );
        batch.answered(&jpg, Err("the file is missing".to_owned()));
        let step = batch.finish().moved;
        assert_eq!(step.len(), 2, "the JPG's entry has no moves");

        let mut undo = UndoMoves::default();
        undo.push(step);
        undo.forget_deleted(&[
            PathBuf::from("D:/x/_rejected/IMG_001.ARW"),
            PathBuf::from("D:/x/_rejected/IMG_001.JPG"),
        ]);
        assert!(undo.is_empty());
    }

    /// The image `name` moved from `from` to `to`, with its sidecar.
    fn moved_image(from: &Path, to: &Path, name: &str) -> MovedImage {
        let one = |name: &str| Moved {
            from: from.join(name),
            to: to.join(name),
        };
        MovedImage {
            image: from.join(name),
            moved: vec![one(name), one(&format!("{name}.xmp"))],
            restore: None,
        }
    }

    fn all_steps(undo: &UndoMoves) -> Vec<UndoStep> {
        undo.steps.iter().cloned().collect()
    }

    #[test]
    fn folder_deleted_drops_the_images_in_it_or_going_back_into_it() {
        let root = std::env::current_dir().unwrap().join("fo5-undo");
        let sommar = root.join("Sommar");
        let upper = root.join("SOMMAR");
        let beside = root.join("Sommar 2");
        let partner = |folder: &Path| MovedImage {
            image: folder.join("p.JPG"),
            moved: Vec::new(),
            restore: Some(Rating::default()),
        };
        // A RAW that moved its JPG along, whose entry has no move of its own.
        let pair = |folder: &Path| {
            let to = folder.join("_rejected");
            let mut raw = moved_image(folder, &to, "p.ARW");
            raw.moved.push(Moved {
                from: folder.join("P.jpg"),
                to: to.join("P.jpg"),
            });
            raw
        };
        let outside = moved_image(&beside, &beside.join("_rejected"), "a.ARW");
        let mut undo = UndoMoves::default();
        // Images inside, in a subfolder in another case, and outside.
        undo.push(vec![
            moved_image(&sommar, &sommar.join("_rejected"), "a.ARW"),
            outside.clone(),
            moved_image(
                &upper.join("Dag 1"),
                &upper.join("Dag 1").join("_picked"),
                "b.ARW",
            ),
        ]);
        // Every image inside: the step goes.
        undo.push(vec![moved_image(&sommar, &sommar.join("_picked"), "c.ARW")]);
        // The file is outside but would go back into the folder, and the other way round.
        undo.push(vec![
            moved_image(&sommar, &root.join("Elsewhere"), "d.ARW"),
            moved_image(&root.join("Elsewhere"), &sommar, "e.ARW"),
            outside.clone(),
        ]);
        // A partner leaves with its RAW; the pair beside stays.
        undo.push(vec![
            pair(&sommar),
            partner(&sommar),
            pair(&beside),
            partner(&beside),
        ]);

        undo.folder_deleted(&sommar);
        assert_eq!(
            all_steps(&undo),
            [
                UndoStep::Images(vec![outside.clone()]),
                UndoStep::Images(vec![outside]),
                UndoStep::Images(vec![pair(&beside), partner(&beside)]),
            ]
        );
    }

    #[test]
    fn folder_deleted_drops_the_folder_steps_it_makes_impossible() {
        let root = std::env::current_dir().unwrap().join("fo5-undo");
        let sommar = root.join("Sommar");
        let upper = root.join("SOMMAR");
        let beside = root.join("Sommar 2");
        let archive = root.join("Archive");
        let step = |old: &Path, new: &Path| folder_step(old, new, FolderStepKind::Move);
        let gone = [
            // It is the deleted folder, or lies in it.
            step(&root.join("Before"), &upper),
            step(&archive.join("Dag 1"), &sommar.join("Dag 1")),
            // It would go back into the deleted folder, or to its name.
            step(&upper.join("Dag 2"), &archive.join("Dag 2")),
            step(&sommar, &archive.join("Sommar")),
        ];
        let kept = [
            step(&beside, &archive.join("Sommar 2")),
            step(&archive.join("Sommar 3"), &beside.join("Sommar")),
            // The parent of the deleted folder was renamed: it can still be renamed back.
            step(&root.with_file_name("fo5-before"), &root),
        ];
        let image = UndoStep::Images(vec![moved_image(&beside, &archive, "a.ARW")]);
        let mut undo = UndoMoves::default();
        undo.push_folder(gone[0].clone());
        undo.push_folder(kept[0].clone());
        undo.push_folder(gone[1].clone());
        undo.push_step(image.clone());
        undo.push_folder(kept[1].clone());
        undo.push_folder(gone[2].clone());
        undo.push_folder(gone[3].clone());
        undo.push_folder(kept[2].clone());

        undo.folder_deleted(&sommar);
        let [first, second, third] = kept.map(UndoStep::Folder);
        assert_eq!(all_steps(&undo), [first, image, second, third]);
    }

    #[test]
    fn an_image_twice_in_a_batch_is_two_entries_taken_in_order() {
        let a = PathBuf::from("D:/x/a.ARW");
        let entry = |target: &str| (a.clone(), PathBuf::from(target), None);
        let mut batch = Batch::new(
            MoveKind::Reject,
            vec![entry("first"), entry("second"), entry("third")],
        );
        batch.sent(&a);
        batch.skip(&a);
        assert!(batch.contains(&a), "only the second is skipped");
        assert_eq!(
            batch.to_send(|_| false),
            [(a.clone(), PathBuf::from("third"))]
        );
        batch.answered(&a, Err("first".to_owned()));
        assert!(!batch.done());
        // A stopped worker answers an entry that was not sent.
        batch.answered(&a, Err("third".to_owned()));
        assert!(batch.done());
        assert!(batch.to_send(|_| false).is_empty());
        batch.answered(&a, Err("no entry is left".to_owned()));
        assert_eq!(
            batch.finish().failed,
            [(a.clone(), "first".to_owned()), (a, "third".to_owned())]
        );
    }

    #[test]
    fn a_failed_jpg_moved_along_by_a_later_raw_is_moved_and_keeps_its_rating() {
        let jpg = PathBuf::from("D:/x/a.JPG");
        let raw = PathBuf::from("D:/x/a.ARW");
        let target = PathBuf::from("D:/x/_rejected");
        let before = Some(Rating {
            stars: Some(2),
            label: None,
        });
        let mut batch = Batch::new(
            MoveKind::Reject,
            vec![
                (jpg.clone(), target.clone(), before.clone()),
                (raw.clone(), target, None),
            ],
        );
        let moves = vec![
            moved("D:/x/a.ARW", "D:/x/_rejected/a.ARW"),
            moved("D:/x/a.JPG", "D:/x/_rejected/a.JPG"),
        ];
        batch.answered(&jpg, Err("the file is missing".to_owned()));
        batch.answered(&raw, Ok(moves.clone()));
        let result = batch.finish();
        assert_eq!(
            result.moved,
            [
                MovedImage {
                    image: jpg,
                    moved: Vec::new(),
                    restore: before,
                },
                MovedImage {
                    image: raw,
                    moved: moves,
                    restore: None,
                },
            ]
        );
        assert!(result.failed.is_empty());
    }

    #[test]
    fn a_poll_of_a_large_batch_looks_only_at_the_images_left_to_send() {
        let images: Vec<_> = (0..10_000)
            .map(|i| PathBuf::from(format!("{i}.ARW")))
            .collect();
        let mut batch = Batch::new(
            MoveKind::Pick,
            images
                .iter()
                .map(|image| (image.clone(), PathBuf::new(), None))
                .collect(),
        );
        let looked_at = std::cell::Cell::new(0);
        let waiting = |image: &Path| {
            looked_at.set(looked_at.get() + 1);
            image == images[0] || image == images[2]
        };
        // The two that wait are passed over; the third try finds a full queue.
        let mut after = None;
        for expected in [1, 3, 4] {
            let (index, image, _) = batch.next_to_send(after, waiting).unwrap();
            assert_eq!(index, expected);
            after = Some(index);
            if index != 4 {
                batch.sent(&image);
            }
        }
        assert_eq!(looked_at.take(), 5);

        for image in &images[4..] {
            batch.sent(image);
        }
        assert_eq!(batch.next_to_send(None, waiting), None);
        assert_eq!(looked_at.take(), 2, "only the two that still wait");
        assert_eq!(batch.to_send(|_| false).len(), 2);
    }

    /// An entry of a batch as it was before T703, where every lookup searches the batch.
    #[derive(Clone)]
    struct ModelEntry {
        image: PathBuf,
        target: PathBuf,
        restore: Option<Rating>,
        sent: bool,
        skipped: bool,
        answer: Option<Result<Vec<Moved>, String>>,
    }

    struct Model(Vec<ModelEntry>);

    impl Model {
        fn contains(&self, image: &Path) -> bool {
            self.0.iter().any(|e| !e.skipped && e.image == image)
        }

        fn to_send(&self, waiting: &[PathBuf]) -> Vec<(PathBuf, PathBuf)> {
            self.0
                .iter()
                .filter(|e| !e.sent && !e.skipped && e.answer.is_none())
                .filter(|e| !waiting.contains(&e.image))
                .map(|e| (e.image.clone(), e.target.clone()))
                .collect()
        }

        fn sent(&mut self, image: &Path) {
            let mut entries = self.0.iter_mut();
            if let Some(entry) = entries.find(|e| !e.sent && !e.skipped && e.image == image) {
                entry.sent = true;
            }
        }

        fn skip(&mut self, image: &Path) {
            if let Some(entry) = self
                .0
                .iter_mut()
                .find(|e| !e.sent && !e.skipped && e.answer.is_none() && e.image == image)
            {
                entry.skipped = true;
            }
        }

        fn answered(&mut self, image: &Path, result: Result<Vec<Moved>, String>) {
            if let Some(entry) = self
                .0
                .iter_mut()
                .find(|e| !e.skipped && e.answer.is_none() && e.image == image)
            {
                entry.sent = true;
                entry.answer = Some(result);
            }
        }

        fn done(&self) -> bool {
            self.0.iter().all(|e| e.skipped || e.answer.is_some())
        }

        fn finish(&self) -> BatchResult {
            let mut result = BatchResult::default();
            for (index, entry) in self.0.iter().enumerate() {
                let with_another = || {
                    self.0.iter().enumerate().any(|(other, e)| {
                        other != index
                            && matches!(&e.answer, Some(Ok(moves))
                                if moves.iter().any(|moved| moved.from == entry.image))
                    })
                };
                let moved = match &entry.answer {
                    Some(Ok(moves)) => moves.clone(),
                    Some(Err(_)) if with_another() => Vec::new(),
                    Some(Err(reason)) => {
                        result.failed.push((entry.image.clone(), reason.clone()));
                        continue;
                    }
                    None => continue,
                };
                result.moved.push(MovedImage {
                    image: entry.image.clone(),
                    moved,
                    restore: entry.restore.clone(),
                });
            }
            result
        }
    }

    #[test]
    fn long_sequences_give_the_same_as_a_batch_that_searches_every_entry() {
        let mut seed = 703_u64;
        let mut random = move |below: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % below
        };
        // The second is the same `Path` as the first; the third is not, in spite of its letters.
        let images = [
            "D:/x/a.ARW",
            "D:/x//a.ARW",
            "D:/x/A.ARW",
            "D:/x/a.JPG",
            "D:/x/b.ARW",
            "D:/x/b.JPG",
        ]
        .map(PathBuf::from);
        for round in 0..2_000 {
            // Each entry has its own target and rating, which tell it from its duplicates.
            let entries: Vec<_> = (0..random(12))
                .map(|index| {
                    let restore = Rating {
                        stars: Some(index as i8),
                        label: None,
                    };
                    (
                        images[random(images.len())].clone(),
                        PathBuf::from(index.to_string()),
                        Some(restore),
                    )
                })
                .collect();
            let mut batch = Batch::new(MoveKind::Reject, entries.clone());
            let mut model = Model(
                entries
                    .into_iter()
                    .map(|(image, target, restore)| ModelEntry {
                        image,
                        target,
                        restore,
                        sent: false,
                        skipped: false,
                        answer: None,
                    })
                    .collect(),
            );
            for step in 0..40 {
                let image = &images[random(images.len())];
                let waiting: Vec<PathBuf> = (0..random(3))
                    .map(|_| images[random(images.len())].clone())
                    .collect();
                match random(8) {
                    0 => {
                        batch.sent(image);
                        model.sent(image);
                    }
                    1 => {
                        batch.skip(image);
                        model.skip(image);
                    }
                    2..=4 => {
                        let result = if random(2) == 0 {
                            Err(format!("{round}, {step}"))
                        } else {
                            Ok((0..random(4))
                                .map(|_| Moved {
                                    from: images[random(images.len())].clone(),
                                    to: PathBuf::from("to"),
                                })
                                .collect())
                        };
                        // What a copy is told does not change the batch.
                        batch.clone().answered(image, Err(String::new()));
                        batch.answered(image, result.clone());
                        model.answered(image, result);
                    }
                    _ => {
                        // A poll as `send_moves` does it, against one over a list made at first.
                        let outcomes: Vec<usize> = (0..12).map(|_| random(8)).collect();
                        let mut expected = Vec::new();
                        for ((image, target), outcome) in
                            model.to_send(&waiting).into_iter().zip(&outcomes)
                        {
                            expected.push((image.clone(), target));
                            match outcome {
                                0 => break,
                                1 => model.skip(&image),
                                2 => model.answered(&image, Err("stopped".to_owned())),
                                _ => model.sent(&image),
                            }
                        }
                        let mut tried = Vec::new();
                        let mut after = None;
                        while let Some((index, image, target)) =
                            batch.next_to_send(after, |path| waiting.iter().any(|w| w == path))
                        {
                            after = Some(index);
                            let outcome = outcomes[tried.len()];
                            tried.push((image.clone(), target));
                            match outcome {
                                0 => break,
                                1 => batch.skip(&image),
                                2 => batch.answered(&image, Err("stopped".to_owned())),
                                _ => batch.sent(&image),
                            }
                        }
                        assert_eq!(tried, expected, "{round}, {step}");
                    }
                }

                let is_waiting = |path: &Path| waiting.iter().any(|w| w == path);
                assert_eq!(
                    batch.to_send(is_waiting),
                    model.to_send(&waiting),
                    "{round}, {step}"
                );
                assert_eq!(batch.done(), model.done(), "{round}, {step}");
                for image in &images {
                    assert_eq!(
                        batch.contains(image),
                        model.contains(image),
                        "{round}, {step}"
                    );
                }
                assert_eq!(batch.clone().finish(), model.finish(), "{round}, {step}");
            }
        }
    }
}
