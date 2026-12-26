//! Deleting images to the Recycle Bin (ADR 0018 §2.1, §2.5, §2.7, step B3; T187): the
//! confirmation's content from the worker's `DeletePrepared` answer, one batch of deletes sent
//! behind queued rating writes and gathered when every answer has come, and where a delete is.
//! Plain Rust without I/O (GR11); the metadata worker deletes the files (T185, T186), the shell
//! connects it (T188, T189). The texts are in `deletes_text.rs`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use rawstride_metadata::{DeleteError, DeleteRefusal, DriveTotal, PreparedDelete};

use crate::deletes_text::partner_not_rejected_text;

/// Whether `a` and `b` are the same path without regard to case: the same number of components,
/// each pair equal after `to_string_lossy().to_lowercase()` (Unicode, so å and Å match). The same
/// on every platform and without I/O.
pub fn same_path(a: &Path, b: &Path) -> bool {
    let mut a = a.components();
    let mut b = b.components();
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) => {
                if x.as_os_str().to_string_lossy().to_lowercase()
                    != y.as_os_str().to_string_lossy().to_lowercase()
                {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// Hashable key for the component equality used by `same_path`.
pub fn same_path_key(path: &Path) -> Vec<String> {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

/// What the confirmation shows and the batch sends (ADR 0018 §2.5): the images to delete, the
/// number of distinct files of their groups and their total size, the image files of the same
/// name that go along without being marked (B-Q18), and the images that cannot be deleted with
/// the reason as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeletePlan {
    pub images: Vec<PathBuf>,
    pub files: usize,
    pub bytes: u64,
    /// Resolved volume roots in order of first kept group.
    pub drives: Vec<DriveTotal>,
    pub partners: Vec<PathBuf>,
    pub refused: Vec<(PathBuf, String)>,
}

/// The plan of the worker's answers, in their order. An image that is a file of an earlier kept
/// group (the JPG of a marked RAW+JPEG pair) is left out entirely, also when its own answer is an
/// error: it goes with that group. `is_image` tells an image file (one of the image types) from a
/// companion file; `partners` are the image files of the kept groups that were not sent as
/// images themselves (owner, 2026-11-18: a marked JPG left out is not a partner), each once.
pub fn plan_delete(prepared: Vec<PreparedDelete>, is_image: impl Fn(&Path) -> bool) -> DeletePlan {
    let sent: HashSet<_> = prepared
        .iter()
        .map(|answer| same_path_key(&answer.image))
        .collect();
    let mut plan = DeletePlan {
        images: Vec::new(),
        files: 0,
        bytes: 0,
        drives: Vec::new(),
        partners: Vec::new(),
        refused: Vec::new(),
    };
    let mut kept_files = HashSet::new();
    for answer in prepared {
        if kept_files.contains(&same_path_key(&answer.image)) {
            continue;
        }
        match answer.result {
            Ok(group) => {
                plan.images.push(answer.image);
                plan.bytes = plan.bytes.saturating_add(group.bytes);
                if let Some(total) = plan
                    .drives
                    .iter_mut()
                    .find(|t| same_path(&t.drive, &group.drive))
                {
                    total.bytes = total.bytes.saturating_add(group.bytes);
                } else {
                    plan.drives.push(DriveTotal {
                        drive: group.drive,
                        bytes: group.bytes,
                        capacity: group.capacity,
                    });
                }
                for file in group.files {
                    let key = same_path_key(&file);
                    if !kept_files.contains(&key) {
                        if is_image(&file) && !sent.contains(&key) {
                            plan.partners.push(file);
                        }
                        kept_files.insert(key);
                    }
                }
            }
            Err(error) => plan.refused.push((answer.image, error.reason.to_string())),
        }
    }
    plan.files = kept_files.len();
    plan
}

/// The targets of "Delete Rejected Images" (ADR 0018 §2.1, B-Q9, T190): the files for which
/// `is_rejected` is true, in the list's order. The shell gives the active tab's whole list, so a
/// filter does not hide a rejected image from the command.
pub fn rejected_images(files: &[PathBuf], is_rejected: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|file| is_rejected(file))
        .cloned()
        .collect()
}

/// The image files that go along with an image in its group (ADR 0018 B-Q3, B-Q16, T190 point
/// 6): the files of `files` after the first, which is the image itself (`DeleteGroup`'s order),
/// for which `is_image` is true; companion files such as sidecars are not.
pub fn image_partners(files: &[PathBuf], is_image: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    files
        .iter()
        .skip(1)
        .filter(|file| is_image(file))
        .cloned()
        .collect()
}

/// A rejected image whose RAW+JPEG partner is not rejected is refused (ADR 0018 B-Q16, T190): an
/// `Ok` group with another image file (a file of `group.files` after the first, which is the image
/// itself, for which `is_image` is true) that `is_rejected` says is not rejected becomes an error
/// with the reason `partner_not_rejected_text`, so `plan_delete` lists it under `refused`.
/// Everything else is kept as it is, in its order.
pub fn refuse_unrejected_partners(
    prepared: Vec<PreparedDelete>,
    is_rejected: impl Fn(&Path) -> bool,
    is_image: impl Fn(&Path) -> bool,
) -> Vec<PreparedDelete> {
    prepared
        .into_iter()
        .map(|answer| {
            let refuse = match &answer.result {
                Ok(group) => image_partners(&group.files, &is_image)
                    .iter()
                    .any(|file| !is_rejected(file)),
                Err(_) => false,
            };
            if refuse {
                PreparedDelete {
                    result: Err(DeleteError {
                        file: answer.image.clone(),
                        reason: DeleteRefusal::Failed(partner_not_rejected_text().to_owned()),
                        left: Vec::new(),
                        deleted: Vec::new(),
                    }),
                    image: answer.image,
                }
            } else {
                answer
            }
        })
        .collect()
}

/// What a finished batch of deletes gives: the images deleted, every file that went to the
/// Recycle Bin (also those of a group deleted only in part), and the images that failed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeleteResult {
    pub images: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, DeleteError)>,
}

