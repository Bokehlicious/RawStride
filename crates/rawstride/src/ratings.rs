//! Star ratings and colour labels in RawStride (ADR 0013): the key map and the optimistic rating
//! store; their texts are in `rating_text.rs` (T116). Plain Rust without I/O (GR11); drawing comes
//! in step B3.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt;
use std::path::{Path, PathBuf};

use rawstride_metadata::{
    MetadataWorker, Rating, RatingChange, RequestId, SubmitError, supports_rating,
};

use crate::rating_text::{
    UNSUPPORTED_TEXT, failure_message, failures_text, path_resolution_text, worker_stopped_text,
};

/// A rating or label change requested by a keyboard shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RatingKey {
    Stars(u8),
    Label(&'static str),
    ClearLabel,
    Reject,
}

/// Maps rating shortcuts without changing the existing loupe or grid key maps.
pub fn rating_key_action(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> Option<RatingKey> {
    use egui::Key as K;

    if shift || (ctrl && alt) {
        return None;
    }

    if ctrl {
        return match key {
            K::Num0 => Some(RatingKey::ClearLabel),
            K::Num1 => Some(RatingKey::Label("Red")),
            K::Num2 => Some(RatingKey::Label("Yellow")),
            K::Num3 => Some(RatingKey::Label("Green")),
            K::Num4 => Some(RatingKey::Label("Blue")),
            K::Num5 => Some(RatingKey::Label("Purple")),
            _ => None,
        };
    }

    if alt {
        return match key {
            K::Num0 => Some(RatingKey::Stars(0)),
            K::Num1 => Some(RatingKey::Stars(1)),
            K::Num2 => Some(RatingKey::Stars(2)),
            K::Num3 => Some(RatingKey::Stars(3)),
            K::Num4 => Some(RatingKey::Stars(4)),
            K::Num5 => Some(RatingKey::Stars(5)),
            _ => None,
        };
    }

    match key {
        K::Num0 => Some(RatingKey::Stars(0)),
        K::Num1 => Some(RatingKey::Stars(1)),
        K::Num2 => Some(RatingKey::Stars(2)),
        K::Num3 => Some(RatingKey::Stars(3)),
        K::Num4 => Some(RatingKey::Stars(4)),
        K::Num5 => Some(RatingKey::Stars(5)),
        K::Num6 => Some(RatingKey::Label("Red")),
        K::Num7 => Some(RatingKey::Label("Yellow")),
        K::Num8 => Some(RatingKey::Label("Green")),
        K::Num9 => Some(RatingKey::Label("Blue")),
        K::X => Some(RatingKey::Reject),
        _ => None,
    }
}

/// What a rating shortcut changes, for an image with the rating `current`: 0–5 and X the stars, the
/// label keys the label. X and a label again take it away.
pub fn key_change(current: &Rating, key: RatingKey) -> RatingChange {
    let has_it = match key {
        RatingKey::Label(label) => current.label.as_deref() == Some(label),
        RatingKey::Reject => current.stars == Some(-1),
        RatingKey::Stars(_) | RatingKey::ClearLabel => false,
    };
    change_of(key, has_it)
}

/// What `key` changes; `clear` when a label or X takes away the value it otherwise sets.
fn change_of(key: RatingKey, clear: bool) -> RatingChange {
    match key {
        RatingKey::Stars(0) => RatingChange::of_stars(None),
        RatingKey::Stars(stars @ 1..=5) => RatingChange::of_stars(Some(stars as i8)),
        RatingKey::Stars(_) => RatingChange::default(),
        RatingKey::Label(label) => RatingChange::of_label((!clear).then(|| label.to_owned())),
        RatingKey::ClearLabel => RatingChange::of_label(None),
        RatingKey::Reject => RatingChange::of_stars((!clear).then_some(-1)),
    }
}

/// Applies a rating shortcut while preserving the other half of the rating.
pub fn apply(current: &Rating, key: RatingKey) -> Rating {
    let mut next = current.clone();
    key_change(current, key).apply_to(&mut next);
    next
}

/// A metadata request writer, separated from ExifTool so the rating queue can be tested directly.
pub trait RatingWriter {
    fn write_rating(
        &mut self,
        path: PathBuf,
        change: RatingChange,
    ) -> Result<RequestId, SubmitError>;
}

impl RatingWriter for MetadataWorker {
    fn write_rating(
        &mut self,
        path: PathBuf,
        change: RatingChange,
    ) -> Result<RequestId, SubmitError> {
        MetadataWorker::write_rating(self, path, change)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RatingRefused {
    Unsupported,
    PathResolution(String),
}

impl fmt::Display for RatingRefused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => formatter.write_str(UNSUPPORTED_TEXT),
            Self::PathResolution(error) => formatter.write_str(&path_resolution_text(error)),
        }
    }
}

impl std::error::Error for RatingRefused {}

/// The writes not sent yet, in order, at most one for each path. The ratings and the orientations
/// use it.
#[derive(Clone, Debug, Default)]
pub(crate) struct WriteQueue<V> {
    writes: VecDeque<(PathBuf, V)>,
    /// The number of each queued path: its place in `writes` plus `first`.
    numbers: HashMap<PathBuf, usize>,
    /// The number of the front write: how many have been taken.
    first: usize,
}

impl<V> WriteQueue<V> {
    /// Queues `value` for `path` last, or in the place of the path's queued write. Returns whether
    /// a write was added.
    pub(crate) fn put(&mut self, path: PathBuf, value: V) -> bool {
        if let Some(queued) = self.get_mut(&path) {
            *queued = value;
            return false;
        }
        self.numbers
            .insert(path.clone(), self.first + self.writes.len());
        self.writes.push_back((path, value));
        true
    }

    fn place(&self, path: &Path) -> Option<usize> {
        self.numbers.get(path)?.checked_sub(self.first)
    }

    /// The queued write of `path`.
    pub(crate) fn get(&self, path: &Path) -> Option<&V> {
        self.writes.get(self.place(path)?).map(|(_, value)| value)
    }

    fn get_mut(&mut self, path: &Path) -> Option<&mut V> {
        let place = self.place(path)?;
        self.writes.get_mut(place).map(|(_, value)| value)
    }

    pub(crate) fn front(&self) -> Option<&(PathBuf, V)> {
        self.writes.front()
    }

    pub(crate) fn pop_front(&mut self) {
        if let Some((path, _)) = self.writes.pop_front() {
            self.numbers.remove(&path);
            self.first += 1;
        }
    }

    pub(crate) fn contains(&self, path: &Path) -> bool {
        self.numbers.contains_key(path)
    }

    pub(crate) fn len(&self) -> usize {
        self.writes.len()
    }

    /// The queued writes, in order.
    fn iter(&self) -> impl Iterator<Item = (&PathBuf, &V)> {
        self.writes.iter().map(|(path, value)| (path, value))
    }

    /// The queued paths, in order.
    pub(crate) fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.iter().map(|(path, _)| path)
    }
}

#[derive(Clone, Debug)]
struct SentWrite {
    path: PathBuf,
    change: RatingChange,
    /// The last read of the image was sent after this write, so it has seen it.
    seen: bool,
}

#[derive(Clone, Debug, Default)]
struct RatingEntry {
    /// The last read value with the changes written since.
    confirmed: Option<Rating>,
    /// `confirmed` with the changes that have no answer on top, except those the read has seen.
    shown: Option<Rating>,
}

/// The file name and the error text of the last failed write.
#[derive(Clone, Debug)]
struct WriteFailure {
    name: String,
    error: String,
}

/// Optimistic per-image ratings and the ordered, non-blocking metadata write queue.
#[derive(Clone, Debug, Default)]
pub struct RatingStore {
    entries: HashMap<PathBuf, RatingEntry>,
    queued: WriteQueue<RatingChange>,
    sent: BTreeMap<RequestId, SentWrite>,
    // Queued and sent writes can coexist for the same path.
    pending_counts: HashMap<PathBuf, usize>,
    /// Write failures since the last accepted `set` or `set_many` (ADR 0014 Q6).
    failure_count: usize,
    last_failure: Option<WriteFailure>,
    /// The stars that reads found in images whose own change of the stars was not written yet.
    stars_found: Vec<(PathBuf, Option<i8>)>,
    /// The images whose X an undo may take back, each with the number of the first write of its
    /// stars since then, once it is sent: a read after that write finds the X itself.
    followed_stars: HashMap<PathBuf, Option<RequestId>>,
}

impl RatingStore {
    /// Applies a rating key immediately and queues what it changes for the metadata worker.
    pub fn set(&mut self, path: &Path, key: RatingKey) -> Result<(), RatingRefused> {
        if !supports_rating(path) {
            return Err(RatingRefused::Unsupported);
        }
        let path = absolute_path(path)?;
        let change = key_change(&self.current(&path), key);
        self.reset_failures();
        self.put(path, change);
        Ok(())
    }

    /// Applies one rating key to several images with one decision for the whole batch
    /// (ADR 0014 §2.7). Files that cannot carry ratings are skipped. A label or a reject is
    /// cleared only when every image already has it, otherwise it is set on every image; stars
    /// and clearing the label work as `set`. The other half of each rating is not changed. Returns
    /// the number of images set; nothing changes when the batch is refused.
    pub fn set_many(&mut self, paths: &[PathBuf], key: RatingKey) -> Result<usize, RatingRefused> {
        let supported: Vec<&PathBuf> = paths.iter().filter(|path| supports_rating(path)).collect();
        if supported.is_empty() {
            return Err(RatingRefused::Unsupported);
        }
        let targets = supported
            .into_iter()
            .map(|path| absolute_path(path))
            .collect::<Result<Vec<_>, _>>()?;
        let clear = match key {
            RatingKey::Label(label) => targets
                .iter()
                .all(|path| self.current(path).label.as_deref() == Some(label)),
            RatingKey::Reject => targets
                .iter()
                .all(|path| self.current(path).stars == Some(-1)),
            RatingKey::Stars(_) | RatingKey::ClearLabel => false,
        };
        let change = change_of(key, clear);

        self.reset_failures();
        let count = targets.len();
        for path in targets {
            self.put(path, change.clone());
        }
        Ok(count)
    }

    /// The status-line text for the write failures since the last key (ADR 0014 Q6): `None`
    /// without failures, the message of the failed image for one, and the count plus the last
    /// failure for more.
    pub fn failure_text(&self) -> Option<String> {
        let last = self.last_failure.as_ref()?;
        match self.failure_count {
            0 => None,
            1 => Some(failure_message(&last.name, &last.error)),
            count => Some(failures_text(count, &last.name, &last.error)),
        }
    }

    /// Whether a write for `path` is queued and not yet sent to the metadata worker. The store's
    /// keys are absolute paths, so `path` is passed absolute.
    pub fn is_queued(&self, path: &Path) -> bool {
        self.queued.contains(path)
    }

    /// Whether a write for `path` is queued or sent and has no answer yet (`path` absolute): a move
    /// of the image waits until this is false, so a failed write is rolled back first (T178).
    pub fn is_pending(&self, path: &Path) -> bool {
        self.pending_counts.contains_key(path)
    }

    /// The rating a key would start from (`path` absolute): the shown value, otherwise the
    /// confirmed one, otherwise the default. A move by X keeps it, so the undo can restore it
    /// (ADR 0017 U9-Q8, T172).
    pub fn current_rating(&self, path: &Path) -> Rating {
        self.current(path)
    }

