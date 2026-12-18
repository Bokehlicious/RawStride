use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use egui::ColorImage;
use rawstride_thumbcache::{Rgb8, ThumbError, ThumbnailEvent};

use crate::TabFiles;
use crate::histogram::FileStamp;

/// The bookkeeping state of one thumbnail cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CellState {
    Missing,
    Requested,
    Ready,
    /// The file has no embedded preview to make a thumbnail from (T116: its own state, so the
    /// drawing code does not compare an error text).
    NoPreview,
    Failed(String),
}

#[derive(Clone, Debug)]
enum Entry {
    Missing,
    Requested(u32),
    Ready(Option<u32>),
    NoPreview,
    Failed(String),
}

impl Entry {
    fn cell(&self) -> Option<u32> {
        match self {
            Entry::Requested(cell) => Some(*cell),
            Entry::Ready(cell) => *cell,
            Entry::Missing | Entry::NoPreview | Entry::Failed(_) => None,
        }
    }

    fn state(&self) -> CellState {
        match self {
            Entry::Missing => CellState::Missing,
            Entry::Requested(_) => CellState::Requested,
            Entry::Ready(_) => CellState::Ready,
            Entry::NoPreview => CellState::NoPreview,
            Entry::Failed(message) => CellState::Failed(message.clone()),
        }
    }

    /// Whether this entry should be submitted for `cell`: missing, requested (a retry), or ready at
    /// another cell size. A failed entry (also one without a preview) is not retried.
    fn wants(&self, cell: u32) -> bool {
        match self {
            Entry::Missing | Entry::Requested(_) => true,
            Entry::Ready(ready_cell) => *ready_cell != Some(cell),
            Entry::NoPreview | Entry::Failed(_) => false,
        }
    }

    /// Resets a ready or failed entry to missing; returns whether it did (its texture is released).
    fn forget(&mut self) -> bool {
        if matches!(self, Entry::Ready(_) | Entry::NoPreview | Entry::Failed(_)) {
            *self = Entry::Missing;
            true
        } else {
            false
        }
    }
}

/// Tracks thumbnail state for one folder generation without holding images or textures.
#[derive(Clone, Debug)]
pub struct ThumbGrid {
    generation: u64,
    entries: Vec<Entry>,
}

impl ThumbGrid {
    /// Creates missing-thumbnail state for every image in the folder.
    pub fn new(generation: u64, count: usize) -> Self {
        Self {
            generation,
            entries: vec![Entry::Missing; count],
        }
    }

    /// Returns indexes that should be submitted for this cell size.
    pub fn to_request(&self, range: Range<usize>, cell: u32) -> Vec<usize> {
        let start = range.start.min(self.entries.len());
        let end = range.end.min(self.entries.len());
        if start >= end {
            return Vec::new();
        }

        self.entries
            .iter()
            .enumerate()
            .take(end)
            .skip(start)
            .filter_map(|(index, entry)| entry.wants(cell).then_some(index))
            .collect()
    }

    /// As `to_request`, for a list of file indexes (the visible cells under a filter, ADR 0014
    /// §4.2), in the given order. Indexes outside this folder are left out.
    pub fn to_request_indexes(&self, indexes: &[usize], cell: u32) -> Vec<usize> {
        indexes
            .iter()
            .copied()
            .filter(|&index| self.entries.get(index).is_some_and(|e| e.wants(cell)))
            .collect()
    }

    /// Marks an in-folder thumbnail as requested at `cell` pixels.
    pub fn mark_requested(&mut self, index: usize, cell: u32) {
        if let Some(entry) = self.entries.get_mut(index) {
            *entry = Entry::Requested(cell);
        }
    }

    /// Records a completion from the worker if it belongs to this folder.
    pub fn apply(&mut self, event: &ThumbnailEvent) -> bool {
        if event.generation != self.generation {
            return false;
        }
        let Some(entry) = self.entries.get_mut(event.index) else {
            return false;
        };
        let cell = entry.cell();
        *entry = match &event.result {
            Ok(_) => Entry::Ready(cell),
            Err(ThumbError::NoPreview) => Entry::NoPreview,
            Err(error) => Entry::Failed(error.to_string()),
        };
        true
    }

    /// Sets the entry at `index` to missing from any state, a requested one included, so its
    /// thumbnail is asked for again (ADR 0024 §2.4, T232: its orientation changed). A request in
    /// flight was sent with the old orientation; its late event lands on the missing entry as
    /// ready without a cell size, which is asked for again. Returns whether the entry was ready
    /// (a texture to release); an index outside this folder changes nothing and returns `false`.
    pub fn forget(&mut self, index: usize) -> bool {
        let Some(entry) = self.entries.get_mut(index) else {
            return false;
        };
        let was_ready = matches!(entry, Entry::Ready(_));
        *entry = Entry::Missing;
        was_ready
    }

    /// Returns the visible state of an index, or `Missing` when it is outside this folder.
    pub fn state(&self, index: usize) -> CellState {
        self.entries
            .get(index)
            .map(Entry::state)
            .unwrap_or(CellState::Missing)
    }

    /// Resets ready and failed entries outside `keep`, returning their indexes for texture release.
    pub fn forget_outside(&mut self, keep: Range<usize>) -> Vec<usize> {
        let start = keep.start.min(self.entries.len());
        let end = keep.end.min(self.entries.len());
        self.entries
            .iter_mut()
            .enumerate()
            .filter_map(|(index, entry)| {
                let outside = index < start || index >= end || start >= end;
                (outside && entry.forget()).then_some(index)
            })
            .collect()
    }