#[derive(Clone, Debug)]
struct DeleteEntry {
    image: PathBuf,
    previous_unsent: Option<usize>,
    next_unsent: Option<usize>,
    skipped: bool,
    answer: Option<Result<Vec<PathBuf>, DeleteError>>,
}

#[derive(Clone, Debug, Default)]
struct DeleteIndices {
    unsent: VecDeque<usize>,
    unanswered: VecDeque<usize>,
    /// The entries not skipped, answered or not.
    held: usize,
}

/// The deletes of one confirmation (ADR 0018 §2.3, B-Q10), as `Batch` is for the moves: each
/// image is deleted on its own, sent once no rating write of its path waits. Images are compared
/// as given (they come from the plan).
#[derive(Clone, Debug)]
pub struct DeleteBatch {
    images: Vec<DeleteEntry>,
    by_path: HashMap<PathBuf, DeleteIndices>,
    first_unsent: Option<usize>,
    remaining: usize,
}

impl DeleteBatch {
    /// A batch of `images`, in the order they are sent.
    pub fn new(images: Vec<PathBuf>) -> DeleteBatch {
        let remaining = images.len();
        let mut by_path: HashMap<PathBuf, DeleteIndices> = HashMap::new();
        let images = images
            .into_iter()
            .enumerate()
            .map(|(index, image)| {
                let indices = by_path.entry(image.clone()).or_default();
                indices.unsent.push_back(index);
                indices.unanswered.push_back(index);
                indices.held += 1;
                DeleteEntry {
                    image,
                    previous_unsent: index.checked_sub(1),
                    next_unsent: (index + 1 < remaining).then_some(index + 1),
                    skipped: false,
                    answer: None,
                }
            })
            .collect();
        DeleteBatch {
            images,
            by_path,
            first_unsent: (remaining != 0).then_some(0),
            remaining,
        }
    }

    /// Whether `image` is one of the batch's images and is not skipped.
    pub fn contains(&self, image: &Path) -> bool {
        self.by_path
            .get(image)
            .is_some_and(|indices| indices.held != 0)
    }