    /// The rating of `path` (absolute) without the changes that have no answer yet: what the last
    /// read found and what has been written since. `None` when nothing is known or the image has
    /// no rating.
    pub fn confirmed(&self, path: &Path) -> Option<&Rating> {
        self.entries.get(path)?.confirmed.as_ref()
    }

    /// Shows and queues exactly `stars` for `path`, as `set` does after its key is applied, with
    /// the same checks of the path; the label is not changed. Used by the undo of an X (ADR 0017
    /// U9-Q8, T172).
    pub fn restore(&mut self, path: &Path, stars: Option<i8>) -> Result<(), RatingRefused> {
        if !supports_rating(path) {
            return Err(RatingRefused::Unsupported);
        }
        let path = absolute_path(path)?;
        self.reset_failures();
        self.put(path, RatingChange::of_stars(stars));
        Ok(())
    }

    /// Whether a change of the stars of `path` (absolute) waits to be written.
    pub fn stars_pending(&self, path: &Path) -> bool {
        self.unseen(path).any(|change| change.stars.is_some())
    }

    /// From now on, `take_stars_found` gives for `path` (absolute) only what reads find before the
    /// first change of its stars that is not sent yet. Called when an X is queued.
    pub fn follow_stars(&mut self, path: PathBuf) {
        self.followed_stars.insert(path, None);
    }

    /// No undo needs the stars of the followed images any more.
    pub fn unfollow_stars(&mut self) {
        self.followed_stars.clear();
    }

    /// Whether the read `read_id` was sent before the write of the first change of the stars of
    /// `path` since it is followed. True for an image that is not followed.
    fn before_new_stars(&self, read_id: RequestId, path: &Path) -> bool {
        match self.followed_stars.get(path) {
            Some(Some(first)) => read_id < *first,
            Some(None) | None => true,
        }
    }

    /// Notes the stars in `ratings`, the answer of the read `read_id` that no tab waits for any
    /// more, as `read` does. An image without a rating is not in it.
    pub fn read_dropped(&mut self, read_id: RequestId, ratings: &HashMap<PathBuf, Rating>) {
        let unseen = self
            .sent
            .range(read_id.saturating_add(1)..)
            .map(|(_, write)| (&write.path, &write.change))
            .chain(self.queued.iter())
            .filter(|(_, change)| change.stars.is_some());
        for (path, _) in unseen {
            if self.before_new_stars(read_id, path)
                && let Some(rating) = ratings.get(path)
            {
                self.stars_found.push((path.clone(), rating.stars));
            }
        }
    }

    /// The stars that reads found since the last call in images with a change of the stars that the
    /// read had not seen: what that change replaces in the file. The undo of an X gives them back.
    pub fn take_stars_found(&mut self) -> Vec<(PathBuf, Option<i8>)> {
        std::mem::take(&mut self.stars_found)
    }

    /// The value a key starts from: the shown value, otherwise the confirmed one.
    fn current(&self, path: &Path) -> Rating {
        self.entries
            .get(path)
            .and_then(|entry| entry.shown.as_ref().or(entry.confirmed.as_ref()))
            .cloned()
            .unwrap_or_default()
    }

    /// Shows `change` at once and queues it. An unsent write of the path gets it as well, so the two
    /// become one write; for the same half the last change holds.
    fn put(&mut self, path: PathBuf, change: RatingChange) {
        let entry = self.entries.entry(path.clone()).or_default();
        change.apply_to(entry.shown.get_or_insert_default());

        if let Some(queued) = self.queued.get_mut(&path) {
            queued.add(change);
        } else if self.queued.put(path.clone(), change) {
            *self.pending_counts.entry(path).or_default() += 1;
        }
    }

    /// The changes of `path` that its last read has not seen, in order: those sent, then the queued
    /// one.
    fn unseen(&self, path: &Path) -> impl Iterator<Item = &RatingChange> {
        self.sent
            .values()
            .filter(move |write| !write.seen && write.path == path)
            .map(|write| &write.change)
            .chain(self.queued.get(path))
    }

    /// Shows the confirmed rating of `path` with the changes not seen on top, half by half.
    fn show_again(&mut self, path: &Path) {
        let Some(entry) = self.entries.get(path) else {
            return;
        };
        let mut shown = entry.confirmed.clone();
        for change in self.unseen(path) {
            change.apply_to(shown.get_or_insert_default());
        }
        if let Some(entry) = self.entries.get_mut(path) {
            entry.shown = shown;
        }
    }

    fn reset_failures(&mut self) {
        self.failure_count = 0;
        self.last_failure = None;
    }

    /// Sends writes in key order. Back-pressure keeps the remaining writes queued.
    pub fn pump(&mut self, writer: &mut impl RatingWriter) -> Vec<String> {
        let mut failures = Vec::new();
        while let Some((path, change)) = self.queued.front().cloned() {
            match writer.write_rating(path.clone(), change.clone()) {
                Ok(id) => {
                    self.queued.pop_front();
                    if change.stars.is_some()
                        && let Some(first) = self.followed_stars.get_mut(&path)
                    {
                        first.get_or_insert(id);
                    }
                    let write = SentWrite {
                        path: path.clone(),
                        change,
                        seen: false,
                    };
                    let replaced = self.sent.insert(id, write);
                    // Changes count in the order of the writes' numbers. The highest is the last, as
                    // the queued one was.
                    if self.sent.range(id..).nth(1).is_some() {
                        self.show_again(&path);
                    }
                    if let Some(replaced) = replaced {
                        self.complete_pending(&replaced.path);
                        self.show_again(&replaced.path);
                    }
                }
                Err(SubmitError::QueueFull) => break,
                Err(SubmitError::Stopped) => {
                    self.queued.pop_front();
                    self.complete_pending(&path);
                    if let Some(message) = self.fail_write(&path, worker_stopped_text().to_owned())
                    {
                        failures.push(message);
                    }
                }
            }
        }
        failures
    }

    /// Returns the change sent for this request and path.
    pub fn sent_change(&self, id: RequestId, path: &Path) -> Option<RatingChange> {
        self.sent
            .get(&id)
            .filter(|write| write.path == path)
            .map(|write| write.change.clone())
    }

    /// Completes a sent write and returns a user-facing message when it failed. Only the halves it
    /// changed are confirmed or taken back, and a newer change of the same half stays shown.
    pub fn written(
        &mut self,
        id: RequestId,
        path: &Path,
        result: Result<(), String>,
    ) -> Option<String> {
        let write = self.sent.remove(&id)?;
        if write.path != path {
            let _ = self.sent.insert(id, write);
            return None;
        }
        self.complete_pending(path);
        match result {
            Ok(()) => {
                if let Some(entry) = self.entries.get_mut(path) {
                    write
                        .change
                        .apply_to(entry.confirmed.get_or_insert_default());
                }
                self.show_again(path);
                None
            }
            Err(error) => self.fail_write(path, error),
        }
    }

    /// Applies a folder read. The changes it has not seen stay shown on top, each in its own half:
    /// the queued ones and those sent after the read.
    pub fn read(
        &mut self,
        read_id: RequestId,
        ratings: &HashMap<PathBuf, Rating>,
        paths: &[PathBuf],
    ) {
        for path in paths {
            let rating = ratings.get(path);
            self.entries.entry(path.clone()).or_default().confirmed = rating.cloned();
            for (id, write) in &mut self.sent {
                if write.path == *path {
                    write.seen = *id <= read_id;
                }
            }
            self.show_again(path);
            // The catalog's values have the number 0: they are not read from the file.
            if read_id != 0 && self.stars_pending(path) && self.before_new_stars(read_id, path) {
                self.stars_found
                    .push((path.clone(), rating.and_then(|rating| rating.stars)));
            }
        }
    }

    pub fn shown(&self, path: &Path) -> Option<&Rating> {
        self.entries.get(path)?.shown.as_ref()
    }

    pub fn pending(&self) -> usize {
        self.queued.len() + self.sent.len()
    }

    pub fn pending_paths(&self) -> Vec<PathBuf> {
        let mut seen = HashSet::new();
        self.sent
            .values()
            .map(|write| &write.path)
            .chain(self.queued.paths())
            .filter(|path| seen.insert(*path))
            .cloned()
            .collect()
    }

    pub fn prune(&mut self, keep: impl Fn(&Path) -> bool) {
        let pending = &self.pending_counts;
        self.entries
            .retain(|path, _| keep(path) || pending.contains_key(path));
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.entries.contains_key(path)
    }

    pub fn fail_sent(&mut self) -> Vec<String> {
        let ids: Vec<_> = self.sent.keys().copied().collect();
        ids.into_iter()
            .filter_map(|id| {
                let write = self.sent.remove(&id)?;
                self.complete_pending(&write.path);
                self.fail_write(&write.path, worker_stopped_text().to_owned())
            })
            .collect()
    }

    fn complete_pending(&mut self, path: &Path) {
        if let Some(count) = self.pending_counts.get_mut(path) {
            *count -= 1;
            if *count == 0 {
                self.pending_counts.remove(path);
            }
        }
    }

    /// Notes a failed write that no longer waits, and shows the rating without its change.
    fn fail_write(&mut self, path: &Path, error: String) -> Option<String> {
        self.show_again(path);
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        let message = failure_message(&name, &error);
        self.failure_count = self.failure_count.saturating_add(1);
        self.last_failure = Some(WriteFailure { name, error });
        Some(message)
    }
}