    /// As `forget_outside`, for a list of file indexes to keep (ADR 0014 §4.2): resets ready and
    /// failed entries not in `keep`, returning their indexes in ascending order.
    pub fn forget_not_in(&mut self, keep: &[usize]) -> Vec<usize> {
        let keep: HashSet<usize> = keep.iter().copied().collect();
        self.entries
            .iter_mut()
            .enumerate()
            .filter_map(|(index, entry)| {
                (!keep.contains(&index) && entry.forget()).then_some(index)
            })
            .collect()
    }

    /// A grid of `generation` with one entry per file of `new`, keeping the thumbnails already
    /// made when the active tab's files change (ADR 0026 §3.5, F4a, T257). Each file is matched
    /// by its first place in `old` and in `new` (compared exactly, as `PathBuf`s; a path that
    /// comes twice counts only at its first place in either list, so a later copy in `new` is
    /// missing). A matched file whose entry in `self` is ready (with its cell size), has no
    /// preview or failed takes that entry; a requested or missing entry becomes missing, so it
    /// is asked for again (a request made in the old generation is dropped, T256). A file not in
    /// `old` is missing. The second value lists `(old index, new index)` for every matched file,
    /// whatever its entry, in `new`'s order, so the caller moves the textures with their files (a
    /// cell set back to missing by `forget` keeps its texture until the new one replaces it,
    /// T232, T254). When `self` does not have exactly `old.len()` entries, nothing is carried:
    /// every entry is missing and the list is empty.
    pub fn carried(
        &self,
        generation: u64,
        old: &TabFiles,
        new: &TabFiles,
    ) -> (ThumbGrid, Vec<(usize, usize)>) {
        let mut grid = ThumbGrid::new(generation, new.len());
        if self.entries.len() != old.len() {
            return (grid, Vec::new());
        }
        let mut old_places: HashMap<PathBuf, usize> = HashMap::with_capacity(old.len());
        for (index, path) in old.iter().enumerate() {
            old_places.entry(path).or_insert(index);
        }
        let mut seen = HashSet::with_capacity(new.len());
        let mut moves = Vec::new();
        for (to, path) in new.iter().enumerate() {
            let Some(&from) = old_places.get(&path) else {
                continue;
            };
            if !seen.insert(path) {
                continue;
            }
            moves.push((from, to));
            let carried = match self.entries.get(from) {
                Some(entry @ (Entry::Ready(_) | Entry::NoPreview | Entry::Failed(_))) => {
                    entry.clone()
                }
                _ => Entry::Missing,
            };
            if let Some(entry) = grid.entries.get_mut(to) {
                *entry = carried;
            }
        }
        (grid, moves)
    }
}

/// A map holding, for each `(from, to)` of `moves`, the value `map` had at `from`, now at `to`
/// (T257: the contact sheet's textures follow their files); values at indexes not named are
/// dropped.
pub fn carried_map<T>(mut map: HashMap<usize, T>, moves: &[(usize, usize)]) -> HashMap<usize, T> {
    moves
        .iter()
        .filter_map(|&(from, to)| map.remove(&from).map(|value| (to, value)))
        .collect()
}

/// The files of `old` that are not in `new` (compared exactly, as `PathBuf`s), each once, in
/// `old`'s order (T257: gone from the folder, so they are forgotten in the kept thumbnail cache).
pub fn files_gone(old: &TabFiles, new: &TabFiles) -> Vec<PathBuf> {
    let new: HashSet<_> = new.iter().collect();
    let mut seen = HashSet::new();
    old.iter()
        .filter(|path| !new.contains(path) && seen.insert(path.clone()))
        .collect()
}

/// The export whose picture an original's cell shows (ADR 0030 K-Q142–K-Q144, T572).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportPicture {
    /// The export's path, in the form of the tab's own paths.
    pub path: PathBuf,
    /// The export's modification time when its folder was listed, so an export written again is
    /// a changed picture (K-Q146).
    pub modified: Option<SystemTime>,
    /// The catalog row holding the export's display thumbnail, when indexed.
    pub stored: Option<StoredName>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredName {
    pub volume_key: String,
    pub folder: String,
    pub file_name: String,
}

/// The file indexes, ascending, whose export picture was added, removed or differs between `old`
/// and `new` (ADR 0030 K-Q146, T572).
pub fn changed_pictures(
    old: &HashMap<usize, ExportPicture>,
    new: &HashMap<usize, ExportPicture>,
) -> Vec<usize> {
    let mut changed: Vec<usize> = old
        .keys()
        .chain(new.keys().filter(|index| !old.contains_key(index)))
        .copied()
        .filter(|index| old.get(index) != new.get(index))
        .collect();
    changed.sort_unstable();
    changed
}

/// What is kept of one file another program added.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Added {
    /// The stamp taken just before the file's thumbnail was first asked for since it was added or
    /// last made anew: `None` when not asked for yet, `Some(None)` when asked for while the file
    /// could not be read.
    stamp: Option<Option<FileStamp>>,
    /// "Check when answered": a listing found the file changed while its thumbnail was being
    /// made, so it is checked again when that thumbnail comes back.
    check: bool,
}