    /// Iterates over sendable images in batch order without marking them. Start each poll with
    /// `None`, and resume after the last returned index when recording submissions between calls.
    /// The unsent list keeps waiting images in place for the next poll.
    pub fn to_send<'a>(
        &'a self,
        after: Option<usize>,
        is_waiting: impl Fn(&Path) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, PathBuf)> + 'a {
        let mut next = match after {
            None => self.first_unsent,
            Some(index) => self.images.get(index).and_then(|entry| entry.next_unsent),
        };
        std::iter::from_fn(move || {
            let index = next?;
            let entry = self.images.get(index)?;
            next = entry.next_unsent;
            Some((index, &entry.image))
        })
        .filter(move |(_, image)| !is_waiting(image))
        .map(|(index, image)| (index, image.clone()))
    }

    fn unlink_unsent(&mut self, index: usize) {
        let Some(entry) = self.images.get(index) else {
            return;
        };
        let previous = entry.previous_unsent;
        let next = entry.next_unsent;
        // Keep this entry's next link so the current poll can resume after it.
        if let Some(previous) = previous {
            if let Some(entry) = self.images.get_mut(previous) {
                entry.next_unsent = next;
            }
        } else {
            self.first_unsent = next;
        }
        if let Some(entry) = next.and_then(|next| self.images.get_mut(next)) {
            entry.previous_unsent = previous;
        }
    }

    /// Marks the first unsent entry for `image` as sent once the worker takes its delete.
    pub fn sent(&mut self, image: &Path) {
        if let Some(index) = self
            .by_path
            .get_mut(image)
            .and_then(|indices| indices.unsent.pop_front())
        {
            self.unlink_unsent(index);
        }
    }

    /// Leaves the first unsent entry for `image` out of the batch.
    pub fn skip(&mut self, image: &Path) {
        let Some(indices) = self.by_path.get_mut(image) else {
            return;
        };
        let Some(index) = indices.unsent.pop_front() else {
            return;
        };
        indices.held = indices.held.saturating_sub(1);
        self.unlink_unsent(index);
        if let Some(entry) = self.images.get_mut(index) {
            entry.skipped = true;
            self.remaining = self.remaining.saturating_sub(1);
        }
    }

    /// Records the worker's answer for the first unanswered, unskipped entry for `image`.
    pub fn answered(&mut self, image: &Path, result: Result<Vec<PathBuf>, DeleteError>) {
        let Some(indices) = self.by_path.get_mut(image) else {
            return;
        };
        while let Some(index) = indices.unanswered.pop_front() {
            let Some(entry) = self.images.get_mut(index).filter(|entry| !entry.skipped) else {
                continue;
            };
            entry.answer = Some(result);
            self.remaining = self.remaining.saturating_sub(1);
            if indices.unsent.front() == Some(&index) {
                indices.unsent.pop_front();
                self.unlink_unsent(index);
            }
            return;
        }
    }

    /// Whether every image has its answer or was skipped.
    pub fn done(&self) -> bool {
        self.remaining() == 0
    }

    /// The images that still need an answer, excluding skipped images.
    pub fn remaining(&self) -> usize {
        self.remaining
    }

    /// The batch's result, in the batch's order. A failed answer whose image is among another
    /// answer's files (the JPG its RAW took along) is not listed as a failure. A failed
    /// group's `deleted` files are in `files`. An image without an answer yet, or skipped,
    /// is in no list.
    pub fn finish(self) -> DeleteResult {
        // Keep the first and last group that deleted each file. A group can list the same
        // file more than once, which still does not make it another group's deletion.
        let mut gone = HashMap::new();
        for (index, entry) in self.images.iter().enumerate() {
            let files = match &entry.answer {
                Some(Ok(files)) => files,
                Some(Err(error)) => &error.deleted,
                None => continue,
            };
            for file in files {
                gone.entry(same_path_key(file))
                    .and_modify(|(_, last)| *last = index)
                    .or_insert((index, index));
            }
        }
        let mut result = DeleteResult::default();
        for (index, entry) in self.images.into_iter().enumerate() {
            match entry.answer {
                Some(Ok(files)) => {
                    result.images.push(entry.image);
                    result.files.extend(files);
                }
                Some(Err(error)) => {
                    let taken = gone
                        .get(&same_path_key(&entry.image))
                        .is_some_and(|&(first, last)| first != index || last != index);
                    result.files.extend(error.deleted.iter().cloned());
                    if !taken {
                        result.failed.push((entry.image, error));
                    }
                }
                None => {}
            }
        }
        result
    }
}

/// Where a delete is (ADR 0018 §2.10); one delete at a time, T189 drives it. `Preparing` holds the
/// images until the worker took the request (`id` is `None` while its queue is full).
#[derive(Clone, Debug, Default)]
pub enum DeleteStep {
    #[default]
    Idle,
    Preparing {
        images: Vec<PathBuf>,
        id: Option<rawstride_metadata::RequestId>,
    },
    LookingUp {
        prepared: Vec<PreparedDelete>,
        number: u64,
        paths: std::collections::HashMap<rawstride_catalog::HitKey, PathBuf>,
    },
    Confirming(DeletePlan),
    Running(DeleteBatch),
}