pub(crate) fn absolute_path(path: &Path) -> Result<PathBuf, RatingRefused> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        std::env::current_dir()
            .map(|current_dir| current_dir.join(path))
            .map_err(|error| RatingRefused::PathResolution(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::{RatingKey, RatingRefused, RatingStore, RatingWriter, apply, rating_key_action};
    use crate::rating_text::{failure_message, failures_text, worker_stopped_text};
    use egui::Key as K;
    use rawstride_metadata::{Rating, RatingChange, RequestId, SubmitError};
    use std::collections::{BTreeMap, HashMap, VecDeque};
    use std::path::{Path, PathBuf};

    const DIGITS: [K; 10] = [
        K::Num0,
        K::Num1,
        K::Num2,
        K::Num3,
        K::Num4,
        K::Num5,
        K::Num6,
        K::Num7,
        K::Num8,
        K::Num9,
    ];

    fn rating(stars: Option<i8>, label: Option<&str>) -> Rating {
        Rating {
            stars,
            label: label.map(str::to_owned),
        }
    }

    #[test]
    fn rating_shortcuts_match_the_accepted_key_map() {
        for (key, expected) in [
            (K::Num0, RatingKey::Stars(0)),
            (K::Num1, RatingKey::Stars(1)),
            (K::Num2, RatingKey::Stars(2)),
            (K::Num3, RatingKey::Stars(3)),
            (K::Num4, RatingKey::Stars(4)),
            (K::Num5, RatingKey::Stars(5)),
            (K::Num6, RatingKey::Label("Red")),
            (K::Num7, RatingKey::Label("Yellow")),
            (K::Num8, RatingKey::Label("Green")),
            (K::Num9, RatingKey::Label("Blue")),
            (K::X, RatingKey::Reject),
        ] {
            assert_eq!(rating_key_action(key, false, false, false), Some(expected));
        }

        for (key, expected) in [
            (K::Num0, RatingKey::Stars(0)),
            (K::Num1, RatingKey::Stars(1)),
            (K::Num2, RatingKey::Stars(2)),
            (K::Num3, RatingKey::Stars(3)),
            (K::Num4, RatingKey::Stars(4)),
            (K::Num5, RatingKey::Stars(5)),
        ] {
            assert_eq!(rating_key_action(key, false, false, true), Some(expected));
        }

        for (key, expected) in [
            (K::Num0, RatingKey::ClearLabel),
            (K::Num1, RatingKey::Label("Red")),
            (K::Num2, RatingKey::Label("Yellow")),
            (K::Num3, RatingKey::Label("Green")),
            (K::Num4, RatingKey::Label("Blue")),
            (K::Num5, RatingKey::Label("Purple")),
        ] {
            assert_eq!(rating_key_action(key, true, false, false), Some(expected));
        }
    }

    #[test]
    fn shift_and_ctrl_alt_rating_keys_are_ignored_and_existing_maps_are_unchanged() {
        for key in [
            K::Num0,
            K::Num1,
            K::Num2,
            K::Num3,
            K::Num4,
            K::Num5,
            K::Num6,
            K::Num7,
            K::Num8,
            K::Num9,
            K::X,
        ] {
            assert_eq!(rating_key_action(key, false, true, false), None, "{key:?}");
            assert_eq!(rating_key_action(key, true, false, true), None, "{key:?}");
        }

        assert_eq!(crate::key_action(K::Num1, false, false), None);
        assert_eq!(crate::grid_key_action(K::Num1, false, false, false), None);
    }

    #[test]
    fn applying_rating_keys_preserves_and_toggles_the_other_value() {
        let current = Rating {
            stars: Some(3),
            label: Some("Red".to_owned()),
        };
        assert_eq!(
            apply(&current, RatingKey::Stars(0)),
            Rating {
                stars: None,
                label: Some("Red".to_owned())
            }
        );
        assert_eq!(
            apply(&current, RatingKey::Stars(5)),
            Rating {
                stars: Some(5),
                label: Some("Red".to_owned())
            }
        );
        assert_eq!(
            apply(&current, RatingKey::Label("Red")),
            Rating {
                stars: Some(3),
                label: None
            }
        );
        assert_eq!(
            apply(&current, RatingKey::Label("Blue")),
            Rating {
                stars: Some(3),
                label: Some("Blue".to_owned())
            }
        );
        assert_eq!(
            apply(&current, RatingKey::ClearLabel),
            Rating {
                stars: Some(3),
                label: None
            }
        );
        assert_eq!(
            apply(&current, RatingKey::Reject),
            Rating {
                stars: Some(-1),
                label: Some("Red".to_owned())
            }
        );
        assert_eq!(
            apply(
                &Rating {
                    stars: Some(-1),
                    label: None
                },
                RatingKey::Reject
            ),
            Rating::default()
        );
    }

    #[test]
    fn modifiers_limit_the_rating_keys() {
        for key in [K::Num6, K::Num7, K::Num8, K::Num9, K::X] {
            assert_eq!(
                rating_key_action(key, false, false, true),
                None,
                "Alt+{key:?}"
            );
            assert_eq!(
                rating_key_action(key, true, false, false),
                None,
                "Ctrl+{key:?}"
            );
        }
        for key in [K::Num0, K::Num5, K::X] {
            assert_eq!(
                rating_key_action(key, true, true, false),
                None,
                "Ctrl+Shift+{key:?}"
            );
            assert_eq!(
                rating_key_action(key, false, true, true),
                None,
                "Alt+Shift+{key:?}"
            );
        }
        for (ctrl, alt) in [(false, false), (true, false), (false, true)] {
            assert_eq!(rating_key_action(K::Q, ctrl, false, alt), None);
            assert_eq!(rating_key_action(K::Enter, ctrl, false, alt), None);
        }
    }

    #[test]
    fn digits_and_x_keep_no_meaning_in_the_loupe_and_grid_key_maps() {
        for key in DIGITS.into_iter().chain([K::X]) {
            assert_eq!(crate::key_action(key, false, false), None, "{key:?}");
            assert_eq!(
                crate::grid_key_action(key, false, false, false),
                None,
                "{key:?}"
            );
            assert_eq!(crate::loupe_key_action(key, false, false), None, "{key:?}");
        }
    }

    #[test]
    fn zero_clears_a_reject_and_stars_replace_it() {
        let rejected = rating(Some(-1), Some("Green"));
        assert_eq!(
            apply(&rejected, RatingKey::Stars(0)),
            rating(None, Some("Green"))
        );
        assert_eq!(
            apply(&rejected, RatingKey::Stars(4)),
            rating(Some(4), Some("Green"))
        );
        assert_eq!(
            apply(&Rating::default(), RatingKey::Stars(0)),
            Rating::default()
        );
    }

    #[test]
    fn labels_toggle_on_an_image_without_a_label_or_with_stars_only() {
        let starred = rating(Some(2), None);
        let labelled = apply(&starred, RatingKey::Label("Purple"));
        assert_eq!(labelled, rating(Some(2), Some("Purple")));
        assert_eq!(apply(&labelled, RatingKey::Label("Purple")), starred);
        assert_eq!(apply(&starred, RatingKey::ClearLabel), starred);
    }

    #[derive(Clone, Copy)]
    enum WriteResponse {
        Accept,
        QueueFull,
        Stopped,
    }

    struct FakeWriter {
        responses: VecDeque<WriteResponse>,
        next_id: RequestId,
        requests: Vec<(RequestId, PathBuf, RatingChange)>,
    }

    impl Default for FakeWriter {
        fn default() -> Self {
            Self {
                responses: VecDeque::new(),
                next_id: 1,
                requests: Vec::new(),
            }
        }
    }

    impl FakeWriter {
        fn with_responses(responses: impl IntoIterator<Item = WriteResponse>) -> Self {
            Self {
                responses: responses.into_iter().collect(),
                next_id: 1,
                requests: Vec::new(),
            }
        }
    }

    impl RatingWriter for FakeWriter {
        fn write_rating(
            &mut self,
            path: PathBuf,
            change: RatingChange,
        ) -> Result<RequestId, SubmitError> {
            match self.responses.pop_front().unwrap_or(WriteResponse::Accept) {
                WriteResponse::Accept => {
                    let id = self.next_id;
                    self.next_id += 1;
                    self.requests.push((id, path, change));
                    Ok(id)
                }
                WriteResponse::QueueFull => Err(SubmitError::QueueFull),
                WriteResponse::Stopped => Err(SubmitError::Stopped),
            }
        }
    }

    fn image(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    fn loaded_rating(stars: i8) -> Rating {
        Rating {
            stars: Some(stars),
            label: None,
        }
    }

    fn read_rating(store: &mut RatingStore, path: &Path, id: RequestId, stars: i8) {
        let ratings = [(path.to_path_buf(), loaded_rating(stars))].into();
        store.read(id, &ratings, &[path.to_path_buf()]);
    }

    #[test]
    fn set_shows_the_rating_immediately() {
        let path = image("rawstride-rating-immediate.ARW");
        let mut store = RatingStore::default();

        assert_eq!(store.set(&path, RatingKey::Stars(3)), Ok(()));

        assert_eq!(store.shown(&path).and_then(|rating| rating.stars), Some(3));
        assert_eq!(store.pending(), 1);
    }

    #[test]
    fn unsupported_rating_is_refused_without_queueing() {
        let mut store = RatingStore::default();

        assert_eq!(
            store.set(Path::new("notes.txt"), RatingKey::Stars(3)),
            Err(RatingRefused::Unsupported)
        );
        assert_eq!(store.pending(), 0);
        assert!(store.pending_paths().is_empty());
    }

    #[test]
    fn queued_key_updates_coalesce_and_keep_the_latest_value() {
        let path = image("rawstride-rating-coalesced.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();
        for stars in 1..=5 {
            assert_eq!(store.set(&path, RatingKey::Stars(stars)), Ok(()));
        }

        assert_eq!(store.pending(), 1);
        store.pump(&mut writer);
        assert_eq!(writer.requests.len(), 1);
        assert_eq!(writer.requests[0].2, RatingChange::of_stars(Some(5)));
        assert_eq!(store.shown(&path), Some(&loaded_rating(5)));
    }

    #[test]
    fn writes_keep_key_order_across_paths() {
        let first = image("rawstride-rating-order-1.ARW");
        let second = image("rawstride-rating-order-2.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();
        assert_eq!(store.set(&first, RatingKey::Stars(1)), Ok(()));
        assert_eq!(store.set(&second, RatingKey::Stars(2)), Ok(()));

        store.pump(&mut writer);

        assert_eq!(writer.requests.len(), 2);
        assert_eq!(writer.requests[0].1, first);
        assert_eq!(writer.requests[1].1, second);
    }

    #[test]
    fn queue_full_leaves_the_rest_for_the_next_pump() {
        let first = image("rawstride-rating-full-1.ARW");
        let second = image("rawstride-rating-full-2.ARW");
        let mut store = RatingStore::default();
        let mut writer =
            FakeWriter::with_responses([WriteResponse::Accept, WriteResponse::QueueFull]);
        assert_eq!(store.set(&first, RatingKey::Stars(1)), Ok(()));
        assert_eq!(store.set(&second, RatingKey::Stars(2)), Ok(()));

        assert!(store.pump(&mut writer).is_empty());
        assert_eq!(writer.requests.len(), 1);
        assert_eq!(store.pending(), 2);
        assert!(store.pump(&mut writer).is_empty());
        assert_eq!(writer.requests.len(), 2);
        assert_eq!(writer.requests[1].1, second);
        assert_eq!(store.pending(), 2);
    }

    #[test]
    fn stopped_write_rolls_back_and_reports_the_error() {
        let path = image("rawstride-rating-stopped.ARW");
        let mut store = RatingStore::default();
        read_rating(&mut store, &path, 1, 2);
        assert_eq!(store.set(&path, RatingKey::Stars(4)), Ok(()));
        let mut writer = FakeWriter::with_responses([WriteResponse::Stopped]);

        let failures = store.pump(&mut writer);

        assert_eq!(store.shown(&path), Some(&loaded_rating(2)));
        assert_eq!(store.pending(), 0);
        assert_eq!(
            failures,
            [
                "Could not save the rating for rawstride-rating-stopped.ARW: metadata writing has stopped"
            ]
        );
    }

    #[test]
    fn failed_write_keeps_a_newer_queued_value() {
        let path = image("rawstride-rating-newer.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();
        read_rating(&mut store, &path, 1, 1);
        assert_eq!(store.set(&path, RatingKey::Stars(2)), Ok(()));
        store.pump(&mut writer);
        assert_eq!(store.set(&path, RatingKey::Stars(3)), Ok(()));
        let id = writer.requests[0].0;

        assert_eq!(
            store.written(id, &path, Err("write failed".to_owned())),
            Some(
                "Could not save the rating for rawstride-rating-newer.ARW: write failed".to_owned()
            )
        );
        assert_eq!(store.shown(&path), Some(&loaded_rating(3)));
    }

    #[test]
    fn failed_write_keeps_a_newer_sent_value() {
        let path = image("rawstride-rating-newer-sent.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();
        read_rating(&mut store, &path, 1, 1);
        assert_eq!(store.set(&path, RatingKey::Stars(2)), Ok(()));
        store.pump(&mut writer);
        assert_eq!(store.set(&path, RatingKey::Stars(3)), Ok(()));
        store.pump(&mut writer);
        let first_id = writer.requests[0].0;

        assert!(
            store
                .written(first_id, &path, Err("write failed".to_owned()))
                .is_some()
        );
        assert_eq!(store.shown(&path), Some(&loaded_rating(3)));
    }

    #[test]
    fn successful_write_becomes_confirmed_for_a_later_rollback() {
        let path = image("rawstride-rating-confirmed.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();
        read_rating(&mut store, &path, 1, 1);
        assert_eq!(store.set(&path, RatingKey::Stars(2)), Ok(()));
        store.pump(&mut writer);
        let first_id = writer.requests[0].0;
        assert_eq!(store.written(first_id, &path, Ok(())), None);

        assert_eq!(store.set(&path, RatingKey::Stars(3)), Ok(()));
        store.pump(&mut writer);
        let second_id = writer.requests[1].0;
        assert!(
            store
                .written(second_id, &path, Err("write failed".to_owned()))
                .is_some()
        );

        assert_eq!(store.shown(&path), Some(&loaded_rating(2)));
    }

    #[test]
    fn failed_write_without_a_newer_value_rolls_back_to_confirmed() {
        let path = image("rawstride-rating-rollback.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();
        read_rating(&mut store, &path, 1, 2);
        assert_eq!(store.set(&path, RatingKey::Stars(4)), Ok(()));
        store.pump(&mut writer);
        let id = writer.requests[0].0;

        assert!(
            store
                .written(id, &path, Err("write failed".to_owned()))
                .is_some()
        );
        assert_eq!(store.shown(&path), Some(&loaded_rating(2)));
    }

    #[test]
    fn read_updates_shown_only_when_its_id_is_newer_than_sent_writes() {
        let path = image("rawstride-rating-read-order.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter {
            next_id: 5,
            ..FakeWriter::default()
        };
        read_rating(&mut store, &path, 1, 1);
        assert_eq!(store.set(&path, RatingKey::Stars(2)), Ok(()));
        store.pump(&mut writer);

        read_rating(&mut store, &path, 4, 4);
        assert_eq!(store.shown(&path), Some(&loaded_rating(2)));
        read_rating(&mut store, &path, 6, 5);
        assert_eq!(store.shown(&path), Some(&loaded_rating(5)));
    }

    #[test]
    fn read_does_not_change_a_path_with_a_queued_write() {
        let path = image("rawstride-rating-read-queued.ARW");
        let mut store = RatingStore::default();
        read_rating(&mut store, &path, 1, 1);
        assert_eq!(store.set(&path, RatingKey::Stars(2)), Ok(()));

        read_rating(&mut store, &path, 3, 4);

        assert_eq!(store.shown(&path), Some(&loaded_rating(2)));
    }

    #[test]
    fn prune_keeps_entries_with_pending_writes() {
        let sent = image("rawstride-rating-prune-sent.ARW");
        let queued = image("rawstride-rating-prune-queued.ARW");
        let unused = image("rawstride-rating-prune-unused.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();
        assert_eq!(store.set(&sent, RatingKey::Stars(2)), Ok(()));
        store.pump(&mut writer);
        assert_eq!(store.set(&queued, RatingKey::Stars(4)), Ok(()));
        read_rating(&mut store, &unused, 1, 3);

        store.prune(|_| false);

        assert!(store.contains(&sent));
        assert!(store.contains(&queued));
        assert!(!store.contains(&unused));
    }

    /// Loads the given ratings as a folder read, so they are both confirmed and shown.
    fn read_ratings(store: &mut RatingStore, values: &[(&Path, Rating)]) {
        read_ratings_as(store, 1, values);
    }

    /// `read_ratings` with the number `id`.
    fn read_ratings_as(store: &mut RatingStore, id: RequestId, values: &[(&Path, Rating)]) {
        let ratings = values
            .iter()
            .map(|(path, rating)| (path.to_path_buf(), rating.clone()))
            .collect();
        let paths: Vec<PathBuf> = values.iter().map(|(path, _)| path.to_path_buf()).collect();
        store.read(id, &ratings, &paths);
    }

    fn shown(store: &RatingStore, path: &Path) -> Rating {
        store.shown(path).cloned().unwrap_or_default()
    }

    #[test]
    fn batch_label_on_a_mix_sets_it_on_all_and_keeps_the_stars() {
        let a = image("rawstride-batch-label-mix-a.ARW");
        let b = image("rawstride-batch-label-mix-b.ARW");
        let c = image("rawstride-batch-label-mix-c.DNG");
        let mut store = RatingStore::default();
        read_ratings(
            &mut store,
            &[
                (&a, rating(Some(3), None)),
                (&b, rating(None, Some("Yellow"))),
                (&c, rating(Some(-1), Some("Red"))),
            ],
        );

        assert_eq!(
            store.set_many(
                &[a.clone(), b.clone(), c.clone()],
                RatingKey::Label("Yellow")
            ),
            Ok(3)
        );

        assert_eq!(shown(&store, &a), rating(Some(3), Some("Yellow")));
        assert_eq!(shown(&store, &b), rating(None, Some("Yellow")));
        assert_eq!(shown(&store, &c), rating(Some(-1), Some("Yellow")));
        assert_eq!(store.pending(), 3);
    }

    #[test]
    fn batch_label_on_all_that_have_it_clears_it_on_all() {
        let a = image("rawstride-batch-label-all-a.ARW");
        let b = image("rawstride-batch-label-all-b.ARW");
        let mut store = RatingStore::default();
        read_ratings(
            &mut store,
            &[
                (&a, rating(Some(2), Some("Yellow"))),
                (&b, rating(None, Some("Yellow"))),
            ],
        );

        assert_eq!(
            store.set_many(&[a.clone(), b.clone()], RatingKey::Label("Yellow")),
            Ok(2)
        );

        assert_eq!(shown(&store, &a), rating(Some(2), None));
        assert_eq!(shown(&store, &b), rating(None, None));
    }

    #[test]
    fn batch_reject_on_a_mix_rejects_all_and_keeps_the_labels() {
        let a = image("rawstride-batch-reject-mix-a.ARW");
        let b = image("rawstride-batch-reject-mix-b.ARW");
        let c = image("rawstride-batch-reject-mix-c.ARW");
        let mut store = RatingStore::default();
        read_ratings(
            &mut store,
            &[
                (&a, rating(Some(3), Some("Red"))),
                (&b, rating(Some(-1), None)),
                (&c, rating(None, Some("Blue"))),
            ],
        );

        assert_eq!(
            store.set_many(&[a.clone(), b.clone(), c.clone()], RatingKey::Reject),
            Ok(3)
        );

        assert_eq!(shown(&store, &a), rating(Some(-1), Some("Red")));
        assert_eq!(shown(&store, &b), rating(Some(-1), None));
        assert_eq!(shown(&store, &c), rating(Some(-1), Some("Blue")));
    }

    #[test]
    fn batch_reject_on_all_rejected_clears_the_stars_and_keeps_the_labels() {
        let a = image("rawstride-batch-reject-all-a.ARW");
        let b = image("rawstride-batch-reject-all-b.ARW");
        let mut store = RatingStore::default();
        read_ratings(
            &mut store,
            &[
                (&a, rating(Some(-1), Some("Green"))),
                (&b, rating(Some(-1), None)),
            ],
        );

        assert_eq!(
            store.set_many(&[a.clone(), b.clone()], RatingKey::Reject),
            Ok(2)
        );

        assert_eq!(shown(&store, &a), rating(None, Some("Green")));
        assert_eq!(shown(&store, &b), rating(None, None));
    }

    #[test]
    fn batch_stars_and_clear_label_work_as_apply_on_each_image() {
        let a = image("rawstride-batch-stars-a.ARW");
        let b = image("rawstride-batch-stars-b.ARW");
        let mut store = RatingStore::default();
        read_ratings(
            &mut store,
            &[
                (&a, rating(Some(-1), Some("Red"))),
                (&b, rating(None, None)),
            ],
        );
        let paths = [a.clone(), b.clone()];

        assert_eq!(store.set_many(&paths, RatingKey::Stars(3)), Ok(2));
        assert_eq!(shown(&store, &a), rating(Some(3), Some("Red")));
        assert_eq!(shown(&store, &b), rating(Some(3), None));

        assert_eq!(store.set_many(&paths, RatingKey::ClearLabel), Ok(2));
        assert_eq!(shown(&store, &a), rating(Some(3), None));
        assert_eq!(shown(&store, &b), rating(Some(3), None));

        assert_eq!(store.set_many(&paths, RatingKey::Stars(0)), Ok(2));
        assert_eq!(shown(&store, &a), rating(None, None));
        assert_eq!(shown(&store, &b), rating(None, None));
    }

    #[test]
    fn batch_skips_files_that_cannot_carry_ratings() {
        let a = image("rawstride-batch-skip-a.ARW");
        let png = image("x.png");
        let b = image("rawstride-batch-skip-b.DNG");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();

        assert_eq!(
            store.set_many(&[a.clone(), png.clone(), b.clone()], RatingKey::Stars(2)),
            Ok(2)
        );
        store.pump(&mut writer);

        let written: Vec<&PathBuf> = writer.requests.iter().map(|(_, path, _)| path).collect();
        assert_eq!(written, [&a, &b]);
        assert!(!store.contains(&png));
    }

    #[test]
    fn batch_of_only_unsupported_files_is_refused_and_nothing_is_queued() {
        let mut store = RatingStore::default();

        assert_eq!(
            store.set_many(
                &[image("x.png"), PathBuf::from("notes.txt")],
                RatingKey::Label("Red")
            ),
            Err(RatingRefused::Unsupported)
        );
        assert_eq!(
            store.set_many(&[], RatingKey::Stars(1)),
            Err(RatingRefused::Unsupported)
        );

        assert_eq!(store.pending(), 0);
        assert!(store.pending_paths().is_empty());
        assert!(!store.contains(&image("x.png")));
    }

    #[test]
    fn batch_writes_follow_the_order_of_the_paths() {
        let a = image("rawstride-batch-order-a.ARW");
        let b = image("rawstride-batch-order-b.ARW");
        let c = image("rawstride-batch-order-c.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();

        assert_eq!(
            store.set_many(&[c.clone(), a.clone(), b.clone()], RatingKey::Stars(4)),
            Ok(3)
        );
        store.pump(&mut writer);

        let written: Vec<&PathBuf> = writer.requests.iter().map(|(_, path, _)| path).collect();
        assert_eq!(written, [&c, &a, &b]);
    }

    #[test]
    fn two_batches_before_a_pump_coalesce_per_path() {
        let a = image("rawstride-batch-coalesce-a.ARW");
        let b = image("rawstride-batch-coalesce-b.ARW");
        let c = image("rawstride-batch-coalesce-c.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();

        assert_eq!(
            store.set_many(&[a.clone(), b.clone()], RatingKey::Stars(2)),
            Ok(2)
        );
        assert_eq!(
            store.set_many(&[b.clone(), c.clone()], RatingKey::Label("Red")),
            Ok(2)
        );
        assert_eq!(store.pending(), 3);
        store.pump(&mut writer);

        let requests: Vec<(PathBuf, RatingChange)> = writer
            .requests
            .iter()
            .map(|(_, path, change)| (path.clone(), change.clone()))
            .collect();
        assert_eq!(
            requests,
            [
                (a, RatingChange::of_stars(Some(2))),
                (b, RatingChange::of_both(rating(Some(2), Some("Red")))),
                (c, RatingChange::of_label(Some("Red".to_owned()))),
            ]
        );
    }

    #[test]
    fn one_failed_image_of_a_batch_rolls_back_only_that_image() {
        let a = image("rawstride-batch-rollback-a.ARW");
        let b = image("rawstride-batch-rollback-b.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();
        read_ratings(
            &mut store,
            &[(&a, loaded_rating(1)), (&b, loaded_rating(1))],
        );
        assert_eq!(
            store.set_many(&[a.clone(), b.clone()], RatingKey::Stars(4)),
            Ok(2)
        );
        store.pump(&mut writer);
        let (id_a, id_b) = (writer.requests[0].0, writer.requests[1].0);

        assert!(
            store
                .written(id_a, &a, Err("write failed".to_owned()))
                .is_some()
        );
        assert_eq!(store.written(id_b, &b, Ok(())), None);

        assert_eq!(store.shown(&a), Some(&loaded_rating(1)));
        assert_eq!(store.shown(&b), Some(&loaded_rating(4)));
        assert_eq!(store.pending(), 0);
    }

    #[test]
    fn batch_with_one_path_equals_set_for_every_key() {
        let path = image("rawstride-batch-single.ARW");
        let mut keys: Vec<RatingKey> = (0..=5).map(RatingKey::Stars).collect();
        keys.extend(
            rawstride_metadata::LABELS
                .iter()
                .copied()
                .map(RatingKey::Label),
        );
        keys.extend([RatingKey::ClearLabel, RatingKey::Reject]);
        let starts = [
            Rating::default(),
            rating(Some(3), None),
            rating(Some(-1), Some("Red")),
            rating(None, Some("Yellow")),
            rating(Some(5), Some("Purple")),
            rating(Some(-1), None),
        ];

        for start in &starts {
            for key in &keys {
                let mut single = RatingStore::default();
                let mut batch = RatingStore::default();
                read_ratings(&mut single, &[(&path, start.clone())]);
                read_ratings(&mut batch, &[(&path, start.clone())]);

                assert_eq!(single.set(&path, *key), Ok(()));
                assert_eq!(batch.set_many(std::slice::from_ref(&path), *key), Ok(1));
                assert_eq!(batch.shown(&path), single.shown(&path), "{start:?} {key:?}");

                let mut single_writer = FakeWriter::default();
                let mut batch_writer = FakeWriter::default();
                single.pump(&mut single_writer);
                batch.pump(&mut batch_writer);
                assert_eq!(
                    batch_writer.requests, single_writer.requests,
                    "{start:?} {key:?}"
                );
            }
        }
    }

    #[test]
    fn failure_text_for_zero_one_and_three_failures_and_reset_by_the_next_key() {
        let a = image("rawstride-batch-failure-a.ARW");
        let b = image("rawstride-batch-failure-b.ARW");
        let c = image("rawstride-batch-failure-c.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();
        assert_eq!(
            store.set_many(&[a.clone(), b.clone(), c.clone()], RatingKey::Stars(2)),
            Ok(3)
        );
        store.pump(&mut writer);
        let ids: Vec<RequestId> = writer.requests.iter().map(|(id, _, _)| *id).collect();

        assert_eq!(store.failure_text(), None);

        assert_eq!(
            store.written(ids[0], &a, Err("fel A".to_owned())),
            Some("Could not save the rating for rawstride-batch-failure-a.ARW: fel A".to_owned())
        );
        assert_eq!(
            store.failure_text().as_deref(),
            Some("Could not save the rating for rawstride-batch-failure-a.ARW: fel A")
        );

        // The per-write messages are unchanged; only `failure_text` sums them up.
        assert_eq!(
            store.written(ids[1], &b, Err("fel B".to_owned())),
            Some("Could not save the rating for rawstride-batch-failure-b.ARW: fel B".to_owned())
        );
        assert_eq!(
            store.written(ids[2], &c, Err("fel C".to_owned())),
            Some("Could not save the rating for rawstride-batch-failure-c.ARW: fel C".to_owned())
        );
        assert_eq!(
            store.failure_text().as_deref(),
            Some(
                "Could not save the rating for 3 images. Last: rawstride-batch-failure-c.ARW: fel C"
            )
        );

        // A refused key changes nothing, the failures included.
        assert_eq!(
            store.set_many(&[image("x.png")], RatingKey::Stars(1)),
            Err(RatingRefused::Unsupported)
        );
        assert!(store.failure_text().is_some());

        assert_eq!(store.set(&a, RatingKey::Stars(1)), Ok(()));
        assert_eq!(store.failure_text(), None);

        // `set_many` resets the count as well; a stopped worker counts as a failure.
        let mut stopped = FakeWriter::with_responses([WriteResponse::Stopped]);
        assert_eq!(store.pump(&mut stopped).len(), 1);
        assert!(store.failure_text().is_some());
        assert_eq!(
            store.set_many(std::slice::from_ref(&b), RatingKey::Stars(5)),
            Ok(1)
        );
        assert_eq!(store.failure_text(), None);
    }

    #[test]
    fn is_queued_until_the_write_is_pumped() {
        let path = image("rawstride-rating-is-queued.ARW");
        let other = image("rawstride-rating-is-queued-other.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::with_responses([WriteResponse::QueueFull]);
        assert!(!store.is_queued(&path));

        assert_eq!(store.set(&path, RatingKey::Stars(2)), Ok(()));
        assert!(store.is_queued(&path));
        assert!(!store.is_queued(&other));

        // A full worker queue keeps it queued; the next pump sends it.
        assert!(store.pump(&mut writer).is_empty());
        assert!(store.is_queued(&path));
        assert!(store.pump(&mut writer).is_empty());
        assert!(!store.is_queued(&path));
        assert_eq!(store.pending(), 1, "sent, waiting for its answer");
    }

    #[test]
    fn pending_ratings_keep_the_first_request_order_and_all_outstanding_writes() {
        let a = std::env::temp_dir().join("a.ARW");
        let b = std::env::temp_dir().join("b.ARW");
        let c = std::env::temp_dir().join("c.ARW");
        let mut writer = FakeWriter::default();
        let mut store = RatingStore::default();
        store.set(&a, RatingKey::Stars(1)).unwrap();
        store.set(&b, RatingKey::Stars(2)).unwrap();
        assert!(store.pump(&mut writer).is_empty());
        store.set(&a, RatingKey::Stars(3)).unwrap();
        assert!(store.pump(&mut writer).is_empty());
        store.set(&c, RatingKey::Stars(4)).unwrap();
        assert_eq!(store.pending_paths(), [a.clone(), b.clone(), c.clone()]);
        assert!(!store.is_pending(&a.with_extension("arw")));
        assert!(store.written(1, &a, Ok(())).is_none());
        assert_eq!(store.pending_paths(), [b.clone(), a.clone(), c.clone()]);
        assert!(store.is_pending(&a));
        store.prune(|_| false);
        assert!(store.contains(&a));
        assert!(store.written(3, &a, Ok(())).is_none());
        assert!(!store.is_pending(&a));
        store.prune(|_| false);
        assert!(!store.contains(&a));
        assert_eq!(store.pending_paths(), [b, c]);
    }

    #[test]
    fn is_pending_until_the_write_has_its_answer() {
        let path = image("rawstride-rating-is-pending.ARW");
        let other = image("rawstride-rating-is-pending-other.ARW");
        for result in [Ok(()), Err("disk full".to_owned())] {
            let mut store = RatingStore::default();
            let mut writer = FakeWriter::default();
            assert!(!store.is_pending(&path));

            assert_eq!(store.set(&path, RatingKey::Reject), Ok(()));
            assert!(store.is_pending(&path), "queued");
            assert!(!store.is_pending(&other));
            assert!(store.pump(&mut writer).is_empty());
            assert!(!store.is_queued(&path));
            assert!(store.is_pending(&path), "sent, waiting for its answer");

            let failed = result.is_err();
            let (id, written_path, _) = writer.requests[0].clone();
            assert_eq!(store.written(id, &written_path, result).is_some(), failed);
            assert!(!store.is_pending(&path), "answered, failed: {failed}");
        }
    }

    #[test]
    fn current_rating_is_the_shown_then_the_confirmed_then_the_default() {
        let unread = image("rawstride-rating-current-unread.ARW");
        let path = image("rawstride-rating-current.ARW");
        let mut store = RatingStore::default();
        assert_eq!(store.current_rating(&unread), Rating::default());

        read_rating(&mut store, &path, 1, 2);
        assert_eq!(store.current_rating(&path), loaded_rating(2));
        assert_eq!(store.set(&path, RatingKey::Reject), Ok(()));
        assert_eq!(store.current_rating(&path), loaded_rating(-1));
    }

    #[test]
    fn restore_shows_and_queues_the_exact_stars_and_keeps_a_new_label() {
        let path = image("rawstride-rating-restore.ARW");
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();
        read_rating(&mut store, &path, 1, 4);
        assert_eq!(store.set(&path, RatingKey::Reject), Ok(()));
        store.pump(&mut writer);
        assert_eq!(store.set(&path, RatingKey::Label("Green")), Ok(()));
        store.pump(&mut writer);

        assert_eq!(store.restore(&path, Some(4)), Ok(()));
        assert_eq!(store.shown(&path), Some(&rating(Some(4), Some("Green"))));
        assert!(store.is_queued(&path));
        store.pump(&mut writer);
        assert_eq!(writer.requests.len(), 3);
        assert_eq!(writer.requests[2].1, path);
        assert_eq!(writer.requests[2].2, RatingChange::of_stars(Some(4)));

        // No stars before the X: they are removed.
        assert_eq!(store.restore(&path, None), Ok(()));
        assert_eq!(store.shown(&path), Some(&rating(None, Some("Green"))));
        store.pump(&mut writer);
        assert_eq!(writer.requests[3].2, RatingChange::of_stars(None));

        // The same checks of the path as `set`.
        assert_eq!(
            store.restore(Path::new("notes.txt"), None),
            Err(RatingRefused::Unsupported)
        );
    }

    /// The `app.js` case: five marked images, one of them unsupported.
    #[test]
    fn yellow_on_five_marked_images_sets_then_clears_it_on_the_four_ratable_ones() {
        let paths = [
            image("rawstride-batch-app-1.ARW"),
            image("rawstride-batch-app-2.RW2"),
            image("rawstride-batch-app-3.png"),
            image("rawstride-batch-app-4.DNG"),
            image("rawstride-batch-app-5.JPG"),
        ];
        let ratable: Vec<&PathBuf> = paths
            .iter()
            .filter(|path| path.extension().is_some_and(|ext| ext != "png"))
            .collect();
        let mut store = RatingStore::default();
        let mut writer = FakeWriter::default();

        assert_eq!(store.set_many(&paths, RatingKey::Label("Yellow")), Ok(4));
        store.pump(&mut writer);
        assert_eq!(writer.requests.len(), 4);
        for ((id, path, written), expected) in writer.requests.clone().into_iter().zip(&ratable) {
            assert_eq!(&&path, expected);
            assert_eq!(written, RatingChange::of_label(Some("Yellow".to_owned())));
            assert_eq!(store.written(id, &path, Ok(())), None);
        }

        assert_eq!(store.set_many(&paths, RatingKey::Label("Yellow")), Ok(4));
        store.pump(&mut writer);
        assert_eq!(writer.requests.len(), 8);
        for ((_, path, written), expected) in writer.requests[4..].iter().zip(&ratable) {
            assert_eq!(&path, expected);
            assert_eq!(written, &RatingChange::of_label(None));
        }
    }

    /// What a batch of rating writes leaves (T268): each image's shown and confirmed rating, the
    /// writes pending, the failure count, the failure messages sorted, and the name of the last
    /// failure.
    type RatingBatchResult = (
        Vec<(Option<Rating>, Option<Rating>)>,
        usize,
        usize,
        Vec<String>,
        Option<String>,
    );

    /// A batch of one rating on three different images (one write succeeds, two fail), its
    /// answers given in `order` (indexes of the images).
    fn rating_batch_answered_in(order: [usize; 3]) -> RatingBatchResult {
        let paths = [
            image("rawstride-rating-order-a.ARW"),
            image("rawstride-rating-order-b.jpg"),
            image("rawstride-rating-order-c.DNG"),
        ];
        let mut store = RatingStore::default();
        let confirmed = [(paths[1].clone(), rating(Some(1), None))].into();
        store.read(0, &confirmed, &paths);
        let mut writer = FakeWriter::default();
        assert_eq!(store.set_many(&paths, RatingKey::Stars(4)), Ok(3));
        assert!(store.pump(&mut writer).is_empty());
        assert_eq!(writer.requests.len(), 3);
        let results = [Ok(()), Err("fel B".to_owned()), Err("fel C".to_owned())];

        let mut messages: Vec<String> = order
            .iter()
            .filter_map(|&index| {
                let (id, path, _) = &writer.requests[index];
                store.written(*id, path, results[index].clone())
            })
            .collect();

        messages.sort();
        let values = paths
            .iter()
            .map(|path| {
                let entry = &store.entries[path];
                (entry.shown.clone(), entry.confirmed.clone())
            })
            .collect();
        let last = store.last_failure.as_ref().map(|last| last.name.clone());
        (values, store.pending(), store.failure_count, messages, last)
    }

    /// ADR 0007 §9.6 point 2 (T268): with several write processes the metadata worker may answer
    /// a batch's writes of different images in another order than they were sent; the store ends
    /// the same, the failure messages and the last failure compared without regard to order.
    #[test]
    fn a_batchs_rating_answers_in_reverse_order_give_the_same_result() {
        let (values, pending, failures, messages, last) = rating_batch_answered_in([0, 1, 2]);
        let (reverse_values, reverse_pending, reverse_failures, reverse_messages, reverse_last) =
            rating_batch_answered_in([2, 1, 0]);

        assert_eq!(values, reverse_values);
        assert_eq!(
            values,
            [
                (Some(rating(Some(4), None)), Some(rating(Some(4), None))),
                (Some(rating(Some(1), None)), Some(rating(Some(1), None))),
                (None, None),
            ]
        );
        assert_eq!((pending, failures), (0, 2));
        assert_eq!((reverse_pending, reverse_failures), (0, 2));
        assert_eq!(messages, reverse_messages);
        let failed = [
            Some("rawstride-rating-order-b.jpg".to_owned()),
            Some("rawstride-rating-order-c.DNG".to_owned()),
        ];
        assert!(failed.contains(&last), "{last:?}");
        assert!(failed.contains(&reverse_last), "{reverse_last:?}");
    }

    #[test]
    fn a_new_value_for_a_queued_write_takes_its_place_in_the_queue() {
        let [a, b, c, d] = ["a", "b", "c", "d"].map(|name| image(&format!("queue-{name}.ARW")));
        let mut store = RatingStore::default();
        for path in [&a, &b, &c] {
            assert_eq!(store.set(path, RatingKey::Stars(1)), Ok(()));
        }
        // a is taken, so the places of the others have moved.
        let mut writer =
            FakeWriter::with_responses([WriteResponse::Accept, WriteResponse::QueueFull]);
        store.pump(&mut writer);

        for path in [&d, &c, &a, &b] {
            assert_eq!(store.set(path, RatingKey::Stars(2)), Ok(()));
        }

        store.pump(&mut writer);
        let written: Vec<_> = writer
            .requests
            .into_iter()
            .map(|(_, path, change)| (path, change.stars))
            .collect();
        assert_eq!(
            written,
            [
                (a.clone(), Some(Some(1))),
                (b, Some(Some(2))),
                (c, Some(Some(2))),
                (d, Some(Some(2))),
                (a, Some(Some(2)))
            ]
        );
    }

    fn stars(stars: Option<i8>) -> RatingChange {
        RatingChange {
            stars: Some(stars),
            label: None,
        }
    }

    fn label(label: Option<&str>) -> RatingChange {
        RatingChange {
            stars: None,
            label: Some(label.map(str::to_owned)),
        }
    }

    fn both(new_stars: Option<i8>, new_label: Option<&str>) -> RatingChange {
        RatingChange {
            stars: Some(new_stars),
            label: Some(new_label.map(str::to_owned)),
        }
    }

    /// A store where `path` is read with `value`, by the read 0 that is before every write.
    fn store_with(path: &Path, value: Rating) -> RatingStore {
        let mut store = RatingStore::default();
        store.read(
            0,
            &[(path.to_path_buf(), value)].into(),
            &[path.to_path_buf()],
        );
        store
    }

    /// Sets `keys` on `path`, each sent before the next.
    fn send_each(
        store: &mut RatingStore,
        writer: &mut FakeWriter,
        path: &Path,
        keys: &[RatingKey],
    ) {
        for key in keys {
            assert_eq!(store.set(path, *key), Ok(()));
            assert!(store.pump(writer).is_empty());
        }
    }

    /// ADR 0032 Q-E34: what the writer gets for each key, for one image and for several.
    #[test]
    fn each_key_gives_the_writer_only_its_own_half() {
        let paths = ["a", "b"].map(|name| image(&format!("rawstride-own-half-{name}.ARW")));
        // Both images have this rating; also a label RawStride does not know.
        let cases = [
            (
                RatingKey::Stars(0),
                rating(Some(3), Some("Red")),
                stars(None),
            ),
            (RatingKey::Stars(1), rating(None, None), stars(Some(1))),
            (
                RatingKey::Stars(2),
                rating(None, Some("Red")),
                stars(Some(2)),
            ),
            (
                RatingKey::Stars(3),
                rating(Some(-1), Some("Red")),
                stars(Some(3)),
            ),
            (
                RatingKey::Stars(4),
                rating(Some(4), Some("Zu prüfen")),
                stars(Some(4)),
            ),
            (
                RatingKey::Stars(5),
                rating(Some(1), Some("Zu prüfen")),
                stars(Some(5)),
            ),
            (
                RatingKey::Reject,
                rating(Some(3), Some("Red")),
                stars(Some(-1)),
            ),
            (
                RatingKey::Reject,
                rating(Some(-1), Some("Red")),
                stars(None),
            ),
            (
                RatingKey::Label("Blue"),
                rating(Some(3), Some("Red")),
                label(Some("Blue")),
            ),
            (
                RatingKey::Label("Blue"),
                rating(Some(-1), None),
                label(Some("Blue")),
            ),
            (
                RatingKey::Label("Red"),
                rating(Some(3), Some("Red")),
                label(None),
            ),
            (
                RatingKey::ClearLabel,
                rating(Some(3), Some("Red")),
                label(None),
            ),
            (
                RatingKey::ClearLabel,
                rating(Some(3), Some("Zu prüfen")),
                label(None),
            ),
            (RatingKey::ClearLabel, rating(Some(-1), None), label(None)),
        ];
        for (key, before, expected) in cases {
            let case = format!("{key:?} on {before:?}");
            let mut store = store_with(&paths[0], before.clone());
            let mut writer = FakeWriter::default();
            assert_eq!(store.set(&paths[0], key), Ok(()));
            assert!(store.pump(&mut writer).is_empty());
            assert_eq!(
                writer.requests,
                [(1, paths[0].clone(), expected.clone())],
                "{case}"
            );

            let mut store = RatingStore::default();
            read_ratings(
                &mut store,
                &[(&paths[0], before.clone()), (&paths[1], before.clone())],
            );
            let mut writer = FakeWriter::default();
            assert_eq!(store.set_many(&paths, key), Ok(2));
            assert!(store.pump(&mut writer).is_empty());
            assert_eq!(
                writer.requests,
                [
                    (1, paths[0].clone(), expected.clone()),
                    (2, paths[1].clone(), expected.clone()),
                ],
                "{case}, two images"
            );
            let mut after = before;
            expected.apply_to(&mut after);
            assert_eq!(shown(&store, &paths[1]), after, "{case}");
        }
    }

    #[test]
    fn a_batch_label_or_reject_on_a_mix_gives_every_image_the_same_change() {
        let paths = ["a", "b"].map(|name| image(&format!("rawstride-own-mix-{name}.ARW")));
        for (key, expected) in [
            (RatingKey::Label("Red"), label(Some("Red"))),
            (RatingKey::Reject, stars(Some(-1))),
        ] {
            let mut store = RatingStore::default();
            read_ratings(
                &mut store,
                &[
                    (&paths[0], rating(Some(-1), Some("Red"))),
                    (&paths[1], rating(Some(2), Some("Zu prüfen"))),
                ],
            );
            let mut writer = FakeWriter::default();
            assert_eq!(store.set_many(&paths, key), Ok(2));
            assert!(store.pump(&mut writer).is_empty());
            let changes: Vec<_> = writer.requests.into_iter().map(|write| write.2).collect();
            assert_eq!(changes, [expected.clone(), expected]);
        }
    }

    #[test]
    fn two_keys_before_sending_become_one_write_with_both_changes() {
        let path = image("rawstride-two-keys.ARW");
        let other = image("rawstride-two-keys-other.ARW");
        use RatingKey::{ClearLabel, Label, Reject, Stars};
        // The image has two stars and Red.
        let cases: [(&[RatingKey], RatingChange); 8] = [
            (&[Stars(4), Label("Blue")], both(Some(4), Some("Blue"))),
            (&[Label("Blue"), Stars(4)], both(Some(4), Some("Blue"))),
            (&[Stars(0), ClearLabel], both(None, None)),
            (&[ClearLabel, Reject], both(Some(-1), None)),
            // For the same half the last one holds, also when it removes the value.
            (&[Stars(4), Stars(0)], stars(None)),
            (&[Reject, Reject], stars(None)),
            (
                &[Label("Blue"), Stars(1), Label("Blue")],
                both(Some(1), None),
            ),
            (
                &[Label("Blue"), Stars(1), Stars(5)],
                both(Some(5), Some("Blue")),
            ),
        ];
        for (keys, expected) in cases {
            let mut store = store_with(&path, rating(Some(2), Some("Red")));
            let mut writer = FakeWriter::default();
            let (first, rest) = keys.split_first().unwrap();
            assert_eq!(store.set(&path, *first), Ok(()));
            assert_eq!(store.set(&other, Stars(1)), Ok(()));
            for key in rest {
                assert_eq!(store.set(&path, *key), Ok(()));
            }
            assert_eq!(store.pending(), 2, "{keys:?}");
            assert!(store.pump(&mut writer).is_empty());
            assert_eq!(
                writer.requests,
                [
                    (1, path.clone(), expected.clone()),
                    (2, other.clone(), stars(Some(1))),
                ],
                "{keys:?}"
            );
            let mut after = rating(Some(2), Some("Red"));
            expected.apply_to(&mut after);
            assert_eq!(store.shown(&path), Some(&after), "{keys:?}");
            assert_eq!(store.written(1, &path, Ok(())), None);
            assert_eq!(store.shown(&path), Some(&after), "{keys:?}");
            assert_eq!(store.confirmed(&path), Some(&after), "{keys:?}");
            assert!(!store.is_pending(&path));
        }
    }

    #[test]
    fn a_read_after_a_key_gives_the_other_half_from_the_file() {
        let path = image("rawstride-read-after-key.ARW");
        let in_file = rating(Some(2), Some("Zu prüfen"));
        for (key, expected) in [
            (RatingKey::Stars(5), rating(Some(5), Some("Zu prüfen"))),
            (RatingKey::Reject, rating(Some(-1), Some("Zu prüfen"))),
            (RatingKey::Label("Blue"), rating(Some(2), Some("Blue"))),
            (RatingKey::ClearLabel, rating(Some(2), None)),
        ] {
            for sent in [false, true] {
                let case = format!("{key:?}, sent: {sent}");
                // Nothing is read when the key is pressed; the read was sent as number 4.
                let mut store = RatingStore::default();
                let mut writer = FakeWriter {
                    next_id: 5,
                    ..FakeWriter::default()
                };
                assert_eq!(store.set(&path, key), Ok(()));
                if sent {
                    store.pump(&mut writer);
                }
                read_ratings_as(&mut store, 4, &[(&path, in_file.clone())]);
                assert_eq!(store.shown(&path), Some(&expected), "{case}");
                assert_eq!(store.confirmed(&path), Some(&in_file), "{case}");

                store.pump(&mut writer);
                assert_eq!(store.written(5, &path, Ok(())), None);
                assert_eq!(store.shown(&path), Some(&expected), "{case}");
                assert_eq!(store.confirmed(&path), Some(&expected), "{case}");
            }
        }
    }

    #[test]
    fn a_read_sees_the_writes_sent_before_it_and_not_those_after_it() {
        let path = image("rawstride-read-between.ARW");
        let mut store = store_with(&path, rating(Some(1), Some("Red")));
        let mut writer = FakeWriter::default();
        send_each(&mut store, &mut writer, &path, &[RatingKey::Stars(3)]);
        // The read is number 2.
        writer.next_id = 3;
        send_each(&mut store, &mut writer, &path, &[RatingKey::Label("Blue")]);
        assert_eq!(store.set(&path, RatingKey::Label("Green")), Ok(()));

        read_ratings_as(&mut store, 2, &[(&path, rating(Some(4), Some("Yellow")))]);
        assert_eq!(store.shown(&path), Some(&rating(Some(4), Some("Green"))));

        // The queued label fails: the sent one is shown, then what the read found.
        let mut stopped = FakeWriter::with_responses([WriteResponse::Stopped]);
        assert_eq!(store.pump(&mut stopped).len(), 1);
        assert_eq!(store.shown(&path), Some(&rating(Some(4), Some("Blue"))));
        assert!(store.written(3, &path, Err("fel".into())).is_some());
        assert_eq!(store.shown(&path), Some(&rating(Some(4), Some("Yellow"))));
        // The failed write that the read has seen takes nothing back.
        assert!(store.written(1, &path, Err("fel".into())).is_some());
        assert_eq!(store.shown(&path), Some(&rating(Some(4), Some("Yellow"))));
    }

    #[test]
    fn a_write_confirms_or_takes_back_only_its_own_half() {
        let path = image("rawstride-own-half-answer.ARW");
        let before = rating(Some(2), Some("Red"));
        let keys = [RatingKey::Stars(4), RatingKey::Label("Blue")];
        for (first_ok, second_ok) in [(true, true), (true, false), (false, true), (false, false)] {
            let answer = |ok: bool| if ok { Ok(()) } else { Err("fel".to_owned()) };
            // The stars first, then the label first.
            for keys in [keys, [keys[1], keys[0]]] {
                let case = format!("{keys:?} {first_ok} {second_ok}");
                let mut store = store_with(&path, before.clone());
                let mut writer = FakeWriter::default();
                send_each(&mut store, &mut writer, &path, &keys);
                assert_eq!(
                    store.shown(&path),
                    Some(&rating(Some(4), Some("Blue"))),
                    "{case}"
                );

                let changes: Vec<_> = writer.requests.iter().map(|write| &write.2).collect();
                let mut confirmed = before.clone();
                if first_ok {
                    changes[0].apply_to(&mut confirmed);
                }
                let mut with_second = confirmed.clone();
                changes[1].apply_to(&mut with_second);
                assert_eq!(
                    store.written(1, &path, answer(first_ok)).is_none(),
                    first_ok
                );
                assert_eq!(store.confirmed(&path), Some(&confirmed), "{case}");
                assert_eq!(store.shown(&path), Some(&with_second), "{case}");

                if second_ok {
                    confirmed = with_second;
                }
                assert_eq!(
                    store.written(2, &path, answer(second_ok)).is_none(),
                    second_ok
                );
                assert_eq!(store.confirmed(&path), Some(&confirmed), "{case}");
                assert_eq!(store.shown(&path), Some(&confirmed), "{case}");
            }
        }
    }

    #[test]
    fn a_failed_write_does_not_take_back_a_newer_change_of_its_half() {
        let path = image("rawstride-newer-half.ARW");
        let mut store = store_with(&path, rating(Some(1), Some("Red")));
        let mut writer = FakeWriter::default();
        // The first write has both halves; the second one, not sent, new stars.
        assert_eq!(store.set(&path, RatingKey::Stars(3)), Ok(()));
        assert_eq!(store.set(&path, RatingKey::Label("Blue")), Ok(()));
        store.pump(&mut writer);
        assert_eq!(store.set(&path, RatingKey::Stars(5)), Ok(()));
        assert_eq!(store.shown(&path), Some(&rating(Some(5), Some("Blue"))));

        assert!(store.written(1, &path, Err("fel".into())).is_some());
        assert_eq!(store.shown(&path), Some(&rating(Some(5), Some("Red"))));
        store.pump(&mut writer);
        assert_eq!(writer.requests[1].2, stars(Some(5)));
        assert_eq!(store.written(2, &path, Ok(())), None);
        assert_eq!(store.confirmed(&path), Some(&rating(Some(5), Some("Red"))));
    }

    #[test]
    fn stars_and_label_in_three_writes_end_as_the_keys_say() {
        let path = image("rawstride-three-writes.ARW");
        let mut store = store_with(&path, rating(Some(-1), None));
        let mut writer = FakeWriter::default();
        let keys = [
            RatingKey::Label("Blue"),
            RatingKey::Stars(4),
            RatingKey::Label("Blue"),
        ];
        send_each(&mut store, &mut writer, &path, &keys);
        let changes: Vec<_> = writer
            .requests
            .iter()
            .map(|write| write.2.clone())
            .collect();
        assert_eq!(changes, [label(Some("Blue")), stars(Some(4)), label(None)]);
        for (id, confirmed) in [
            (1, rating(Some(-1), Some("Blue"))),
            (2, rating(Some(4), Some("Blue"))),
            (3, rating(Some(4), None)),
        ] {
            assert_eq!(store.written(id, &path, Ok(())), None);
            assert_eq!(store.confirmed(&path), Some(&confirmed));
            assert_eq!(store.shown(&path), Some(&rating(Some(4), None)));
        }
    }

    /// The read failed or has not answered: the key's own half is all that is known.
    #[test]
    fn a_key_on_an_image_that_is_not_read_shows_and_confirms_its_own_half() {
        let path = image("rawstride-never-read.ARW");
        for (key, own) in [
            (RatingKey::Stars(3), rating(Some(3), None)),
            (RatingKey::Label("Red"), rating(None, Some("Red"))),
            (RatingKey::ClearLabel, rating(None, None)),
        ] {
            for result in [Ok(()), Err("fel".to_owned())] {
                let mut store = RatingStore::default();
                let mut writer = FakeWriter::default();
                send_each(&mut store, &mut writer, &path, &[key]);
                assert_eq!(store.shown(&path), Some(&own), "{key:?}");
                assert_eq!(store.confirmed(&path), None);
                let left = result.is_ok().then_some(&own);
                store.written(1, &path, result.clone());
                assert_eq!(store.shown(&path), left, "{key:?}");
                assert_eq!(store.confirmed(&path), left, "{key:?}");
            }
        }
    }

    /// The undo of an X pressed before the read needs what the read found (ADR 0032 Q-E34).
    #[test]
    fn a_read_before_the_write_of_new_stars_tells_what_they_replace() {
        let [a, b] = ["a", "b"].map(|name| image(&format!("rawstride-found-{name}.ARW")));
        let paths = [a.clone(), b.clone()];
        let in_files = [(a.clone(), rating(Some(4), Some("Red")))].into();
        let mut store = RatingStore::default();
        let mut writer = FakeWriter {
            next_id: 5,
            ..FakeWriter::default()
        };
        assert!(!store.stars_pending(&a));
        assert_eq!(store.set(&a, RatingKey::Label("Blue")), Ok(()));
        assert!(!store.stars_pending(&a));
        store.read(3, &in_files, &paths);
        assert_eq!(store.take_stars_found(), [], "the label is no new stars");

        // Queued, then sent after the read; an image without a rating has no stars.
        assert_eq!(store.set_many(&paths, RatingKey::Reject), Ok(2));
        assert!(store.stars_pending(&a) && store.stars_pending(&b));
        let found = [(a.clone(), Some(4)), (b.clone(), None)];
        store.read(3, &in_files, &paths);
        assert_eq!(store.take_stars_found(), found);
        assert_eq!(store.take_stars_found(), [], "taken once");
        store.pump(&mut writer);
        store.read(4, &in_files, &paths);
        assert_eq!(store.take_stars_found(), found);
        // Values from the catalog are not read from the file.
        store.read(0, &in_files, &paths);
        assert_eq!(store.take_stars_found(), []);

        // A read that no tab waits for tells it as well, for the images it names.
        store.read_dropped(4, &in_files);
        assert_eq!(store.take_stars_found(), found[..1]);
        // A read sent after the writes has seen them.
        store.read_dropped(7, &in_files);
        store.read(7, &in_files, &paths);
        assert_eq!(store.take_stars_found(), []);
        assert!(!store.stars_pending(&a));
    }

    /// A read after the X finds the X, also when a later key waits to be written (T708's review).
    #[test]
    fn a_read_after_the_write_of_a_followed_x_tells_nothing_of_a_later_key() {
        let path = image("rawstride-followed.ARW");
        let paths = [path.clone()];
        let with = |stars| HashMap::from([(path.clone(), rating(Some(stars), None))]);
        let mut store = RatingStore::default();
        let mut writer = FakeWriter {
            next_id: 5,
            ..FakeWriter::default()
        };
        assert_eq!(store.set(&path, RatingKey::Reject), Ok(()));
        store.follow_stars(path.clone());
        // Sent as 5 and answered; then the X is taken back and set again, unsent and sent.
        store.pump(&mut writer);
        store.written(5, &path, Ok(()));
        for key in [RatingKey::Reject, RatingKey::Reject] {
            assert_eq!(store.set(&path, key), Ok(()));
            store.read(6, &with(-1), &paths);
            store.read_dropped(6, &with(-1));
            assert_eq!(store.take_stars_found(), [], "{key:?}");
            store.pump(&mut writer);
            store.read(6, &with(-1), &paths);
            store.read_dropped(6, &with(-1));
            assert_eq!(store.take_stars_found(), [], "{key:?}, sent");
        }
        // A read sent before the first X still tells what the file had.
        store.read(4, &with(4), &paths);
        assert_eq!(store.take_stars_found(), [(path.clone(), Some(4))]);

        // Followed anew, for a later X.
        store.unfollow_stars();
        store.follow_stars(path.clone());
        assert_eq!(store.set(&path, RatingKey::Reject), Ok(()));
        store.read(20, &with(3), &paths);
        assert_eq!(store.take_stars_found(), [(path, Some(3))]);
    }

    /// A sent write of the model.
    struct ModelWrite {
        path: PathBuf,
        change: RatingChange,
        /// The number of the last read of the path since the write.
        read: Option<RequestId>,
    }

    /// The store without its bookkeeping: every lookup searches the writes, and what is shown is
    /// made anew each time, half by half.
    #[derive(Default)]
    struct Model {
        /// What each known path is confirmed to have.
        confirmed: HashMap<PathBuf, Option<Rating>>,
        queued: Vec<(PathBuf, RatingChange)>,
        sent: BTreeMap<RequestId, ModelWrite>,
        failures: Vec<(String, String)>,
    }

    impl Model {
        /// The changes on top of what is confirmed, the newest first.
        fn waiting(&self, path: &Path) -> Vec<&RatingChange> {
            let queued = self.queued.iter().filter(|write| write.0 == path);
            let sent =
                self.sent.iter().rev().filter(|(id, write)| {
                    write.path == path && write.read.is_none_or(|r| r < **id)
                });
            queued
                .map(|write| &write.1)
                .chain(sent.map(|(_, write)| &write.change))
                .collect()
        }

        fn shown(&self, path: &Path) -> Option<Rating> {
            let confirmed = self.confirmed.get(path).cloned().flatten();
            let waiting = self.waiting(path);
            if waiting.is_empty() {
                return confirmed;
            }
            let confirmed = confirmed.unwrap_or_default();
            Some(Rating {
                stars: waiting
                    .iter()
                    .find_map(|change| change.stars)
                    .unwrap_or(confirmed.stars),
                label: waiting
                    .iter()
                    .find_map(|change| change.label.clone())
                    .unwrap_or(confirmed.label),
            })
        }

        fn put(&mut self, path: &Path, change: RatingChange) {
            self.confirmed.entry(path.to_path_buf()).or_default();
            match self.queued.iter_mut().find(|write| write.0 == path) {
                Some((_, queued)) => {
                    queued.stars = change.stars.or(queued.stars);
                    queued.label = change.label.or(queued.label.take());
                }
                None => self.queued.push((path.to_path_buf(), change)),
            }
        }

        fn set_many(&mut self, paths: &[PathBuf], key: RatingKey) {
            // A batch takes a label or a reject away only when all have it.
            let all = paths.iter().all(|path| {
                let shown = self.shown(path).unwrap_or_default();
                match key {
                    RatingKey::Label(label) => shown.label.as_deref() == Some(label),
                    _ => shown.stars == Some(-1),
                }
            });
            let stars = |stars| RatingChange {
                stars: Some(stars),
                label: None,
            };
            let label = |label| RatingChange {
                stars: None,
                label: Some(label),
            };
            let change = match key {
                RatingKey::Stars(0) => stars(None),
                RatingKey::Stars(count) => stars(Some(count as i8)),
                RatingKey::Reject => stars(if all { None } else { Some(-1) }),
                RatingKey::ClearLabel => label(None),
                RatingKey::Label(name) => label(if all { None } else { Some(name.to_owned()) }),
            };
            for path in paths {
                self.put(path, change.clone());
            }
        }

        fn is_queued(&self, path: &Path) -> bool {
            self.queued.iter().any(|write| write.0 == path)
        }

        fn fail(&mut self, path: &Path, error: &str) -> String {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            self.failures.push((name.clone(), error.to_owned()));
            failure_message(&name, error)
        }

        fn pump(&mut self, writer: &mut FakeWriter) -> Vec<String> {
            let mut failures = Vec::new();
            while let Some((path, change)) = self.queued.first().cloned() {
                match writer.write_rating(path.clone(), change.clone()) {
                    Ok(id) => {
                        self.queued.remove(0);
                        let read = None;
                        self.sent.insert(id, ModelWrite { path, change, read });
                    }
                    Err(SubmitError::QueueFull) => break,
                    Err(SubmitError::Stopped) => {
                        self.queued.remove(0);
                        failures.push(self.fail(&path, worker_stopped_text()));
                    }
                }
            }
            failures
        }

        fn written(
            &mut self,
            id: RequestId,
            path: &Path,
            result: Result<(), String>,
        ) -> Option<String> {
            if self.sent.get(&id)?.path != path {
                return None;
            }
            let write = self.sent.remove(&id)?;
            if let Err(error) = result {
                return Some(self.fail(path, &error));
            }
            let confirmed = self
                .confirmed
                .get_mut(path)?
                .get_or_insert_with(Rating::default);
            if let Some(stars) = write.change.stars {
                confirmed.stars = stars;
            }
            if let Some(label) = write.change.label {
                confirmed.label = label;
            }
            None
        }

        fn read(&mut self, id: RequestId, ratings: &HashMap<PathBuf, Rating>, paths: &[PathBuf]) {
            for path in paths {
                self.confirmed
                    .insert(path.clone(), ratings.get(path).cloned());
                for write in self.sent.values_mut().filter(|write| write.path == *path) {
                    write.read = Some(id);
                }
            }
        }

        fn fail_sent(&mut self) -> Vec<String> {
            let mut failures = Vec::new();
            while let Some((_, write)) = self.sent.pop_first() {
                failures.push(self.fail(&write.path, worker_stopped_text()));
            }
            failures
        }

        fn pending_paths(&self) -> Vec<PathBuf> {
            let mut paths: Vec<PathBuf> = Vec::new();
            let sent = self.sent.values().map(|write| &write.path);
            for path in sent.chain(self.queued.iter().map(|write| &write.0)) {
                if !paths.contains(path) {
                    paths.push(path.clone());
                }
            }
            paths
        }

        fn failure_text(&self) -> Option<String> {
            let (name, error) = self.failures.last()?;
            Some(match self.failures.len() {
                1 => failure_message(name, error),
                count => failures_text(count, name, error),
            })
        }
    }

    #[test]
    fn long_sequences_give_the_same_as_a_store_that_searches_every_write() {
        let mut seed = 703_u64;
        let mut random = move |below: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % below
        };
        // Each image in two spellings that are the same `Path`: a write keeps the first one.
        let images: Vec<PathBuf> = (0..5)
            .flat_map(|i| {
                let name = format!("model-{i}.ARW");
                [
                    std::env::temp_dir().join(&name),
                    std::env::temp_dir().join(".").join(&name),
                ]
            })
            .collect();
        assert_eq!(images[0], images[1]);
        assert_ne!(images[0].as_os_str(), images[1].as_os_str());
        let keys = [
            RatingKey::Stars(0),
            RatingKey::Stars(3),
            RatingKey::Label("Red"),
            RatingKey::ClearLabel,
            RatingKey::Reject,
        ];
        let spelled = |writer: FakeWriter| -> Vec<_> {
            writer
                .requests
                .into_iter()
                .map(|(id, path, rating)| (id, path.into_os_string(), rating))
                .collect()
        };

        let mut store = RatingStore::default();
        let mut model = Model::default();
        let mut next_id = 1;
        for step in 0..30_000 {
            let path = images[random(images.len())].clone();
            let some: Vec<PathBuf> = (0..1 + random(6))
                .map(|_| images[random(images.len())].clone())
                .collect();
            let key = keys[random(keys.len())];
            // Mostly the number of a sent write, else one that may be unknown.
            let id = match model.sent.keys().nth(random(4)) {
                Some(id) => *id,
                None => 1 + random(40) as RequestId,
            };
            match random(16) {
                0 | 1 => {
                    assert_eq!(store.set(&path, key), Ok(()));
                    model.failures.clear();
                    model.set_many(std::slice::from_ref(&path), key);
                }
                2..=4 => {
                    assert_eq!(store.set_many(&some, key), Ok(some.len()));
                    model.failures.clear();
                    model.set_many(&some, key);
                }
                5 => {
                    assert_eq!(store.restore(&path, Some(2)), Ok(()));
                    model.failures.clear();
                    model.put(&path, RatingChange::of_stars(Some(2)));
                }
                6..=8 => {
                    let mut responses: Vec<_> = (0..random(5))
                        .map(|_| match random(8) {
                            0 => WriteResponse::Stopped,
                            _ => WriteResponse::Accept,
                        })
                        .collect();
                    responses.push(WriteResponse::QueueFull);
                    // Now and then the numbers start again, so a sent write is replaced.
                    if random(100) == 0 {
                        next_id = 1;
                    }
                    let [mut writer, mut expected] = [(); 2].map(|()| {
                        let mut writer = FakeWriter::with_responses(responses.clone());
                        writer.next_id = next_id;
                        writer
                    });
                    // What a copy sends does not change the store.
                    store.clone().pump(&mut FakeWriter::default());
                    assert_eq!(store.pump(&mut writer), model.pump(&mut expected), "{step}");
                    next_id = writer.next_id;
                    assert_eq!(spelled(writer), spelled(expected), "{step}");
                }
                9..=12 => {
                    // Sometimes for another path than the one sent.
                    let path = match model.sent.get(&id) {
                        Some(write) if random(8) != 0 => write.path.clone(),
                        _ => path,
                    };
                    let result = match random(3) {
                        0 => Err(format!("failed {step}")),
                        _ => Ok(()),
                    };
                    assert_eq!(
                        store.sent_change(id, &path),
                        model
                            .sent
                            .get(&id)
                            .filter(|write| write.path == path)
                            .map(|write| write.change.clone())
                    );
                    assert_eq!(
                        store.written(id, &path, result.clone()),
                        model.written(id, &path, result),
                        "{step}"
                    );
                }
                13 => {
                    let labels = [None, Some("Red"), Some("Zu prüfen")];
                    let ratings = some
                        .iter()
                        .skip(1)
                        .map(|path| {
                            let label = labels[random(labels.len())];
                            (path.clone(), rating(Some(random(6) as i8), label))
                        })
                        .collect();
                    store.read(id, &ratings, &some);
                    model.read(id, &ratings, &some);
                }
                14 => {
                    let pending = model.pending_paths();
                    store.prune(|kept| kept == path);
                    model
                        .confirmed
                        .retain(|kept, _| *kept == path || pending.contains(kept));
                }
                _ if random(10) == 0 => {
                    assert_eq!(store.fail_sent(), model.fail_sent(), "{step}")
                }
                _ => {}
            }

            assert_eq!(
                store.pending(),
                model.queued.len() + model.sent.len(),
                "{step}"
            );
            assert_eq!(store.pending_paths(), model.pending_paths(), "{step}");
            assert_eq!(store.failure_text(), model.failure_text(), "{step}");
            for path in &images {
                let entry = model
                    .confirmed
                    .get(path)
                    .map(|confirmed| (confirmed.clone(), model.shown(path)));
                assert_eq!(store.contains(path), entry.is_some(), "{step}");
                assert_eq!(
                    store
                        .entries
                        .get(path)
                        .map(|entry| (entry.confirmed.clone(), entry.shown.clone())),
                    entry,
                    "{step}"
                );
                assert_eq!(store.is_queued(path), model.is_queued(path), "{step}");
                // The number of unanswered writes, also when they are several.
                let count = model.queued.iter().filter(|write| write.0 == *path).count()
                    + model
                        .sent
                        .values()
                        .filter(|sent| sent.path == *path)
                        .count();
                assert_eq!(store.is_pending(path), count != 0, "{step}");
                assert_eq!(
                    store.pending_counts.get(path).copied().unwrap_or(0),
                    count,
                    "{step}"
                );
            }
        }
    }
}