/// The files of the open tabs that another program added while RawStride had them listed (ADR
/// 0026 §3.2, the addition to F-Q7, T254), so a thumbnail made from a file still being written
/// (a slow copy to a USB stick) is made anew once the file has changed. Each file keeps the stamp
/// (size and write time) taken just before its thumbnail was first asked for since it was added
/// or last made anew, or no stamp yet, and a mark "check when answered". Plain data: the caller
/// reads the disk and passes the stamps in.
#[derive(Clone, Debug, Default)]
pub struct AddedFiles {
    files: HashMap<PathBuf, Added>,
}

impl AddedFiles {
    /// Keeps each path not yet kept, without a stamp and without the mark; a path already kept is
    /// left as it is.
    pub fn add(&mut self, paths: &[PathBuf]) {
        for path in paths {
            self.files.entry(path.clone()).or_default();
        }
    }

    /// Whether `path` is kept.
    pub fn contains(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }

    /// Records `stamp` (also `None`: asked for while unreadable) for a kept path without a stamp.
    /// A path that has a stamp keeps it: the drawing code asks again every frame while a cell is
    /// requested, and the stamp must be the one taken before the first of those requests. A path
    /// not kept: nothing.
    pub fn note_requested(&mut self, path: &Path, stamp: Option<FileStamp>) {
        if let Some(added) = self.files.get_mut(path) {
            added.stamp.get_or_insert(stamp);
        }
    }

    /// Whether `path` is kept, a stamp was recorded for it, and `now` differs from that stamp.
    pub fn is_stale(&self, path: &Path, now: Option<FileStamp>) -> bool {
        self.files
            .get(path)
            .and_then(|added| added.stamp)
            .is_some_and(|stamp| stamp != now)
    }

    /// Sets the mark "check when answered" of a kept path.
    pub fn mark_check(&mut self, path: &Path) {
        if let Some(added) = self.files.get_mut(path) {
            added.check = true;
        }
    }

    /// Returns whether the mark of `path` was set, and clears it.
    pub fn take_check(&mut self, path: &Path) -> bool {
        self.files
            .get_mut(path)
            .is_some_and(|added| std::mem::take(&mut added.check))
    }

    /// Replaces the recorded stamp of a kept path with `stamp` (also `None`), after RawStride's own
    /// write of the file (T255), so that write does not count as a change. A kept path without a
    /// stamp keeps none (its next request records one), and a path not kept stays not kept. The
    /// mark "check when answered" is left as it is.
    pub fn restamp(&mut self, path: &Path, stamp: Option<FileStamp>) {
        if let Some(recorded) = self
            .files
            .get_mut(path)
            .and_then(|added| added.stamp.as_mut())
        {
            *recorded = stamp;
        }
    }

    /// The kept path whose resolved form is `absolute` (T255), resolved as `tab_pending` resolves a
    /// tab path: a relative kept path joined to `cwd`; an absolute one, or any path when `cwd` is
    /// `None`, as it is. `None` when no kept path matches.
    pub fn kept_as(&self, absolute: &Path, cwd: Option<&Path>) -> Option<PathBuf> {
        self.files
            .keys()
            .find(|path| match cwd {
                Some(cwd) if !path.is_absolute() => cwd.join(path) == absolute,
                _ => path.as_path() == absolute,
            })
            .cloned()
    }

    /// The path's thumbnail is made anew: it stays kept, its stamp and mark are dropped (the next
    /// request records a new stamp).
    pub fn made_anew(&mut self, path: &Path) {
        if let Some(added) = self.files.get_mut(path) {
            *added = Added::default();
        }
    }

    /// Drops every kept path's stamp and mark (after a new folder or tab, `load_tab`: the
    /// thumbnail cache is emptied and every cell is asked for again). A change of the active
    /// tab's files keeps the stamps, since the cache is kept (T257).
    pub fn forget_requests(&mut self) {
        for added in self.files.values_mut() {
            *added = Added::default();
        }
    }

    /// Drops the paths `keep` refuses.
    pub fn retain(&mut self, keep: impl Fn(&Path) -> bool) {
        self.files.retain(|path, _| keep(path));
    }

    /// The kept paths, in any order.
    pub fn paths(&self) -> Vec<PathBuf> {
        self.files.keys().cloned().collect()
    }
}

/// Converts a cell size in points to physical pixels, rounded up to a 128-pixel step.
pub fn request_cell(size_points: u32, pixels_per_point: f32) -> u32 {
    let scale = if pixels_per_point.is_finite() && pixels_per_point > 0.0 {
        f64::from(pixels_per_point)
    } else {
        1.0
    };
    let pixels = f64::from(size_points) * scale;
    let max_steps = u32::MAX / 128;
    let steps = ((pixels / 128.0).ceil().max(1.0)).min(f64::from(max_steps)) as u32;
    steps * 128
}