impl DeleteStep {
    /// Whether a delete is under way (anything but `Idle`).
    pub fn busy(&self) -> bool {
        !matches!(self, DeleteStep::Idle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rawstride_metadata::DeleteGroup;

    fn path(text: &str) -> PathBuf {
        PathBuf::from(text)
    }

    #[test]
    fn same_path_keys_follow_component_equality() {
        let paths = [
            "D:/Photos/Å.ARW",
            r"d:\photos\å.arw",
            "D:/photos//./å.arw",
            r"\\Server\Share\photos\Å.ARW",
            "//server/share/photos/å.arw",
            r"\\server\other\photos\å.arw",
            "photos/å.arw",
        ];
        for a in paths.map(Path::new) {
            for b in paths.map(Path::new) {
                assert_eq!(
                    same_path_key(a) == same_path_key(b),
                    same_path(a, b),
                    "{a:?}, {b:?}"
                );
            }
        }
    }

    #[test]
    fn duplicate_paths_find_the_first_entry_in_the_required_state() {
        let image = path("D:/x/a.ARW");
        let mut batch = DeleteBatch::new(vec![image.clone(); 4]);
        batch.sent(&image);
        batch.skip(&image);
        batch.answered(&image, Ok(vec![path("first")]));
        batch.answered(&image, Ok(vec![path("third")]));
        assert_eq!(
            batch.to_send(None, |_| false).next(),
            Some((3, image.clone()))
        );
        batch.sent(&image);
        batch.answered(&image, Ok(vec![path("fourth")]));
        assert!(batch.done());
        assert!(batch.images[1].skipped);
        assert_eq!(
            batch.finish().files,
            [path("first"), path("third"), path("fourth")]
        );
    }

    #[test]
    fn a_failed_groups_own_image_counts_as_deleted_without_hiding_its_failure() {
        let image = path("D:/x/a.ARW");
        let partner = path("D:/x/a.JPG");
        let mut batch = DeleteBatch::new(vec![image.clone(), partner.clone()]);
        let mut failure = error("D:/x/a.xmp", DeleteRefusal::OpenElsewhere);
        failure.deleted = vec![path("d:/X/A.arw"), partner.clone()];
        batch.answered(&image, Err(failure.clone()));
        batch.answered(&partner, Err(error("D:/x/a.JPG", DeleteRefusal::Missing)));
        let result = batch.finish();
        assert_eq!(result.files, failure.deleted);
        assert_eq!(result.failed, [(image, failure)]);
    }

    #[test]
    fn finish_keeps_deleted_files_of_a_failed_group_taken_along_by_another() {
        let raw = path("D:/x/a.ARW");
        let jpg = path("D:/x/a.JPG");
        let sidecar = path("D:/x/a.JPG.xmp");
        let mut batch = DeleteBatch::new(vec![raw.clone(), jpg.clone()]);
        let mut failure = error("D:/x/a.JPG", DeleteRefusal::Missing);
        failure.deleted = vec![sidecar.clone()];
        batch.answered(&jpg, Err(failure));
        let taken_along = path("d:/X/A.jpg");
        batch.answered(&raw, Ok(vec![raw.clone(), taken_along.clone()]));

        let result = batch.finish();
        assert_eq!(result.images.as_slice(), std::slice::from_ref(&raw));
        assert_eq!(result.files, [raw, taken_along, sidecar]);
        assert!(result.failed.is_empty());
    }

    #[test]
    fn sending_a_large_batch_only_visits_waiting_entries_and_attempted_submissions() {
        let images: Vec<_> = (0..10_000)
            .map(|i| PathBuf::from(format!("{i}.ARW")))
            .collect();
        let mut batch = DeleteBatch::new(images.clone());
        let mut after = None;
        let visits = std::cell::Cell::new(0);
        let waiting = |file: &Path| {
            visits.set(visits.get() + 1);
            file == images[0] || file == images[2]
        };
        for index in [1, 3, 4] {
            let (entry, image) = batch.to_send(after, waiting).next().unwrap();
            assert_eq!(image, images[index]);
            after = Some(entry);
            batch.sent(&image);
        }
        let (_, full) = batch.to_send(after, waiting).next().unwrap();
        assert_eq!(full, images[5]);
        assert_eq!(visits.get(), 6);
        visits.set(0);
        let (_, retry) = batch.to_send(None, waiting).next().unwrap();
        assert_eq!(retry, full);
        assert_eq!(visits.get(), 3);
        batch.sent(&retry);
        let next: Vec<_> = batch
            .to_send(None, |_| false)
            .take(3)
            .map(|(_, image)| image)
            .collect();
        assert_eq!(
            next,
            [images[0].clone(), images[2].clone(), images[6].clone()]
        );
    }

    fn is_image(file: &Path) -> bool {
        file.extension()
            .map(|extension| extension.to_string_lossy().to_lowercase())
            .is_some_and(|extension| {
                rawstride_raw::SUPPORTED_EXTENSIONS.contains(&extension.as_str())
            })
    }

    fn ok(image: &str, files: &[&str], bytes: u64) -> PreparedDelete {
        PreparedDelete {
            image: path(image),
            result: Ok(DeleteGroup {
                drive: path("D:/"),
                capacity: u64::MAX,
                files: files.iter().map(|file| path(file)).collect(),
                bytes,
            }),
        }
    }

    #[test]
    fn drive_totals_count_only_kept_groups_in_plan_order() {
        let mut other = ok("D:/mount/b.jpg", &["D:/mount/b.jpg"], 7);
        let group = other.result.as_mut().unwrap();
        group.drive = path("C:/");
        group.capacity = 10;
        let plan = plan_delete(
            vec![
                ok("D:/a.ARW", &["D:/a.ARW", "D:/a.jpg"], 5),
                refused("D:/missing.jpg", DeleteRefusal::Missing),
                other,
                ok("D:/a.jpg", &["D:/a.jpg"], 3),
                ok("D:/c.jpg", &["D:/c.jpg"], 4),
            ],
            is_image,
        );
        assert_eq!(
            plan.drives,
            [
                DriveTotal {
                    drive: path("D:/"),
                    bytes: 9,
                    capacity: u64::MAX
                },
                DriveTotal {
                    drive: path("C:/"),
                    bytes: 7,
                    capacity: 10
                },
            ]
        );
    }

    fn error(file: &str, reason: DeleteRefusal) -> DeleteError {
        DeleteError {
            file: path(file),
            reason,
            left: Vec::new(),
            deleted: Vec::new(),
        }
    }

    fn refused(image: &str, reason: DeleteRefusal) -> PreparedDelete {
        PreparedDelete {
            image: path(image),
            result: Err(error(image, reason)),
        }
    }

    #[test]
    fn same_path_ignores_case_also_for_a_and_a_ring() {
        assert!(same_path(
            Path::new("D:/Foton/IMG_001.ARW"),
            Path::new("d:/foton/img_001.arw")
        ));
        assert!(same_path(
            Path::new("D:/Bilder/Å/a.ARW"),
            Path::new("D:/bilder/å/A.arw")
        ));
        assert!(!same_path(Path::new("D:/x/a.ARW"), Path::new("D:/x/b.ARW")));
        assert!(!same_path(
            Path::new("D:/x/a.ARW"),
            Path::new("D:/x/y/a.ARW")
        ));
        assert!(!same_path(Path::new("D:/x"), Path::new("D:/x/a.ARW")));
        assert!(same_path(Path::new(""), Path::new("")));
    }

    #[test]
    fn the_plan_of_two_images_counts_their_files_and_size() {
        let plan = plan_delete(
            vec![
                ok("D:/x/a.ARW", &["D:/x/a.ARW", "D:/x/a.xmp"], 30_000_000),
                ok("D:/x/b.ARW", &["D:/x/b.ARW"], 25_000_000),
            ],
            is_image,
        );
        assert_eq!(
            plan,
            DeletePlan {
                images: vec![path("D:/x/a.ARW"), path("D:/x/b.ARW")],
                files: 3,
                bytes: 55_000_000,
                drives: vec![DriveTotal {
                    drive: path("D:/"),
                    bytes: 55_000_000,
                    capacity: u64::MAX
                }],
                partners: Vec::new(),
                refused: Vec::new(),
            }
        );
    }

    #[test]
    fn a_marked_cr3_and_its_jpg_are_one_image_counted_once() {
        let group = ["D:/x/IMG_001.CR3", "D:/x/IMG_001.JPG", "D:/x/IMG_001.xmp"];
        let jpg_group = [group[1], group[0], group[2]];
        let plan = plan_delete(
            vec![
                ok(group[0], &group, 40_000_000),
                ok("D:/x/img_001.jpg", &jpg_group, 40_000_000),
            ],
            is_image,
        );
        assert_eq!(plan.images, vec![path(group[0])]);
        assert_eq!(plan.files, 3);
    }

    #[test]
    fn a_marked_raw_and_its_jpg_are_one_image_counted_once() {
        let group = ["D:/x/IMG_001.ARW", "D:/x/IMG_001.JPG", "D:/x/IMG_001.xmp"];
        let jpg_group = ["D:/x/IMG_001.JPG", "D:/x/IMG_001.ARW", "D:/x/IMG_001.xmp"];
        let plan = plan_delete(
            vec![
                ok("D:/x/IMG_001.ARW", &group, 40_000_000),
                // In other case, as the shell may hold it: still the same file.
                ok("D:/x/img_001.jpg", &jpg_group, 40_000_000),
            ],
            is_image,
        );
        assert_eq!(
            plan,
            DeletePlan {
                images: vec![path("D:/x/IMG_001.ARW")],
                files: 3,
                bytes: 40_000_000,
                drives: vec![DriveTotal {
                    drive: path("D:/"),
                    bytes: 40_000_000,
                    capacity: u64::MAX
                }],
                partners: Vec::new(),
                refused: Vec::new(),
            }
        );
    }

    #[test]
    fn a_marked_jpg_left_out_is_left_out_also_when_its_own_answer_is_an_error() {
        let plan = plan_delete(
            vec![
                ok(
                    "D:/x/IMG_001.ARW",
                    &["D:/x/IMG_001.ARW", "D:/x/IMG_001.JPG"],
                    10,
                ),
                refused("D:/x/IMG_001.JPG", DeleteRefusal::OpenElsewhere),
            ],
            is_image,
        );
        assert_eq!(plan.images, vec![path("D:/x/IMG_001.ARW")]);
        assert!(plan.refused.is_empty());
        assert!(plan.partners.is_empty());
    }

    #[test]
    fn a_raw_alone_names_its_jpg_and_tiff_as_partners() {
        let plan = plan_delete(
            vec![ok(
                "D:/x/IMG_001.ARW",
                &[
                    "D:/x/IMG_001.ARW",
                    "D:/x/IMG_001.JPG",
                    "D:/x/IMG_001.ARW.xmp",
                    "D:/x/IMG_001.TIF",
                ],
                50,
            )],
            is_image,
        );
        assert_eq!(plan.images, vec![path("D:/x/IMG_001.ARW")]);
        assert_eq!(plan.files, 4);
        assert_eq!(plan.bytes, 50);
        assert_eq!(
            plan.partners,
            vec![path("D:/x/IMG_001.JPG"), path("D:/x/IMG_001.TIF")]
        );
    }

    #[test]
    fn a_refused_image_beside_a_good_one() {
        let plan = plan_delete(
            vec![
                refused("E:/DCIM/a.ARW", DeleteRefusal::Card),
                ok("D:/x/b.ARW", &["D:/x/b.ARW"], 7),
            ],
            is_image,
        );
        assert_eq!(plan.images, vec![path("D:/x/b.ARW")]);
        assert_eq!(plan.files, 1);
        assert_eq!(plan.bytes, 7);
        assert_eq!(
            plan.refused,
            vec![(
                path("E:/DCIM/a.ARW"),
                "the drive is a memory card".to_owned()
            )]
        );
    }

    #[test]
    fn only_refused_images_give_no_images() {
        let plan = plan_delete(
            vec![
                refused("E:/DCIM/a.ARW", DeleteRefusal::Card),
                refused("D:/x/b.ARW", DeleteRefusal::Missing),
            ],
            is_image,
        );
        assert!(plan.images.is_empty());
        assert_eq!(plan.files, 0);
        assert_eq!(plan.bytes, 0);
        assert_eq!(plan.refused.len(), 2);
    }

    #[test]
    fn to_send_waits_for_a_pending_write_and_never_gives_a_sent_image_again() {
        let a = path("D:/x/a.ARW");
        let b = path("D:/x/b.ARW");
        let mut batch = DeleteBatch::new(vec![a.clone(), b.clone()]);
        assert!(batch.contains(&a));
        assert!(!batch.contains(Path::new("D:/x/c.ARW")));

        let pending_a = |image: &Path| image == a;
        assert_eq!(
            batch
                .to_send(None, pending_a)
                .map(|(_, image)| image)
                .collect::<Vec<_>>(),
            vec![b.clone()]
        );
        // `to_send` marks nothing.
        assert_eq!(
            batch
                .to_send(None, pending_a)
                .map(|(_, image)| image)
                .collect::<Vec<_>>(),
            vec![b.clone()]
        );
        batch.sent(&b);
        assert!(
            batch
                .to_send(None, pending_a)
                .map(|(_, image)| image)
                .collect::<Vec<_>>()
                .is_empty()
        );

        // The write was answered: a goes now, b never again.
        assert_eq!(
            batch
                .to_send(None, |_| false)
                .map(|(_, image)| image)
                .collect::<Vec<_>>(),
            vec![a.clone()]
        );
        batch.sent(&a);
        assert!(
            batch
                .to_send(None, |_| false)
                .map(|(_, image)| image)
                .collect::<Vec<_>>()
                .is_empty()
        );
        assert!(!batch.done());
    }

    #[test]
    fn a_skipped_image_is_not_sent_and_needs_no_answer() {
        let a = path("D:/x/a.ARW");
        let b = path("D:/x/b.ARW");
        let mut batch = DeleteBatch::new(vec![a.clone(), b.clone()]);
        batch.skip(&a);
        assert!(!batch.contains(&a));
        assert_eq!(
            batch
                .to_send(None, |_| false)
                .map(|(_, image)| image)
                .collect::<Vec<_>>(),
            vec![b.clone()]
        );
        batch.answered(&a, Ok(vec![a.clone()]));
        batch.answered(&b, Ok(vec![b.clone()]));
        assert!(batch.done());
        let result = batch.finish();
        assert_eq!(result.images, vec![b.clone()]);
        assert_eq!(result.files, vec![b]);
    }

    #[test]
    fn finish_sorts_the_answers_and_drops_a_partner_deleted_by_another_image() {
        let raw = path("D:/x/IMG_001.ARW");
        let jpg = path("D:/x/IMG_001.JPG");
        let other = path("D:/x/IMG_002.ARW");
        let locked = path("D:/x/IMG_003.ARW");
        let partly = path("D:/x/IMG_004.ARW");
        let mut batch = DeleteBatch::new(vec![
            raw.clone(),
            jpg.clone(),
            other.clone(),
            locked.clone(),
            partly.clone(),
        ]);
        for image in [&raw, &jpg, &other, &locked, &partly] {
            batch.sent(image);
        }
        let raw_files = vec![raw.clone(), jpg.clone(), path("D:/x/IMG_001.ARW.xmp")];
        batch.answered(&raw, Ok(raw_files.clone()));
        assert!(!batch.done());
        // The JPG went with its RAW: its own answer fails, and is not a failure.
        batch.answered(&jpg, Err(error("D:/x/img_001.jpg", DeleteRefusal::Missing)));
        batch.answered(&other, Ok(vec![other.clone()]));
        let locked_error = error("D:/x/IMG_003.xmp", DeleteRefusal::OpenElsewhere);
        batch.answered(&locked, Err(locked_error.clone()));
        let partly_error = DeleteError {
            file: path("D:/x/IMG_004.xmp"),
            reason: DeleteRefusal::Failed("Access is denied.".to_owned()),
            left: vec![path("D:/x/IMG_004.xmp")],
            deleted: vec![partly.clone()],
        };
        batch.answered(&partly, Err(partly_error.clone()));
        // A second answer changes nothing.
        batch.answered(
            &other,
            Err(error("D:/x/IMG_002.ARW", DeleteRefusal::Missing)),
        );
        assert!(batch.done());

        let result = batch.finish();
        assert_eq!(result.images, vec![raw.clone(), other.clone()]);
        let mut files = raw_files;
        files.push(other);
        files.push(partly.clone());
        assert_eq!(result.files, files);
        assert_eq!(
            result.failed,
            vec![(locked, locked_error), (partly, partly_error)]
        );
    }

    #[test]
    fn rejected_images_keeps_the_order_and_leaves_out_the_others() {
        let files = vec![
            path("D:/x/a.ARW"),
            path("D:/x/b.ARW"),
            path("D:/x/c.JPG"),
            path("D:/x/d.ARW"),
        ];
        let rejected = [path("D:/x/d.ARW"), path("D:/x/a.ARW")];
        let images = rejected_images(&files, |file| rejected.iter().any(|known| known == file));
        assert_eq!(images, vec![path("D:/x/a.ARW"), path("D:/x/d.ARW")]);
        assert!(rejected_images(&files, |_| false).is_empty());
        assert!(rejected_images(&[], |_| true).is_empty());
    }

    #[test]
    fn image_partners_are_the_image_files_after_the_image_itself() {
        let files = [
            path("D:/x/IMG_001.ARW"),
            path("D:/x/IMG_001.ARW.xmp"),
            path("D:/x/IMG_001.tif"),
            path("D:/x/IMG_001.xmp"),
            path("D:/x/IMG_001.JPG"),
        ];
        assert_eq!(
            image_partners(&files, is_image),
            vec![path("D:/x/IMG_001.tif"), path("D:/x/IMG_001.JPG")]
        );
        // The image itself is never its own partner, and a group of the image alone has none.
        assert!(image_partners(&files[..2], is_image).is_empty());
        assert!(image_partners(&[], is_image).is_empty());
    }

    /// The tab's list as `main.rs`'s closure reads it: the file compared with `same_path`, and a
    /// file not in the list counts as not rejected.
    fn rejected_in(tab: &[(PathBuf, bool)]) -> impl Fn(&Path) -> bool + '_ {
        move |file| {
            tab.iter()
                .find(|(known, _)| same_path(known, file))
                .is_some_and(|(_, rejected)| *rejected)
        }
    }

    fn partner_refused(image: &str) -> PreparedDelete {
        refused(
            image,
            DeleteRefusal::Failed("its RAW+JPEG partner is not rejected".to_owned()),
        )
    }

    #[test]
    fn refuse_unrejected_partners_refuses_a_raw_whose_jpg_is_not_rejected() {
        let tab = [
            (path("D:/x/IMG_001.ARW"), true),
            (path("D:/x/IMG_001.JPG"), false),
            (path("D:/x/IMG_002.ARW"), true),
        ];
        let prepared = refuse_unrejected_partners(
            vec![
                // The worker's path of the partner in other case: still the tab's file.
                ok(
                    "D:/x/IMG_001.ARW",
                    &["D:/x/IMG_001.ARW", "D:/x/img_001.jpg", "D:/x/IMG_001.xmp"],
                    10,
                ),
                ok("D:/x/IMG_002.ARW", &["D:/x/IMG_002.ARW"], 5),
            ],
            rejected_in(&tab),
            is_image,
        );
        assert_eq!(
            prepared,
            vec![
                partner_refused("D:/x/IMG_001.ARW"),
                ok("D:/x/IMG_002.ARW", &["D:/x/IMG_002.ARW"], 5),
            ]
        );
        let plan = plan_delete(prepared, is_image);
        assert_eq!(plan.images, vec![path("D:/x/IMG_002.ARW")]);
        assert_eq!(
            plan.refused,
            vec![(
                path("D:/x/IMG_001.ARW"),
                "its RAW+JPEG partner is not rejected".to_owned()
            )]
        );
    }

    #[test]
    fn refuse_unrejected_partners_keeps_a_pair_where_both_are_rejected() {
        let tab = [
            (path("D:/x/IMG_001.ARW"), true),
            (path("D:/x/IMG_001.JPG"), true),
        ];
        let answers = vec![
            ok(
                "D:/x/IMG_001.ARW",
                &["D:/x/IMG_001.ARW", "D:/x/IMG_001.JPG", "D:/x/IMG_001.xmp"],
                10,
            ),
            ok(
                "D:/x/IMG_001.JPG",
                &["D:/x/IMG_001.JPG", "D:/x/IMG_001.ARW", "D:/x/IMG_001.xmp"],
                10,
            ),
        ];
        let prepared = refuse_unrejected_partners(answers.clone(), rejected_in(&tab), is_image);
        assert_eq!(prepared, answers);
    }

    #[test]
    fn refuse_unrejected_partners_leaves_a_group_without_a_partner_as_it_is() {
        let answers = vec![
            ok("D:/x/a.ARW", &["D:/x/a.ARW", "D:/x/a.ARW.xmp"], 10),
            refused("E:/DCIM/b.ARW", DeleteRefusal::Card),
        ];
        // Not even the images are rejected here: only image files after the first are asked
        // about, and an error stays as it is.
        let prepared = refuse_unrejected_partners(answers.clone(), |_| false, is_image);
        assert_eq!(prepared, answers);
    }

    #[test]
    fn refuse_unrejected_partners_refuses_a_raw_whose_jpg_is_not_in_the_tab() {
        let tab = [(path("D:/x/IMG_001.ARW"), true)];
        let prepared = refuse_unrejected_partners(
            vec![ok(
                "D:/x/IMG_001.ARW",
                &["D:/x/IMG_001.ARW", "D:/x/IMG_001.JPG"],
                10,
            )],
            rejected_in(&tab),
            is_image,
        );
        assert_eq!(prepared, vec![partner_refused("D:/x/IMG_001.ARW")]);
    }

    #[test]
    fn busy_is_true_for_every_step_but_idle() {
        assert!(!DeleteStep::default().busy());
        assert!(!DeleteStep::Idle.busy());
        assert!(
            DeleteStep::Preparing {
                images: vec![path("D:/x/a.ARW")],
                id: None,
            }
            .busy()
        );
        assert!(
            DeleteStep::Preparing {
                images: Vec::new(),
                id: Some(7),
            }
            .busy()
        );
        assert!(DeleteStep::Confirming(plan_delete(Vec::new(), |_| true)).busy());
        assert!(DeleteStep::Running(DeleteBatch::new(Vec::new())).busy());
    }

    #[test]
    fn a_batch_holds_an_image_until_every_entry_of_it_is_skipped() {
        let a = path("D:/x/a.ARW");
        let b = path("D:/x/b.ARW");
        let mut batch = DeleteBatch::new(vec![a.clone(), b.clone(), a.clone()]);
        assert!(
            !batch.contains(Path::new("D:/x/A.ARW")),
            "compared as given"
        );
        batch.skip(&a);
        assert!(batch.contains(&a), "the second entry is left");
        batch.skip(&a);
        assert!(!batch.contains(&a));
        // A sent or answered entry cannot be skipped and stays held.
        batch.sent(&b);
        batch.skip(&b);
        assert!(batch.contains(&b));
        batch.answered(&b, Ok(Vec::new()));
        batch.skip(&b);
        assert!(batch.contains(&b));
        assert!(batch.done());
    }
}