/// Converts an RGB thumbnail to egui's image type when its pixel buffer has the expected length.
pub fn color_image(image: &Rgb8) -> Option<ColorImage> {
    let width = usize::try_from(image.width).ok()?;
    let height = usize::try_from(image.height).ok()?;
    let expected_len = width.checked_mul(height)?.checked_mul(3)?;
    if image.data.len() != expected_len {
        return None;
    }
    Some(ColorImage::from_rgb([width, height], &image.data))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(generation: u64, index: usize, result: Result<Rgb8, ThumbError>) -> ThumbnailEvent {
        ThumbnailEvent {
            generation,
            index,
            path: PathBuf::from("image.jpg"),
            orientation: None,
            result,
        }
    }

    #[test]
    fn requests_missing_cells_and_retries_requested_cells() {
        let mut grid = ThumbGrid::new(1, 4);
        assert_eq!(grid.to_request(1..10, 256), vec![1, 2, 3]);

        grid.mark_requested(1, 256);
        assert_eq!(grid.to_request(1..2, 256), vec![1]);
        grid.apply(&event(
            1,
            1,
            Ok(Rgb8 {
                width: 1,
                height: 1,
                data: vec![0, 0, 0],
            }),
        ));
        assert_eq!(grid.state(1), CellState::Ready);
        assert!(grid.to_request(1..2, 256).is_empty());
        assert_eq!(grid.to_request(1..2, 384), vec![1]);
    }

    #[test]
    fn failed_cells_are_not_retried() {
        let mut grid = ThumbGrid::new(1, 2);
        grid.mark_requested(0, 128);
        assert!(grid.apply(&event(1, 0, Err(ThumbError::NoPreview))));
        assert_eq!(grid.state(0), CellState::NoPreview);
        assert!(grid.to_request(0..1, 128).is_empty());
    }

    /// A file without a preview gets its own state (T116); any other error keeps its text.
    #[test]
    fn only_a_missing_preview_gives_no_preview() {
        let mut grid = ThumbGrid::new(1, 2);
        grid.mark_requested(0, 128);
        grid.mark_requested(1, 128);
        assert!(grid.apply(&event(1, 0, Err(ThumbError::NoPreview))));
        assert!(grid.apply(&event(
            1,
            1,
            Err(ThumbError::Unreadable("broken".to_string()))
        )));
        assert_eq!(grid.state(0), CellState::NoPreview);
        assert_eq!(
            grid.state(1),
            CellState::Failed("unreadable thumbnail: broken".to_string())
        );
        assert!(grid.to_request(0..2, 128).is_empty());
    }

    #[test]
    fn ignores_events_from_other_generations_and_out_of_folder_indexes() {
        let mut grid = ThumbGrid::new(2, 1);
        grid.mark_requested(0, 128);
        let success = Ok(Rgb8 {
            width: 1,
            height: 1,
            data: vec![0, 0, 0],
        });
        assert!(!grid.apply(&event(1, 0, success.clone())));
        assert_eq!(grid.state(0), CellState::Requested);
        assert!(!grid.apply(&event(2, 1, success)));
        assert_eq!(grid.state(0), CellState::Requested);
    }

    #[test]
    fn forgets_ready_and_failed_entries_outside_keep() {
        let mut grid = ThumbGrid::new(1, 5);
        let success = Ok(Rgb8 {
            width: 1,
            height: 1,
            data: vec![0, 0, 0],
        });
        for index in [0, 2, 4] {
            grid.mark_requested(index, 128);
            assert!(grid.apply(&event(1, index, success.clone())));
        }
        grid.mark_requested(3, 128);
        assert!(grid.apply(&event(1, 3, Err(ThumbError::NoPreview))));

        assert_eq!(grid.forget_outside(1..4), vec![0, 4]);
        assert_eq!(grid.state(0), CellState::Missing);
        assert_eq!(grid.state(2), CellState::Ready);
        assert_eq!(grid.state(3), CellState::NoPreview);
        assert_eq!(grid.state(4), CellState::Missing);
    }

    /// A grid of six cells: 0 missing, 1 requested at 128, 2 ready at 128, 3 ready at 256,
    /// 4 failed, 5 missing.
    fn mixed_grid() -> ThumbGrid {
        let mut grid = ThumbGrid::new(1, 6);
        let success = Ok(Rgb8 {
            width: 1,
            height: 1,
            data: vec![0, 0, 0],
        });
        grid.mark_requested(1, 128);
        grid.mark_requested(2, 128);
        assert!(grid.apply(&event(1, 2, success.clone())));
        grid.mark_requested(3, 256);
        assert!(grid.apply(&event(1, 3, success)));
        grid.mark_requested(4, 128);
        assert!(grid.apply(&event(1, 4, Err(ThumbError::NoPreview))));
        grid
    }

    #[test]
    fn to_request_indexes_follows_the_rules_of_to_request_in_the_given_order() {
        let grid = mixed_grid();
        // Missing and requested are (re)requested, ready at another size is requested again,
        // ready at this size and failed are not; out-of-folder indexes are left out.
        assert_eq!(
            grid.to_request_indexes(&[5, 4, 3, 2, 1, 0, 9], 128),
            vec![5, 3, 1, 0]
        );
        assert_eq!(grid.to_request_indexes(&[2, 3], 256), vec![2]);
        assert!(grid.to_request_indexes(&[], 128).is_empty());
        // The same answer as the range method for a contiguous list.
        assert_eq!(
            grid.to_request_indexes(&[0, 1, 2, 3, 4, 5], 128),
            grid.to_request(0..6, 128)
        );
    }

    #[test]
    fn forget_not_in_resets_ready_and_failed_entries_outside_the_list() {
        let mut grid = mixed_grid();
        // Keep 3 and 4 (not contiguous with the others); 2 (ready) is forgotten, the requested and
        // missing ones are left alone.
        assert_eq!(grid.forget_not_in(&[4, 3, 9]), vec![2]);
        assert_eq!(grid.state(1), CellState::Requested);
        assert_eq!(grid.state(2), CellState::Missing);
        assert_eq!(grid.state(3), CellState::Ready);
        assert_eq!(grid.state(4), CellState::NoPreview);
        // Keeping nothing forgets the ready and failed rest.
        assert_eq!(grid.forget_not_in(&[]), vec![3, 4]);
        assert_eq!(grid.state(4), CellState::Missing);
        assert!(grid.forget_not_in(&[]).is_empty());
    }

    /// T232: a ready cell forgotten (its orientation changed) is asked for again at the same size.
    #[test]
    fn forget_resets_a_ready_cell_so_it_is_asked_for_again() {
        let mut grid = mixed_grid();
        assert!(grid.to_request_indexes(&[2], 128).is_empty());
        assert!(grid.forget(2));
        assert_eq!(grid.state(2), CellState::Missing);
        assert_eq!(grid.to_request_indexes(&[2], 128), vec![2]);
    }

    /// T232: a requested cell is forgotten too; the late event of the old request leaves it
    /// asked for again.
    #[test]
    fn forget_resets_a_requested_cell_and_its_late_event_leaves_it_asked_for() {
        let mut grid = mixed_grid();
        assert!(!grid.forget(1));
        assert_eq!(grid.state(1), CellState::Missing);
        let success = Ok(Rgb8 {
            width: 1,
            height: 1,
            data: vec![0, 0, 0],
        });
        assert!(grid.apply(&event(1, 1, success)));
        assert_eq!(grid.to_request_indexes(&[1], 128), vec![1]);
    }

    /// T232: an index outside the grid changes nothing.
    #[test]
    fn forget_outside_the_grid_returns_false() {
        let mut grid = mixed_grid();
        assert!(!grid.forget(6));
        assert!(!grid.forget(usize::MAX));
        assert_eq!(grid.state(2), CellState::Ready);
        assert_eq!(grid.state(1), CellState::Requested);
    }

    fn stamp(len: u64, seconds: u64) -> FileStamp {
        FileStamp {
            len,
            modified: Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds)),
        }
    }

    /// T254: `add` keeps a path without a stamp and leaves one already kept with its stamp.
    #[test]
    fn added_files_add_keeps_a_new_path_without_a_stamp_and_leaves_a_kept_one() {
        let mut added = AddedFiles::default();
        let a = PathBuf::from("a.jpg");
        assert!(!added.contains(&a));
        added.add(std::slice::from_ref(&a));
        assert!(added.contains(&a));
        assert!(!added.is_stale(&a, Some(stamp(1, 1))));
        added.note_requested(&a, Some(stamp(1, 1)));
        added.add(&[a.clone(), PathBuf::from("b.jpg")]);
        assert!(added.is_stale(&a, Some(stamp(2, 1))));
        assert!(added.contains(Path::new("b.jpg")));
        let mut paths = added.paths();
        paths.sort();
        assert_eq!(paths, vec![a, PathBuf::from("b.jpg")]);
    }

    /// T254: the first stamp is recorded and kept on later calls; a path not kept gets none.
    #[test]
    fn added_files_note_requested_keeps_the_first_stamp_and_ignores_paths_not_kept() {
        let mut added = AddedFiles::default();
        let a = PathBuf::from("a.jpg");
        added.add(std::slice::from_ref(&a));
        added.note_requested(&a, Some(stamp(1, 1)));
        added.note_requested(&a, Some(stamp(2, 2)));
        assert!(!added.is_stale(&a, Some(stamp(1, 1))));
        assert!(added.is_stale(&a, Some(stamp(2, 2))));
        let other = Path::new("other.jpg");
        added.note_requested(other, Some(stamp(1, 1)));
        assert!(!added.contains(other));
        assert!(!added.is_stale(other, Some(stamp(2, 2))));
    }

    /// T254: stale only against a recorded stamp that differs, in size, write time or being read.
    #[test]
    fn added_files_is_stale_compares_with_the_recorded_stamp() {
        let mut added = AddedFiles::default();
        let a = PathBuf::from("a.jpg");
        let b = PathBuf::from("b.jpg");
        added.add(&[a.clone(), b.clone()]);
        assert!(!added.is_stale(&a, None));
        assert!(!added.is_stale(&a, Some(stamp(1, 1))));
        added.note_requested(&a, Some(stamp(1, 1)));
        assert!(!added.is_stale(&a, Some(stamp(1, 1))));
        assert!(added.is_stale(&a, Some(stamp(2, 1))));
        assert!(added.is_stale(&a, Some(stamp(1, 2))));
        assert!(added.is_stale(&a, None));
        added.note_requested(&b, None);
        assert!(!added.is_stale(&b, None));
        assert!(added.is_stale(&b, Some(stamp(1, 1))));
    }

    /// T254: the mark is set and cleared, only for a kept path.
    #[test]
    fn added_files_mark_check_and_take_check_only_for_a_kept_path() {
        let mut added = AddedFiles::default();
        let a = PathBuf::from("a.jpg");
        added.add(std::slice::from_ref(&a));
        assert!(!added.take_check(&a));
        added.mark_check(&a);
        assert!(added.take_check(&a));
        assert!(!added.take_check(&a));
        let other = Path::new("other.jpg");
        added.mark_check(other);
        assert!(!added.take_check(other));
        assert!(!added.contains(other));
    }

    /// T254: `made_anew` and `forget_requests` drop the stamp and the mark, so the next request
    /// records anew.
    #[test]
    fn added_files_made_anew_and_forget_requests_drop_the_stamp_and_the_mark() {
        let mut added = AddedFiles::default();
        let a = PathBuf::from("a.jpg");
        let b = PathBuf::from("b.jpg");
        added.add(&[a.clone(), b.clone()]);
        for path in [&a, &b] {
            added.note_requested(path, Some(stamp(1, 1)));
            added.mark_check(path);
        }
        added.made_anew(&a);
        assert!(added.contains(&a));
        assert!(!added.is_stale(&a, Some(stamp(2, 2))));
        assert!(!added.take_check(&a));
        added.note_requested(&a, Some(stamp(2, 2)));
        assert!(!added.is_stale(&a, Some(stamp(2, 2))));
        assert!(added.is_stale(&a, Some(stamp(1, 1))));
        added.mark_check(&a);

        added.forget_requests();
        for path in [&a, &b] {
            assert!(added.contains(path));
            assert!(!added.is_stale(path, Some(stamp(3, 3))));
            assert!(!added.take_check(path));
            added.note_requested(path, Some(stamp(3, 3)));
            assert!(added.is_stale(path, Some(stamp(1, 1))));
        }
    }

    /// T255: `restamp` replaces a recorded stamp (also with `None`), does nothing for a kept path
    /// without a stamp or a path not kept, and leaves the mark.
    #[test]
    fn added_files_restamp_replaces_only_a_recorded_stamp_and_leaves_the_mark() {
        let mut added = AddedFiles::default();
        let a = PathBuf::from("a.jpg");
        let b = PathBuf::from("b.jpg");
        added.add(&[a.clone(), b.clone()]);
        added.note_requested(&a, Some(stamp(1, 1)));
        added.restamp(&a, Some(stamp(2, 2)));
        assert!(!added.is_stale(&a, Some(stamp(2, 2))));
        assert!(added.is_stale(&a, Some(stamp(1, 1))));
        added.restamp(&a, None);
        assert!(!added.is_stale(&a, None));
        assert!(added.is_stale(&a, Some(stamp(2, 2))));

        added.restamp(&b, Some(stamp(5, 5)));
        assert!(!added.is_stale(&b, Some(stamp(6, 6))));
        added.note_requested(&b, Some(stamp(7, 7)));
        assert!(!added.is_stale(&b, Some(stamp(7, 7))));
        assert!(added.is_stale(&b, Some(stamp(5, 5))));

        let other = Path::new("other.jpg");
        added.restamp(other, Some(stamp(1, 1)));
        assert!(!added.contains(other));

        added.mark_check(&a);
        added.restamp(&a, Some(stamp(3, 3)));
        assert!(added.take_check(&a));
    }

    /// T255: `kept_as` resolves a relative kept path against `cwd`, an absolute one as it is, and
    /// every path as it is without a `cwd`.
    #[test]
    fn added_files_kept_as_finds_the_kept_path_by_its_resolved_form() {
        let cwd = std::env::temp_dir();
        let relative = PathBuf::from("rel.jpg");
        let absolute = cwd.join("sub").join("abs.jpg");
        let mut added = AddedFiles::default();
        added.add(&[relative.clone(), absolute.clone()]);

        assert_eq!(
            added.kept_as(&cwd.join("rel.jpg"), Some(&cwd)),
            Some(relative.clone())
        );
        assert_eq!(added.kept_as(&absolute, Some(&cwd)), Some(absolute.clone()));
        assert_eq!(added.kept_as(&absolute, None), Some(absolute.clone()));
        assert_eq!(added.kept_as(&cwd.join("rel.jpg"), None), None);
        assert_eq!(added.kept_as(&relative, None), Some(relative.clone()));
        assert_eq!(added.kept_as(&cwd.join("other.jpg"), Some(&cwd)), None);
        assert_eq!(added.kept_as(&cwd.join("other.jpg"), None), None);
    }

    /// T254: `retain` drops the paths it refuses.
    #[test]
    fn added_files_retain_drops_refused_paths() {
        let mut added = AddedFiles::default();
        added.add(&[PathBuf::from("a.jpg"), PathBuf::from("b.jpg")]);
        added.retain(|path| path == Path::new("b.jpg"));
        assert!(!added.contains(Path::new("a.jpg")));
        assert!(added.contains(Path::new("b.jpg")));
        assert_eq!(added.paths(), vec![PathBuf::from("b.jpg")]);
    }

    fn tab_files(paths: &[PathBuf]) -> TabFiles {
        TabFiles::from_paths(paths.to_vec()).unwrap()
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    fn pixel() -> Result<Rgb8, ThumbError> {
        Ok(Rgb8 {
            width: 1,
            height: 1,
            data: vec![0, 0, 0],
        })
    }

    /// Makes the entry at `index` ready at `cell` pixels, by an event of the grid's generation.
    fn ready_at(grid: &mut ThumbGrid, index: usize, cell: u32) {
        grid.mark_requested(index, cell);
        assert!(grid.apply(&event(grid.generation, index, pixel())));
    }

    #[test]
    fn carried_moves_ready_entries_with_their_files_and_their_cell_size() {
        let old = paths(&["a.jpg", "b.jpg", "c.jpg"]);
        let mut grid = ThumbGrid::new(1, 3);
        ready_at(&mut grid, 0, 256);
        ready_at(&mut grid, 1, 384);
        ready_at(&mut grid, 2, 256);
        let new = paths(&["c.jpg", "a.jpg", "b.jpg"]);

        let (carried, moves) = grid.carried(2, &tab_files(&old), &tab_files(&new));

        assert_eq!(moves, vec![(2, 0), (0, 1), (1, 2)]);
        for index in 0..3 {
            assert_eq!(carried.state(index), CellState::Ready);
        }
        // The cell sizes moved too: b.jpg is now at 2 and was made at 384.
        assert_eq!(carried.to_request(0..3, 256), vec![2]);
        assert_eq!(carried.to_request(0..3, 384), vec![0, 1]);
    }

    #[test]
    fn carried_leaves_a_new_file_missing_and_shifts_the_others() {
        let old = paths(&["a.jpg", "b.jpg"]);
        let mut grid = ThumbGrid::new(1, 2);
        ready_at(&mut grid, 0, 256);
        ready_at(&mut grid, 1, 256);
        let new = paths(&["a.jpg", "new.jpg", "b.jpg"]);

        let (carried, moves) = grid.carried(2, &tab_files(&old), &tab_files(&new));

        assert_eq!(moves, vec![(0, 0), (1, 2)]);
        assert_eq!(carried.state(0), CellState::Ready);
        assert_eq!(carried.state(1), CellState::Missing);
        assert_eq!(carried.state(2), CellState::Ready);
        assert_eq!(carried.to_request(0..3, 256), vec![1]);
    }

    #[test]
    fn carried_does_not_carry_a_file_gone() {
        let old = paths(&["a.jpg", "gone.jpg", "b.jpg"]);
        let mut grid = ThumbGrid::new(1, 3);
        ready_at(&mut grid, 0, 256);
        ready_at(&mut grid, 1, 256);
        ready_at(&mut grid, 2, 256);
        let new = paths(&["a.jpg", "b.jpg"]);

        let (carried, moves) = grid.carried(2, &tab_files(&old), &tab_files(&new));

        assert_eq!(moves, vec![(0, 0), (2, 1)]);
        assert_eq!(carried.state(0), CellState::Ready);
        assert_eq!(carried.state(1), CellState::Ready);
        assert_eq!(carried.state(2), CellState::Missing);
    }

    #[test]
    fn carried_sets_a_requested_entry_to_missing_but_lists_its_move() {
        let old = paths(&["a.jpg", "b.jpg"]);
        let mut grid = ThumbGrid::new(1, 2);
        grid.mark_requested(0, 256);
        let new = paths(&["b.jpg", "a.jpg"]);

        let (carried, moves) = grid.carried(2, &tab_files(&old), &tab_files(&new));

        assert_eq!(moves, vec![(1, 0), (0, 1)]);
        assert_eq!(carried.state(0), CellState::Missing);
        assert_eq!(carried.state(1), CellState::Missing);
        assert_eq!(carried.to_request(0..2, 256), vec![0, 1]);
    }

    #[test]
    fn carried_keeps_failed_and_no_preview_entries() {
        let old = paths(&["broken.jpg", "plain.raw"]);
        let mut grid = ThumbGrid::new(1, 2);
        grid.mark_requested(0, 128);
        grid.mark_requested(1, 128);
        assert!(grid.apply(&event(
            1,
            0,
            Err(ThumbError::Unreadable("broken".to_string()))
        )));
        assert!(grid.apply(&event(1, 1, Err(ThumbError::NoPreview))));
        let new = paths(&["plain.raw", "broken.jpg"]);

        let (carried, moves) = grid.carried(2, &tab_files(&old), &tab_files(&new));

        assert_eq!(moves, vec![(1, 0), (0, 1)]);
        assert_eq!(carried.state(0), CellState::NoPreview);
        assert_eq!(
            carried.state(1),
            CellState::Failed("unreadable thumbnail: broken".to_string())
        );
        assert!(carried.to_request(0..2, 128).is_empty());
    }

    #[test]
    fn carried_takes_a_path_twice_in_new_only_at_its_first_place() {
        let old = paths(&["a.jpg", "b.jpg", "a.jpg"]);
        let mut grid = ThumbGrid::new(1, 3);
        ready_at(&mut grid, 0, 256);
        ready_at(&mut grid, 1, 256);
        let new = paths(&["b.jpg", "a.jpg", "a.jpg"]);

        let (carried, moves) = grid.carried(2, &tab_files(&old), &tab_files(&new));

        // a.jpg is matched by its first place in `old` (0) and in `new` (1); its later copy in
        // `new` is missing.
        assert_eq!(moves, vec![(1, 0), (0, 1)]);
        assert_eq!(carried.state(0), CellState::Ready);
        assert_eq!(carried.state(1), CellState::Ready);
        assert_eq!(carried.state(2), CellState::Missing);
    }

    #[test]
    fn carried_carries_nothing_when_the_grid_does_not_match_old() {
        let old = paths(&["a.jpg", "b.jpg"]);
        let mut grid = ThumbGrid::new(1, 3);
        ready_at(&mut grid, 0, 256);
        ready_at(&mut grid, 1, 256);

        let (carried, moves) = grid.carried(2, &tab_files(&old), &tab_files(&old));

        assert!(moves.is_empty());
        assert_eq!(carried.state(0), CellState::Missing);
        assert_eq!(carried.state(1), CellState::Missing);
        assert_eq!(carried.to_request(0..10, 256), vec![0, 1]);
    }

    #[test]
    fn carried_grid_answers_only_events_of_the_new_generation() {
        let old = paths(&["a.jpg", "b.jpg"]);
        let mut grid = ThumbGrid::new(1, 2);
        grid.mark_requested(1, 256);

        let (mut carried, _) = grid.carried(2, &tab_files(&old), &tab_files(&old));

        assert!(!carried.apply(&event(1, 1, pixel())));
        assert_eq!(carried.state(1), CellState::Missing);
        carried.mark_requested(1, 256);
        assert!(carried.apply(&event(2, 1, pixel())));
        assert_eq!(carried.state(1), CellState::Ready);
        assert!(carried.to_request(1..2, 256).is_empty());
    }

    #[test]
    fn carried_map_moves_values_to_their_new_indexes_and_drops_the_rest() {
        let map: HashMap<usize, &str> = [(0, "a"), (1, "b"), (2, "c")].into_iter().collect();

        let moved = carried_map(map, &[(2, 0), (0, 3)]);

        let expected: HashMap<usize, &str> = [(0, "c"), (3, "a")].into_iter().collect();
        assert_eq!(moved, expected);
    }

    #[test]
    fn carried_map_skips_a_move_from_an_index_without_a_value() {
        let map: HashMap<usize, &str> = [(1, "b")].into_iter().collect();

        let moved = carried_map(map, &[(0, 0), (1, 1)]);

        let expected: HashMap<usize, &str> = [(1, "b")].into_iter().collect();
        assert_eq!(moved, expected);
    }

    #[test]
    fn carried_map_with_no_moves_is_empty() {
        let map: HashMap<usize, &str> = [(0, "a"), (1, "b")].into_iter().collect();

        assert!(carried_map(map, &[]).is_empty());
    }

    #[test]
    fn files_gone_lists_old_files_not_in_new_once_in_old_order() {
        let old = paths(&["c.jpg", "a.jpg", "b.jpg", "c.jpg"]);
        let new = paths(&["a.jpg", "d.jpg"]);

        assert_eq!(
            files_gone(&tab_files(&old), &tab_files(&new)),
            paths(&["c.jpg", "b.jpg"])
        );
    }

    #[test]
    fn files_gone_is_empty_when_every_old_file_stays_or_old_is_empty() {
        let old = paths(&["a.jpg", "b.jpg"]);

        assert!(
            files_gone(
                &tab_files(&old),
                &tab_files(&paths(&["b.jpg", "new.jpg", "a.jpg"]))
            )
            .is_empty()
        );
        assert!(files_gone(&TabFiles::new(), &tab_files(&old)).is_empty());
    }

    #[test]
    fn files_gone_compares_paths_exactly() {
        let old = paths(&["dir/a.jpg"]);

        assert_eq!(
            files_gone(&tab_files(&old), &tab_files(&paths(&["dir/A.jpg"]))),
            paths(&["dir/a.jpg"])
        );
    }

    #[test]
    fn changed_pictures_names_added_removed_and_changed_entries_in_ascending_order() {
        let picture = |path: &str, seconds| ExportPicture {
            path: PathBuf::from(path),
            modified: Some(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds)),
            stored: None,
        };
        let old = HashMap::from([
            (9, picture("removed.jpg", 1)),
            (7, picture("old-name.jpg", 1)),
            (5, picture("same.jpg", 1)),
            (3, picture("written-again.jpg", 1)),
        ]);
        let new = HashMap::from([
            (7, picture("new-name.jpg", 1)),
            (5, picture("same.jpg", 1)),
            (3, picture("written-again.jpg", 2)),
            (1, picture("added.jpg", 1)),
        ]);
        assert_eq!(changed_pictures(&old, &new), [1, 3, 7, 9]);
        assert!(changed_pictures(&new, &new).is_empty());
    }

    #[test]
    fn changed_pictures_includes_changes_to_the_stored_name() {
        let mut picture = ExportPicture {
            path: "export.jpg".into(),
            modified: None,
            stored: Some(StoredName {
                volume_key: "volume".into(),
                folder: "photos".into(),
                file_name: "export.jpg".into(),
            }),
        };
        let old = HashMap::from([(0, picture.clone())]);
        picture.stored.as_mut().unwrap().folder = r"photos\Exports".into();
        assert_eq!(changed_pictures(&old, &HashMap::from([(0, picture)])), [0]);
    }

    #[test]
    fn request_cell_rounds_up_by_128_and_sanitizes_scale() {
        assert_eq!(request_cell(200, 1.0), 256);
        assert_eq!(request_cell(200, 1.5), 384);
        assert_eq!(request_cell(96, 1.0), 128);
        assert_eq!(request_cell(200, f32::NAN), 256);
        assert_eq!(request_cell(200, 0.0), 256);
        assert_eq!(request_cell(200, -1.0), 256);
    }

    #[test]
    fn converts_valid_rgb_data_and_rejects_wrong_length() {
        let image = Rgb8 {
            width: 2,
            height: 1,
            data: vec![255, 0, 0, 0, 255, 0],
        };
        let converted = color_image(&image).expect("valid RGB image");
        assert_eq!(converted.resolution(), [2, 1]);
        assert_eq!(
            converted.pixels(),
            vec![
                egui::Color32::from_rgb(255, 0, 0),
                egui::Color32::from_rgb(0, 255, 0)
            ]
        );

        let malformed = Rgb8 {
            width: 2,
            height: 1,
            data: vec![255, 0, 0],
        };
        assert!(color_image(&malformed).is_none());
    }
}
