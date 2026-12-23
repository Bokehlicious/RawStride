use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::SystemTime;

use rawstride_catalog::HitKey;
use rawstride_metadata::Rating;

use crate::catalog_tab::{CatalogFiles, CatalogKind, CatalogSearch, folder_labels};
use crate::catalog_text::catalog_tab_title_text;
use crate::catalog_volumes::CatalogPlace;
use crate::deletes::same_path_key;
use crate::filter::Filter;
use crate::filter_values::{ExifSummary, ImagePosition, TabValues};
use crate::folder_change::{at_or_under, followed_path, part_under};
use crate::map_state::TabMap;
use crate::meta_filter::{Filter as MetaFilter, Group};
use crate::selection::Selection;
use crate::shell_text::{ShellText, shell_text};
use crate::sort::{CaptureTime, CaptureTimes, SortOrder, SortPlan, plan};
use crate::tab_files::{CatalogIdentity, ChangeStamp, FollowMerged};
use crate::{FileList, TabFiles, TooManyFiles};

/// The per-tab view shown for a folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Grid,
    Loupe,
}

/// One tab, with a folder listing or a catalog search and its current image.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab {
    pub folder: Option<PathBuf>,
    pub catalog: Option<CatalogSearch>,
    pub files: TabFiles,
    pub current: usize,
    pub mode: ViewMode,
    pub map: TabMap,
    /// The filter of this tab (ADR 0014 Q1: per tab, reset when the folder is opened again).
    pub filter: Filter,
    /// Text and metadata conditions for this folder (ADR 0022).
    pub meta_filter: MetaFilter,
    /// Filter values and outstanding IPTC reads, keyed by the tab's own paths.
    pub filter_values: TabValues,
    /// The marked images of this tab (ADR 0014 §2.5); cleared when the folder is opened again.
    pub selection: Selection,
    /// The file indexes shown, in display order (ADR 0014 §4.2). Set only by `refilter`, `rated`
    /// (a rating key removes the images that stop matching at once, §2.2) and the moves of
    /// `browse.rs`, never by drawing.
    pub visible: Vec<usize>,
    /// Exports hidden under their original, keyed like `files` (ADR 0029 §2.3.2, P-Q27, T420).
    /// Only the shell sets this in `update_hidden_exports`. An inactive tab keeps its last set
    /// until it becomes active again.
    pub exports_hidden: HashSet<PathBuf>,
    /// The sort order `files` are in (ADR 0017 U14, T138); `None` until one has been applied
    /// since the folder was opened. The order is applied only when it differs from the chosen one
    /// (U14-Q5), so a rating, a write or a new read never moves an image.
    pub sorted: Option<SortOrder>,
    /// The capture times read for this tab (U14-Q4), kept while it is open.
    pub capture: CaptureTimes,
    /// Files listed since the order was applied that wait for their key's value (a capture time
    /// or a rating) before they are placed (ADR 0026 §2 point 4, T240). They are always the last
    /// files of `files`, in the order they came (`relist` and `place_waiting` keep it so, and
    /// check it first, since `replace_files` and `reorder` do not know this list).
    pub unplaced: Vec<PathBuf>,
    /// A watch said the folder changed since the files were last listed (ADR 0026 §7). Set by
    /// `Tabs::note_changed_on_disk` (T248); F3 acts on it and clears it when it lists the folder.
    pub changed_on_disk: bool,
    /// The folder's watch could not start or has ended (ADR 0026 F-Q3). Set by
    /// `Tabs::note_unwatched` (T248); while it is set the folder is left out of
    /// `Tabs::folders_to_watch`. F3 acts on it (its fallback lists the folder).
    pub unwatched: bool,
    /// Files of `files`, in the tab's own form, whose rating is being read on their own
    /// (`MetadataCache::add_files`) after a listing (ADR 0026 §2 points 3 and 4, T250). Under an
    /// active filter they are not shown (`refilter`) and under a rating order they are not placed
    /// and the whole order waits for them (`place_known`, `follow_sort`). Only the shell fills it,
    /// after a listing the folder watcher started (`mark_unread`, T251), and empties it through
    /// `clear_read` once their ratings are known; `Tab::open` and `clear` empty it, and every
    /// change of `files` keeps it a subset of them.
    pub unread: Vec<PathBuf>,
    /// Renewed by `refilter` when `visible` changes (T617), for `change_value`.
    pub visible_change: ChangeStamp,
}

/// What `Tab::change_value` gives (ADR 0028 L-Q22, T617): equal values mean the shown images,
/// their order, the tab's files and the positions the map takes are as they were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabChange {
    files: u64,
    positions: u64,
    visible: u64,
}

impl Tab {
    /// A value, read at a cost that does not grow with the number of images, that differs after
    /// any change of the shown images (`visible`: a filter, the search box, Show All, a reload),
    /// their order (a sort), the tab's files (an image added, removed, moved or renamed, a catalog
    /// answer, a relist that changed the list) or the position the map takes for an image (read,
    /// written, removed, unreadable, unknown for a reread; F5 empties them, so it always counts),
    /// and never returns to an earlier one (ADR 0028 L-Q22, T617). Each part is a number from one
    /// counter for the whole program (`ChangeStamp`), so a list that replaces the whole list has
    /// a number no list had. It stays when only the marking, the current image, the scrolling or
    /// a catalog tab's loaded details change. Two tabs may give equal values.
    pub fn change_value(&self) -> TabChange {
        TabChange {
            files: self.files.change(),
            positions: self.filter_values.position_change(),
            visible: self.visible_change.get(),
        }
    }
    fn open(
        &mut self,
        folder: PathBuf,
        files: Vec<PathBuf>,
        pos: usize,
    ) -> Result<(), TooManyFiles> {
        self.files = TabFiles::from_paths(files)?;
        // Listed now, and its watch is tried again (T248).
        self.changed_on_disk = false;
        self.unwatched = false;
        self.filter = Filter::default();
        self.meta_filter.clear();
        self.filter_values.clear();
        self.selection = Selection::default();
        // The folder in file-name order from `list_folder`: the sort is applied again (U14-Q5).
        self.sorted = None;
        self.capture.clear();
        self.unplaced.clear();
        // The whole tab's ratings are read anew (T250).
        self.unread.clear();
        self.folder = Some(folder);
        self.catalog = None;
        self.current = self
            .files
            .len()
            .checked_sub(1)
            .map_or(0, |last| pos.min(last));
        self.mode = ViewMode::Grid;
        self.map = TabMap::default();
        self.exports_hidden.clear();
        // Without a filter every file is shown; no rating is needed for that.
        self.refilter(true, &|_| None, None);
        Ok(())
    }

    /// `open` on `new_folder` with `files`, for a tab on `folder` that was renamed or moved
    /// (`Tabs::follow_folder_move`), keeping the marking, the anchor, the current image, both
    /// filters, the view mode and whether the map is shown with its filmstrip's check boxes (as
    /// F5 does): the images by their part under the folder. On an error the tab is
    /// unchanged.
    fn reopen_moved(
        &mut self,
        folder: &Path,
        new_folder: PathBuf,
        files: Vec<PathBuf>,
    ) -> Result<(), TooManyFiles> {
        let key_of =
            |path: &Path, folder: &Path| part_under(path, folder).map(|part| same_path_key(&part));
        let old_key = |index: usize| {
            self.files
                .path(index)
                .and_then(|path| key_of(&path, folder))
        };
        let marked: Vec<_> = (0..self.files.len())
            .filter(|&index| self.selection.is_marked(index))
            .filter_map(old_key)
            .collect();
        let anchor = self.selection.anchor().and_then(old_key);
        let current = old_key(self.current);
        let filter = self.filter;
        let meta_filter = std::mem::take(&mut self.meta_filter);
        let mode = self.mode;
        // A reload like F5 keeps the map shown and its options; the map's other fields hold the
        // old paths and are reset by `open`, as is the area it was drawn with.
        let (map_shown, map_only_without) = (self.map.shown, self.map.only_without);
        let map_only_in_area = self.map.only_in_area;

        if let Err(error) = self.open(new_folder.clone(), files, 0) {
            self.meta_filter = meta_filter;
            return Err(error);
        }
        let new_index: HashMap<Vec<String>, usize> = self
            .files
            .paths()
            .enumerate()
            .filter_map(|(index, path)| Some((key_of(&path, &new_folder)?, index)))
            .collect();
        let find = |key: &Vec<String>| new_index.get(key).copied();
        let mut selection = Selection::default();
        if let Some(anchor) = anchor.as_ref().and_then(find) {
            selection.click(anchor);
        }
        let marked: Vec<usize> = marked.iter().filter_map(find).collect();
        if !marked.is_empty() {
            selection.all(&marked);
        }
        self.selection = selection;
        self.current = current.as_ref().and_then(find).unwrap_or(0);
        self.filter = filter;
        self.meta_filter = meta_filter;
        self.mode = mode;
        self.map.shown = map_shown;
        self.map.only_without = map_only_without;
        self.map.only_in_area = map_only_in_area;
        // The ratings and metadata of the new paths are read again.
        self.refilter(false, &|_| None, None);
        Ok(())
    }

    fn clear(&mut self) {
        *self = Self::default();
    }

    fn is_empty(&self) -> bool {
        self.folder.is_none() && self.catalog.is_none()
    }

    fn load_catalog_files(
        &mut self,
        order: SortOrder,
        files: CatalogFiles,
        counts: (u64, u64),
    ) -> Result<(), TooManyFiles> {
        let Some(catalog) = &mut self.catalog else {
            return Ok(());
        };
        let current = self
            .files
            .path(self.current)
            .and_then(|current| {
                let equal_path = || files.files.position(&current);
                let same_image = || {
                    let old = self.files.catalog_identity(self.current)?;
                    (0..files.files.len()).position(|index| {
                        (catalog.moved
                            || self.files.is_offline_at(self.current)
                            || files.files.is_offline_at(index))
                            && files.files.catalog_identity(index) == Some(old)
                    })
                };
                if catalog.moved {
                    same_image().or_else(equal_path)
                } else {
                    equal_path().or_else(same_image)
                }
            })
            .unwrap_or_default();
        self.files = files.files;
        self.current = current;
        self.sorted = Some(order);
        self.selection = Selection::default();
        self.capture.clear();
        self.unplaced.clear();
        self.unread.clear();
        self.exports_hidden.clear();
        self.filter_values.clear();
        catalog.details.clear();
        catalog.detail_order.clear();
        catalog.absent_details.clear();
        catalog.written.clear();
        catalog.error = None;
        (catalog.not_connected, catalog.missing_hits) = counts;
        catalog.folder_disconnected = files.folder_disconnected;
        catalog.missing.clear();
        catalog.not_unique = files.not_unique;
        catalog.disk_names = files.disk_names;
        if catalog.kind == CatalogKind::Missing {
            catalog.missing.extend(self.files.paths());
        }
        catalog.labels = folder_labels(&self.files);
        self.refilter(true, &|_| None, None);
        if let Some(catalog) = &mut self.catalog {
            catalog.links = files.links;
            catalog.moved = false;
        }
        Ok(())
    }

    /// Merges a follow answer into the catalog tab (ADR 0030 K-Q152, T609) instead of replacing
    /// the list as a user's query does: `TabFiles::follow_merge` matches the images by catalog
    /// identity, keeps the old order and places the new ones; the images in `kept_missing`
    /// (K-Q155) stay with their mark. The marking and the anchor follow their images; the current
    /// image stays, and when it left the next kept image after it (else the last) becomes
    /// current, as a delete does. The details, written values and Missing marks follow images
    /// whose path changed form; `capture`, `filter_values`, `unread` and `exports_hidden` drop the
    /// images that left; the labels are made again; the answer's links, counts, disk names and
    /// conflicts are taken. The error, the request numbers and `sorted` are kept. Rows without
    /// details (`absent_details`) are asked again, as after any answer (T607). `None` for a tab
    /// that is not a catalog tab.
    pub fn follow_catalog(
        &mut self,
        files: CatalogFiles,
        counts: (u64, u64),
        kept_missing: &[HitKey],
        ratings_ready: bool,
        rating_of: &dyn Fn(&Path) -> Option<Rating>,
    ) -> Result<Option<FollowMerge>, TooManyFiles> {
        if self.catalog.is_none() {
            return Ok(None);
        }
        let CatalogFiles {
            files: answer,
            links,
            not_unique,
            disk_names,
            folder_disconnected,
        } = files;
        let kept: HashSet<CatalogIdentity<'_>> = kept_missing
            .iter()
            .map(|key| CatalogIdentity {
                volume_key: &key.volume_key,
                folder: &key.folder,
                file_name: &key.file_name,
            })
            .collect();
        let FollowMerged {
            files: merged,
            moved_to,
            renamed,
            changed,
        } = self.files.follow_merge(answer, &kept)?;
        let new_index = |old: usize| moved_to.get(old).copied().flatten().map(|new| new as usize);

        // Paths of the images that left, and the new paths of those whose path changed form.
        let mut left = HashSet::new();
        let mut moved_paths = HashMap::new();
        let mut kept_paths = Vec::new();
        for (old, new) in moved_to.iter().enumerate() {
            match new {
                None => left.extend(self.files.path(old)),
                Some(new) if renamed => {
                    if let (Some(from), Some(to)) =
                        (self.files.path(old), merged.path(*new as usize))
                        && from != to
                    {
                        left.insert(from.clone());
                        moved_paths.insert(from, to);
                    }
                }
                Some(_) => {}
            }
            if !kept.is_empty()
                && new.is_some()
                && self
                    .files
                    .catalog_identity(old)
                    .is_some_and(|identity| kept.contains(&identity))
            {
                kept_paths.extend(self.files.path(old));
            }
        }

        let mut selection = Selection::default();
        if let Some(anchor) = self.selection.anchor().and_then(new_index) {
            selection.click(anchor);
        }
        let marked: Vec<usize> = (0..self.files.len())
            .filter(|&index| self.selection.is_marked(index))
            .filter_map(new_index)
            .collect();
        selection.all(&marked);
        let was_shown = self.position().is_some();
        let current = new_index(self.current);
        let keep = current.filter(|_| was_shown);
        let current = current
            .or_else(|| (self.current.saturating_add(1)..self.files.len()).find_map(new_index))
            .or_else(|| merged.len().checked_sub(1))
            .unwrap_or_default();

        self.files = merged;
        self.current = current;
        self.selection = selection;
        let follow = |path: &PathBuf| moved_paths.get(path).cloned();
        self.capture.retain(|path| !left.contains(path));
        self.filter_values.retain(&self.files);
        self.filter_values.follow_catalog_positions(&self.files);
        self.unread.retain(|path| !left.contains(path));
        self.unplaced.retain(|path| !left.contains(path));
        self.exports_hidden.retain(|path| !left.contains(path));
        let Some(catalog) = &mut self.catalog else {
            return Ok(None);
        };
        let mut details = HashMap::with_capacity(catalog.details.len());
        for (path, detail) in catalog.details.drain() {
            if let Some(to) = follow(&path) {
                details.insert(to, detail);
            } else if !left.contains(&path) {
                details.insert(path, detail);
            }
        }
        catalog.details = details;
        catalog.detail_order = std::mem::take(&mut catalog.detail_order)
            .into_iter()
            .filter_map(|path| follow(&path).or((!left.contains(&path)).then_some(path)))
            .filter(|path| catalog.details.contains_key(path))
            .collect();
        catalog.written = std::mem::take(&mut catalog.written)
            .into_iter()
            .filter_map(|path| follow(&path).or((!left.contains(&path)).then_some(path)))
            .collect();
        catalog.missing = std::mem::take(&mut catalog.missing)
            .into_iter()
            .filter_map(|path| follow(&path).or((!left.contains(&path)).then_some(path)))
            .collect();
        let mut new_links = links;
        for path in kept_paths {
            if let Some(links) = catalog.links.remove(&path) {
                new_links.insert(path.clone(), links);
            }
            catalog.missing.insert(path);
        }
        catalog.links = new_links;
        if catalog.kind == CatalogKind::Missing {
            catalog.missing.extend(self.files.paths());
        }
        catalog.absent_details.clear();
        (catalog.not_connected, catalog.missing_hits) = counts;
        catalog.folder_disconnected = folder_disconnected;
        catalog.not_unique = not_unique;
        catalog.disk_names = disk_names;
        catalog.labels = folder_labels(&self.files);
        self.refilter(ratings_ready, rating_of, keep);
        Ok(Some(FollowMerge { changed, renamed }))
    }

    /// Takes the images `gone` (the tab's own paths) out of a catalog tab: the marking and the
    /// anchor of the others stay, and a current image that left is followed by the next one, or
    /// the last when none comes after.
    fn drop_catalog_files(
        &mut self,
        gone: &HashSet<PathBuf>,
        ratings_ready: bool,
        rating_of: &dyn Fn(&Path) -> Option<Rating>,
    ) {
        let mut next = 0;
        let positions: Vec<_> = self
            .files
            .paths()
            .map(|file| {
                (!gone.contains(&file)).then(|| {
                    let index = next;
                    next += 1;
                    index
                })
            })
            .collect();
        let new_index = |old: usize| positions.get(old).copied().flatten();
        let mut selection = Selection::default();
        if let Some(anchor) = self.selection.anchor().and_then(new_index) {
            selection.click(anchor);
        }
        let marked: Vec<_> = (0..self.files.len())
            .filter(|&index| self.selection.is_marked(index))
            .filter_map(new_index)
            .collect();
        selection.all(&marked);
        let current = new_index(self.current);
        let keep = current.filter(|_| self.position().is_some());
        self.current = current
            .or_else(|| {
                positions
                    .iter()
                    .skip(self.current.saturating_add(1))
                    .find_map(|index| *index)
            })
            .or_else(|| next.checked_sub(1))
            .unwrap_or_default();

        self.files.keep(|file| !gone.contains(file));
        self.unread.retain(|file| self.files.contains(file));
        self.filter_values.retain(&self.files);
        self.selection = selection;
        self.refilter(ratings_ready, rating_of, keep);
        if let Some(catalog) = &mut self.catalog {
            catalog.details.retain(|path, _| !gone.contains(path));
            catalog.written.retain(|path| !gone.contains(path));
            catalog.links.retain(|path, _| !gone.contains(path));
            catalog.missing.retain(|path| !gone.contains(path));
            catalog.labels = folder_labels(&self.files);
        }
    }

    /// The number of files available to show before filtering.
    pub fn shown_total(&self) -> usize {
        self.files.len().saturating_sub(self.exports_hidden.len())
    }

    /// Applies `order` once when the files are not in it yet (U14-Q4, U14-Q5): when its keys are
    /// all read, the files are reordered (`reorder`, keeping the current image, the marking and
    /// the filter) and the order is remembered; until then the tab keeps its order. When the
    /// files are in the order already, the waiting files whose key is now known are placed
    /// (`place_waiting`, ADR 0026 §2 point 4). Under a rating key the whole order waits, as while
    /// `ratings_ready` is false, while a file's rating is still read on its own (`unread`, T250).
    /// Returns what happened.
    pub fn follow_sort(
        &mut self,
        order: SortOrder,
        ratings_ready: bool,
        rating_of: &dyn Fn(&Path) -> Option<Rating>,
        modified_of: &dyn Fn(&Path) -> Option<SystemTime>,
    ) -> SortFollow {
        if self.sorted == Some(order) {
            if let Some(moved) = self.place_known(order, ratings_ready, rating_of, modified_of) {
                return SortFollow::Placed { moved };
            }
            // A broken tail of waiting files makes the tab forget its order (`place_known`):
            // the whole order is applied below.
            if self.sorted == Some(order) {
                return SortFollow::Sorted;
            }
        }
        // `plan` asks `ratings_ready` only for the rating key; a capture time is read on its own.
        let all_ratings_read = ratings_ready && self.unread.is_empty();
        match plan(
            &self.files,
            order,
            &self.capture,
            all_ratings_read,
            rating_of,
            modified_of,
        ) {
            SortPlan::Order(new_order) => {
                let moved = self.reorder(&new_order, ratings_ready, rating_of);
                self.sorted = Some(order);
                // The whole order now holds for every file.
                self.unplaced.clear();
                SortFollow::Reordered { moved }
            }
            SortPlan::ReadingCaptureTimes { read, total } => {
                SortFollow::ReadingCaptureTimes { read, total }
            }
            SortPlan::WaitingForRatings => SortFollow::WaitingForRatings,
        }
    }
}

/// What `Tab::follow_catalog` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FollowMerge {
    /// An image came, left or changed place or path.
    pub changed: bool,
    /// A kept image's path changed form (a folder moved, a volume came back or went).
    pub renamed: bool,
}

/// What `Tabs::follow_folder_move` did (ADR 0035 §2.6, FO-Q28).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderTabsMoved {
    /// The number of tabs opened again on their new folder.
    pub reopened: usize,
    /// The shown set's active tab was one of them.
    pub active: bool,
    /// The new folders whose tab could not be opened again (no listing, or too many files); those
    /// tabs are left as they were.
    pub failed: Vec<PathBuf>,
}

/// What `Tabs::folder_deleted` did (ADR 0035 §2.10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderTabsDeleted {
    /// The search ids of the catalog tabs that were closed.
    pub closed: Vec<u64>,
    /// The search ids of the catalog tabs that lost images and ask the catalog again.
    pub following: Vec<u64>,
    /// The shown set's active tab was closed (another tab or an empty one has its place) or lost
    /// images.
    pub active: bool,
}

/// What `Tab::follow_sort` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortFollow {
    /// The files were already in the order.
    Sorted,
    /// The order was applied now; `moved` when a file changed place.
    Reordered { moved: bool },
    /// The files were in the order and waiting files were placed in it (ADR 0026 §2 point 4):
    /// the contact sheet keeps its top image; `moved` when a file changed place.
    Placed { moved: bool },
    /// Waiting for the capture times: `read` of `total` have come back.
    ReadingCaptureTimes { read: usize, total: usize },
    /// Waiting for the ratings.
    WaitingForRatings,
}

/// The library's two modes, each with its own set of tabs (ADR 0030 §5.8, K-Q125).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LibraryMode {
    #[default]
    Folders,
    /// Used only by tests until the switch is drawn (T619).
    #[cfg_attr(not(test), allow(dead_code))]
    Catalog,
}

/// A collection of tabs sharing one view core: the shown mode's tabs and active index, and the
/// other mode's beside them (K-Q125). The tab row, `titles`, `active`, `activate`, `next`,
/// `previous`, `close_active` and the openings see only the shown set; every other walk covers
/// both (`tabs_all`, `tabs_all_mut`).
#[derive(Clone, Debug, PartialEq)]
pub struct Tabs {
    tabs: Vec<Tab>,
    active: usize,
    mode: LibraryMode,
    /// The tabs of the mode not shown, and its active index, kept as they were.
    hidden: Vec<Tab>,
    hidden_active: usize,
    /// One counter for the catalog tabs of both sets, so an id names one tab.
    last_catalog_id: u64,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            tabs: vec![Tab::default()],
            active: 0,
            mode: LibraryMode::Folders,
            hidden: vec![Tab::default()],
            hidden_active: 0,
            last_catalog_id: 0,
        }
    }
}

impl Tabs {
    /// The mode whose tabs are shown.
    pub fn mode(&self) -> LibraryMode {
        self.mode
    }

    /// Shows the other mode's tabs and active tab, keeping the shown ones as they are (K-Q125).
    /// Used only by tests until the switch is drawn (T619).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn switch_mode(&mut self) {
        std::mem::swap(&mut self.tabs, &mut self.hidden);
        std::mem::swap(&mut self.active, &mut self.hidden_active);
        self.mode = match self.mode {
            LibraryMode::Folders => LibraryMode::Catalog,
            LibraryMode::Catalog => LibraryMode::Folders,
        };
    }

    /// Every tab of both modes, the shown set first: for every walk other than drawing, so a
    /// hidden tab follows what changed on disk or in the catalog (K-Q125).
    pub fn tabs_all(&self) -> impl Iterator<Item = &Tab> + Clone {
        self.tabs.iter().chain(&self.hidden)
    }

    /// `tabs_all` with each shown tab's index in the shown set; a hidden tab has none, so its
    /// place is never taken for a shown tab's.
    pub fn tabs_all_indexed(&self) -> impl Iterator<Item = (Option<usize>, &Tab)> {
        self.tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| (Some(index), tab))
            .chain(self.hidden.iter().map(|tab| (None, tab)))
    }

    /// `tabs_all`, changeable; the tabs cannot be added, removed or reordered through it.
    pub fn tabs_all_mut(&mut self) -> impl Iterator<Item = &mut Tab> {
        self.tabs.iter_mut().chain(&mut self.hidden)
    }

    /// `tabs_all_mut` with whether each tab is the active one: only the shown set's active tab
    /// is, never a hidden tab with the same index.
    pub fn tabs_all_mut_with_active(&mut self) -> impl Iterator<Item = (bool, &mut Tab)> {
        let active = self.active;
        self.tabs
            .iter_mut()
            .enumerate()
            .map(move |(index, tab)| (index == active, tab))
            .chain(self.hidden.iter_mut().map(|tab| (false, tab)))
    }

    /// The catalog tab with catalog id `id`, in either set (K-Q125): a catalog worker's answer
    /// finds its tab by id, never by an index that may belong to the other set.
    pub fn catalog_tab_by_id(&self, id: u64) -> Option<&Tab> {
        self.tabs_all()
            .find(|tab| tab.catalog.as_ref().is_some_and(|search| search.id == id))
    }

    /// `catalog_tab_by_id`, changeable.
    pub fn catalog_tab_by_id_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.tabs_all_mut()
            .find(|tab| tab.catalog.as_ref().is_some_and(|search| search.id == id))
    }

    /// The catalog id of the active tab, when it is a catalog tab. Only the shown set's active
    /// tab is active, so a hidden catalog tab never is, whatever its index.
    pub fn active_catalog_id(&self) -> Option<u64> {
        self.active()
            .and_then(|tab| tab.catalog.as_ref())
            .map(|search| search.id)
    }

    /// Opens a folder in the active tab.
    pub fn open_in_active(
        &mut self,
        folder: PathBuf,
        files: Vec<PathBuf>,
        pos: usize,
    ) -> Result<(), TooManyFiles> {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.open(folder, files, pos)?;
        }
        Ok(())
    }

    /// Opens a folder in a new tab. If the folder is already open, that tab is activated and
    /// refreshed instead (GR12); if the active tab is empty, the folder fills it instead of leaving
    /// an empty tab behind.
    pub fn open_new(
        &mut self,
        folder: PathBuf,
        files: Vec<PathBuf>,
        pos: usize,
    ) -> Result<(), TooManyFiles> {
        if let Some(index) = self.index_of_folder(&folder) {
            if let Some(tab) = self.tabs.get_mut(index) {
                tab.open(folder, files, pos)?;
            }
            self.active = index;
            return Ok(());
        }
        if self.active().is_some_and(Tab::is_empty) {
            return self.open_in_active(folder, files, pos);
        }
        let mut tab = Tab::default();
        tab.open(folder, files, pos)?;
        self.tabs.push(tab);
        self.active = self.tabs.len().saturating_sub(1);
        Ok(())
    }

    fn activate_empty_tab(&mut self) {
        if !self.active().is_some_and(Tab::is_empty) {
            self.tabs.push(Tab::default());
            self.active = self.tabs.len().saturating_sub(1);
        }
    }

    /// Opens the query's hits in the active empty tab or in a new tab.
    pub fn open_catalog(
        &mut self,
        kind: CatalogKind,
        filter: Filter,
        meta_filter: MetaFilter,
        order: SortOrder,
        files: CatalogFiles,
        counts: (u64, u64),
    ) -> Result<(), TooManyFiles> {
        let Some(id) = self.last_catalog_id.checked_add(1) else {
            return Ok(());
        };
        let mut tab = Tab {
            filter,
            meta_filter,
            catalog: Some(CatalogSearch {
                kind,
                id,
                ..CatalogSearch::default()
            }),
            ..Tab::default()
        };
        tab.load_catalog_files(order, files, counts)?;
        self.last_catalog_id = id;
        self.activate_empty_tab();
        if let Some(active) = self.active_mut() {
            *active = tab;
        }
        Ok(())
    }

    /// Replaces the hits of an existing catalog tab while keeping its query and view mode.
    pub fn set_catalog_files(
        &mut self,
        index: usize,
        order: SortOrder,
        files: CatalogFiles,
        counts: (u64, u64),
    ) -> Result<(), TooManyFiles> {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.load_catalog_files(order, files, counts)?;
        }
        Ok(())
    }

    /// `set_catalog_files` for the catalog tab with catalog id `id`, in either set
    /// (`catalog_tab_by_id`): how the shell applies a catalog answer.
    pub fn set_catalog_files_by_id(
        &mut self,
        id: u64,
        order: SortOrder,
        files: CatalogFiles,
        counts: (u64, u64),
    ) -> Result<(), TooManyFiles> {
        if let Some(tab) = self.catalog_tab_by_id_mut(id) {
            tab.load_catalog_files(order, files, counts)?;
        }
        Ok(())
    }

    /// `follow_catalog_files` for the catalog tab with catalog id `id`, in either set
    /// (`catalog_tab_by_id`): how the shell merges a follow answer.
    pub fn follow_catalog_files_by_id(
        &mut self,
        id: u64,
        files: CatalogFiles,
        counts: (u64, u64),
        kept_missing: &[HitKey],
        ratings_ready: bool,
        rating_of: &dyn Fn(&Path) -> Option<Rating>,
    ) -> Result<Option<FollowMerge>, TooManyFiles> {
        match self.catalog_tab_by_id_mut(id) {
            Some(tab) => tab.follow_catalog(files, counts, kept_missing, ratings_ready, rating_of),
            None => Ok(None),
        }
    }

    /// Merges a follow answer into catalog tab `index` (`Tab::follow_catalog`, T609).
    pub fn follow_catalog_files(
        &mut self,
        index: usize,
        files: CatalogFiles,
        counts: (u64, u64),
        kept_missing: &[HitKey],
        ratings_ready: bool,
        rating_of: &dyn Fn(&Path) -> Option<Rating>,
    ) -> Result<Option<FollowMerge>, TooManyFiles> {
        match self.tabs.get_mut(index) {
            Some(tab) => tab.follow_catalog(files, counts, kept_missing, ratings_ready, rating_of),
            None => Ok(None),
        }
    }

    /// Removes moved or deleted images from every catalog tab. Returns whether the active tab
    /// lost an image.
    pub fn drop_from_catalog_tabs(
        &mut self,
        paths: &[PathBuf],
        ratings_ready: bool,
        rating_of: &dyn Fn(&Path) -> Option<Rating>,
    ) -> Result<bool, TooManyFiles> {
        if paths.is_empty() || !self.tabs_all().any(|tab| tab.catalog.is_some()) {
            return Ok(false);
        }

        let exact: HashSet<_> = paths.iter().map(PathBuf::as_path).collect();
        let name_key = |name: &std::ffi::OsStr| {
            if cfg!(windows) {
                name.to_str()
                    .map(|name| name.to_lowercase().into())
                    .unwrap_or_else(|| name.to_ascii_lowercase())
            } else {
                name.to_os_string()
            }
        };
        let mut parents = HashMap::new();
        let mut removed_by_name = HashMap::<_, HashSet<_>>::new();
        for path in paths {
            if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
                let resolved = parents
                    .entry(parent.to_owned())
                    .or_insert_with(|| resolved_folder(parent));
                removed_by_name
                    .entry(name_key(name))
                    .or_default()
                    .insert(resolved.clone());
            }
        }

        let mut active_changed = false;
        for (is_active, tab) in self.tabs_all_mut_with_active() {
            if tab.catalog.is_none() {
                continue;
            }
            let mut gone = HashSet::new();
            for (file_index, file) in tab.files.paths().enumerate() {
                if tab.files.is_offline_at(file_index) {
                    continue;
                }
                let removed = exact.contains(file.as_path())
                    || tab
                        .files
                        .file_name(file_index)
                        .zip(tab.files.folder(file_index))
                        .is_some_and(|(name, parent)| {
                            removed_by_name.get(&name_key(name)).is_some_and(|folders| {
                                let resolved = parents
                                    .entry(parent.to_owned())
                                    .or_insert_with(|| resolved_folder(parent));
                                folders.contains(resolved)
                            })
                        });
                if removed {
                    gone.insert(file);
                }
            }
            if !gone.is_empty() {
                tab.drop_catalog_files(&gone, ratings_ready, rating_of);
                active_changed |= is_active;
            }
        }
        Ok(active_changed)
    }

    /// The index of the first tab of the shown set whose folder is `folder`, compared by
    /// `same_folder` (GR12).
    pub fn index_of_folder(&self, folder: &Path) -> Option<usize> {
        self.tabs.iter().position(|tab| {
            tab.folder
                .as_deref()
                .is_some_and(|open| same_folder(open, folder))
        })
    }

    /// Opens `folder` in a new tab behind the active one (ADR 0026 §3.4): when the folder is open
    /// in a tab (`index_of_folder`), that tab's index, nothing changed; otherwise a new tab at the
    /// end, opened on `folder` with `files` and the first file current (the contact sheet, GR13),
    /// and its index. The active tab does not change, also when it is empty (unlike `open_new`,
    /// which fills an empty active tab).
    pub fn open_behind(
        &mut self,
        folder: PathBuf,
        files: Vec<PathBuf>,
    ) -> Result<usize, TooManyFiles> {
        if let Some(index) = self.index_of_folder(&folder) {
            return Ok(index);
        }
        let mut tab = Tab::default();
        tab.open(folder, files, 0)?;
        self.tabs.push(tab);
        Ok(self.tabs.len().saturating_sub(1))
    }

    /// Activates tab `index`; returns false when the index is out of range.
    pub fn activate(&mut self, index: usize) -> bool {
        if let Some(_tab) = self.tabs.get(index) {
            self.active = index;
            true
        } else {
            false
        }
    }

    /// Activates the next tab, wrapping at the end.
    pub fn next(&mut self) {
        if !self.tabs.is_empty() {
            self.active = (self.active + 1) % self.tabs.len();
        }
    }

    /// Activates the previous tab, wrapping at the beginning.
    pub fn previous(&mut self) {
        if !self.tabs.is_empty() {
            self.active = if self.active == 0 {
                self.tabs.len() - 1
            } else {
                self.active - 1
            };
        }
    }

    /// Closes the active tab, leaving one empty tab when it was the last one.
    pub fn close_active(&mut self) {
        if self.tabs.len() == 1 {
            if let Some(tab) = self.tabs.get_mut(0) {
                tab.clear();
            }
            self.active = 0;
            return;
        }

        if self.active < self.tabs.len() {
            self.tabs.remove(self.active);
        }
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
    }

    /// Clears tabs of both sets rooted at `root` or below it without touching the filesystem.
    /// Returns whether the shown active tab was cleared.
    pub fn clear_inside(&mut self, root: &Path) -> bool {
        let mut active_cleared = false;
        for (is_active, tab) in self.tabs_all_mut_with_active() {
            if tab
                .folder
                .as_deref()
                .is_some_and(|folder| path_starts_with(folder, root))
            {
                if is_active {
                    active_cleared = true;
                }
                tab.clear();
            }
        }
        active_cleared
    }

    /// The new folders of the folder tabs, in both sets, that follow the folder `old` renamed or
    /// moved to `new` (ADR 0035 §2.6, FO-Q28; `folder_change::at_or_under`): the folders the shell
    /// lists for `follow_folder_move`, each once, in the order of the tabs.
    pub fn folders_after_move(&self, old: &Path, new: &Path) -> Vec<PathBuf> {
        let mut keys = HashSet::new();
        self.tabs_all()
            .filter(|tab| tab.catalog.is_none())
            .filter_map(|tab| followed_path(tab.folder.as_deref()?, old, new))
            .filter(|folder| keys.insert(moved_folder_key(folder)))
            .collect()
    }

    /// Opens every folder tab of both sets on `old` or a folder under it again on its new folder
    /// after `old` was renamed or moved to `new` (ADR 0035 §2.6, FO-Q28), from the listing the
    /// shell gives for that folder (`listing`, a list of paths as `list_folder` gives; nothing
    /// here reads the disk). `listing` is asked once for each folder `folders_after_move` gives,
    /// with that spelling, and every tab whose new folder is that folder without regard to case
    /// (`same_path_key`) is opened on it. A tab is opened as `Tab::open` does, except that it
    /// keeps its marking (and the
    /// anchor), current image, `filter`, `meta_filter`, view mode and shown map (as F5 does):
    /// the images by their part
    /// under the folder, without regard to case. An image missing from the new listing is not
    /// marked; with the current image gone, the first image is current, as when a folder is
    /// opened. Ratings, metadata and thumbnails are read again by the shell as for any opened
    /// folder, so the tab is filtered as while its ratings load. A tab whose folder has no
    /// listing (`None`) or too many files is left as it was and its new folder returned in
    /// `failed`. Tabs elsewhere, catalog tabs and a tab on a parent of `old` are left.
    pub fn follow_folder_move(
        &mut self,
        old: &Path,
        new: &Path,
        listing: &dyn Fn(&Path) -> Option<Vec<PathBuf>>,
    ) -> FolderTabsMoved {
        let listed: HashMap<Vec<String>, (PathBuf, Option<Vec<PathBuf>>)> = self
            .folders_after_move(old, new)
            .into_iter()
            .map(|folder| {
                let files = listing(&folder);
                (moved_folder_key(&folder), (folder, files))
            })
            .collect();
        let mut moved = FolderTabsMoved::default();
        for (is_active, tab) in self.tabs_all_mut_with_active() {
            if tab.catalog.is_some() {
                continue;
            }
            let Some(folder) = tab.folder.clone() else {
                continue;
            };
            let Some(followed) = followed_path(&folder, old, new) else {
                continue;
            };
            let Some((new_folder, files)) = listed.get(&moved_folder_key(&followed)) else {
                moved.failed.push(followed);
                continue;
            };
            let new_folder = new_folder.clone();
            let Some(files) = files.clone() else {
                moved.failed.push(new_folder);
                continue;
            };
            if tab
                .reopen_moved(&folder, new_folder.clone(), files)
                .is_err()
            {
                moved.failed.push(new_folder);
                continue;
            }
            moved.reopened = moved.reopened.saturating_add(1);
            moved.active |= is_active;
        }
        moved
    }

    /// Makes the follow due again (`CatalogSearch::follow_after_drop`, T609) in every catalog tab
    /// of both sets with an image at or under the folder `old`, renamed or moved (ADR 0035 §2.6),
    /// and returns those tabs' search ids, so the shell also throws away a follow answer it holds
    /// for them (`catalog_follow_deferred`), as after an image move. A tab without such an image
    /// is left.
    pub fn catalog_tabs_after_folder_move(&mut self, old: &Path) -> Vec<u64> {
        let mut ids = Vec::new();
        for tab in self.tabs_all_mut() {
            let Some(search) = &mut tab.catalog else {
                continue;
            };
            let mut seen: HashMap<&Path, bool> = HashMap::new();
            let holds = tab.files.iter_parts().any(|(folder, _)| {
                *seen
                    .entry(folder)
                    .or_insert_with(|| at_or_under(folder, old))
            });
            if holds {
                search.follow_after_drop();
                ids.push(search.id);
            }
        }
        ids
    }

    /// Makes both sets forget `folder`, which is gone from the disk (ADR 0035 §2.10), without
    /// reading the disk. `place` is the folder's place in the catalog, read before it went;
    /// `None` when it has none.
    ///
    /// - A folder tab on `folder` or a folder under it (`folder_change::at_or_under`) is closed,
    ///   and so is a catalog tab opened on a folder at or under `place` (`in_place`). The active
    ///   tab stays active; when it is closed, the tab that then has its place is active, as after
    ///   `close_active`. A set that loses its last tab keeps one empty tab.
    /// - The images in the folder leave the other catalog tabs as deleted images do
    ///   (`Tab::drop_catalog_files`), also those shown as not connected. Each tab that held one
    ///   follows again and throws away an answer on its way (`CatalogSearch::follow_after_drop`);
    ///   the shell throws away the answers it holds for the ids returned.
    ///
    /// With a place, a tab's image is found by its place in the catalog alone: its shown path can
    /// be from before a rename that the tab's next answer brings. Without one, it is found by its
    /// path, and an image shown as not connected, whose path is no path on a disk, is left.
    pub fn folder_deleted(
        &mut self,
        folder: &Path,
        place: Option<&CatalogPlace>,
        ratings_ready: bool,
        rating_of: &dyn Fn(&Path) -> Option<Rating>,
    ) -> FolderTabsDeleted {
        let mut deleted = FolderTabsDeleted::default();
        let mut closes = |tab: &Tab| {
            let Some(search) = &tab.catalog else {
                return tab
                    .folder
                    .as_deref()
                    .is_some_and(|open| at_or_under(open, folder));
            };
            let close = match &search.kind {
                CatalogKind::Folder {
                    volume_key, folder, ..
                } => place.is_some_and(|place| in_place(volume_key, folder, place)),
                _ => false,
            };
            if close {
                deleted.closed.push(search.id);
            }
            close
        };
        let active_closed = close_tabs(&mut self.tabs, &mut self.active, &mut closes);
        close_tabs(&mut self.hidden, &mut self.hidden_active, &mut closes);
        deleted.active = active_closed;

        for (is_active, tab) in self.tabs_all_mut_with_active() {
            if tab.catalog.is_none() {
                continue;
            }
            let mut folders: HashMap<&Path, bool> = HashMap::new();
            let gone: HashSet<PathBuf> = (0..tab.files.len())
                .filter(|&index| {
                    let Some(shown) = tab.files.folder(index) else {
                        return false;
                    };
                    *folders.entry(shown).or_insert_with(|| {
                        match (tab.files.catalog_folder(index), place) {
                            (Some(own), Some(place)) => in_place(&own.volume_key, &own.path, place),
                            (Some(own), None) if !own.connected => false,
                            _ => at_or_under(shown, folder),
                        }
                    })
                })
                .filter_map(|index| tab.files.path(index))
                .collect();
            if gone.is_empty() {
                continue;
            }
            tab.drop_catalog_files(&gone, ratings_ready, rating_of);
            if let Some(search) = &mut tab.catalog {
                search.follow_after_drop();
                deleted.following.push(search.id);
            }
            deleted.active |= is_active;
        }
        deleted
    }

    /// Closes the catalog tabs that `closes` names, in both sets, as `folder_deleted` closes a
    /// deleted folder's. Returns whether the shown set's active tab was closed, and the search
    /// ids of the closed tabs.
    pub fn close_catalog_tabs(
        &mut self,
        closes: impl Fn(&CatalogSearch) -> bool,
    ) -> (bool, Vec<u64>) {
        let mut closed = Vec::new();
        let mut closes = |tab: &Tab| {
            let Some(search) = tab.catalog.as_ref().filter(|search| closes(search)) else {
                return false;
            };
            closed.push(search.id);
            true
        };
        let active = close_tabs(&mut self.tabs, &mut self.active, &mut closes);
        close_tabs(&mut self.hidden, &mut self.hidden_active, &mut closes);
        (active, closed)
    }

    /// Remembers the current image of the active tab.
    pub fn set_current(&mut self, pos: usize) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.current = tab
                .files
                .len()
                .checked_sub(1)
                .map_or(0, |last| pos.min(last));
        }
    }

    pub fn set_mode(&mut self, mode: ViewMode) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.mode = mode;
        }
    }

    /// Sets the filter of the active tab; other tabs keep their own filter (ADR 0014 Q1).
    pub fn set_filter(&mut self, filter: Filter) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.filter = filter;
        }
    }

    /// Applies `order` to every tab whose keys are read (U14-Q3): the active tab with
    /// `active_ratings_ready`, the others without ratings (theirs are read when they are
    /// activated), in both sets. Returns what happened to the shown active tab.
    pub fn follow_sort(
        &mut self,
        order: SortOrder,
        active_ratings_ready: bool,
        rating_of: &dyn Fn(&Path) -> Option<Rating>,
        modified_of: &dyn Fn(&Path) -> Option<SystemTime>,
    ) -> SortFollow {
        let mut active = SortFollow::Sorted;
        for (is_active, tab) in self.tabs_all_mut_with_active() {
            if tab.catalog.is_some() {
                continue;
            }
            let ready = is_active && active_ratings_ready;
            let follow = tab.follow_sort(order, ready, rating_of, modified_of);
            if is_active {
                active = follow;
            }
        }
        active
    }

    /// Forgets the order every tab of both sets is in, so the next `follow_sort` applies the
    /// chosen one again: choosing the sort the tabs are in already (U14-Q5). The capture times
    /// are kept; no file waits any more, since the whole order is applied next.
    pub fn forget_sort(&mut self) {
        for tab in self.tabs_all_mut().filter(|tab| tab.catalog.is_none()) {
            tab.sorted = None;
            tab.unplaced.clear();
        }
    }

    /// Records a capture time that has come back in every tab of both sets listing `path`
    /// (U14-Q4).
    pub fn record_capture(
        &mut self,
        path: &Path,
        time: Option<CaptureTime>,
        exif: Option<&ExifSummary>,
    ) {
        for tab in self.tabs_all_mut() {
            if tab.files.holds(path) {
                tab.capture.insert(path.to_path_buf(), time.clone());
                tab.filter_values.record_exif(path, exif);
            }
        }
    }

    /// Delivers XMP capture reads in one pass over the files of both sets' tabs (ADR 0020 C2).
    /// Reports whether the shown active tab's applied filter needs Exif for any of the answered
    /// images.
    pub fn record_xmp_captures(
        &mut self,
        cwd: Option<&Path>,
        reads: Vec<(PathBuf, Option<CaptureTime>)>,
    ) -> bool {
        if reads.is_empty() {
            return false;
        }
        let mut by_path = HashMap::with_capacity(reads.len());
        by_path.extend(reads);
        let mut exif_needed = false;
        for (is_active, tab) in self.tabs_all_mut_with_active() {
            let needs_exif = is_active && tab.meta_filter.needs(Group::Exif);
            for file in tab.files.paths() {
                let read = cwd
                    .filter(|_| !file.is_absolute())
                    .and_then(|cwd| by_path.get(&cwd.join(&file)))
                    .or_else(|| by_path.get(&file));
                if let Some(time) = read {
                    tab.capture.insert_xmp(file.clone(), time.clone());
                    tab.filter_values.record_xmp_capture(&file, time.clone());
                    exif_needed |= needs_exif;
                }
            }
        }
        exif_needed
    }

    /// Updates matching online catalog hits of both sets after a capture-time write. Reports
    /// whether the shown active tab's applied filter needs Exif for a matching hit.
    pub fn note_capture_written(
        &mut self,
        cwd: Option<&Path>,
        path: &Path,
        time: &CaptureTime,
    ) -> bool {
        let mut matches = Self::matching_file(cwd, path);
        let mut exif_needed = false;
        for (is_active, tab) in self.tabs_all_mut_with_active() {
            let Some(catalog) = tab.catalog.as_mut() else {
                continue;
            };
            let needs_exif = is_active && tab.meta_filter.needs(Group::Exif);
            for file in tab.files.paths() {
                if !tab.files.is_offline(&file) && matches(&file) {
                    if let Some(known) = catalog.details.get_mut(&file) {
                        known.xmp_capture_time = Some(time.as_str().to_owned());
                    }
                    tab.filter_values.set_known_capture(&file, time);
                    exif_needed |= needs_exif;
                }
            }
        }
        exif_needed
    }

    fn for_filter_path(
        &mut self,
        cwd: Option<&Path>,
        path: &Path,
        mut apply: impl FnMut(&mut Tab, usize, &Path),
    ) {
        let mut matches = Self::matching_file(cwd, path);
        for tab in self.tabs_all_mut() {
            for index in 0..tab.files.len() {
                if !tab.files.is_offline_at(index)
                    && let Some(file) = tab.files.path(index)
                    && matches(&file)
                {
                    apply(tab, index, &file);
                }
            }
        }
    }

    /// Delivers a resolved worker answer under each matching tab's own path.
    pub fn record_iptc(
        &mut self,
        cwd: Option<&Path>,
        path: &Path,
        result: Result<&rawstride_metadata::FilterValues, &str>,
    ) {
        self.for_filter_path(cwd, path, |tab, _, file| {
            tab.filter_values.record_iptc(file, result)
        });
    }

    /// Invalidates the written image in every tab listing it.
    pub fn forget_iptc(&mut self, cwd: Option<&Path>, path: &Path) {
        self.for_filter_path(cwd, path, |tab, _, file| {
            if tab.catalog.is_some() {
                tab.filter_values.catalog_written(file);
            } else {
                tab.filter_values.forget_iptc(file);
            }
        });
    }

    /// Sets the position RawStride's own write gave `path` in every tab listing it, under each
    /// tab's own path, as `forget_iptc` finds them, so its pin moves when its file is written
    /// (ADR 0028 L5-Q9, T593). A tab's current image that leaves the map strip this way makes the
    /// strip's next image current (L5-Q12).
    pub fn set_written_position(
        &mut self,
        cwd: Option<&Path>,
        path: &Path,
        position: ImagePosition,
    ) {
        // Both walks go over `tabs_all` in the same order, so each strip meets its own tab.
        let strips: Vec<Option<Vec<usize>>> =
            self.tabs_all().map(Tab::strip_before_write).collect();
        self.for_filter_path(cwd, path, |tab, index, file| {
            tab.filter_values.set_written_position(file, position);
            if let Some(entry) = tab.files.catalog_entry_mut(index) {
                entry.position = position;
            }
        });
        for (tab, strip) in self.tabs_all_mut().zip(strips) {
            if let Some(strip) = strip {
                tab.follow_strip_after_write(&strip);
            }
        }
    }

    /// Releases remaining marks under the original tab paths after a chunk finishes.
    pub fn end_filter_read(&mut self, paths: &[PathBuf]) {
        for tab in self.tabs_all_mut() {
            tab.filter_values.end_in_flight(paths);
        }
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn active_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active)
    }

    /// The shown mode's tabs, in the tab row's order; a walk other than drawing uses `tabs_all`.
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    /// The shown mode's tabs, changeable; the tabs cannot be added, removed or reordered through
    /// it. A walk other than drawing uses `tabs_all_mut`.
    pub fn tabs_mut(&mut self) -> &mut [Tab] {
        &mut self.tabs
    }

    /// A catalog folder moved (T533): every catalog tab of both sets follows it.
    pub fn catalog_folder_moved(&mut self, volume: &str, from: &str, to: &str) {
        for tab in self.tabs_all_mut() {
            tab.catalog_folder_moved(volume, from, to);
        }
    }

    pub fn catalog_volume_moved(&mut self, from: &str, to: &str, name: &str) {
        for tab in self.tabs_all_mut() {
            tab.catalog_volume_moved(from, to, name);
        }
    }

    /// Every catalog tab's list of files and its search, of both sets, active or not, so a write
    /// reaches each tab listing the path (T481 point 4).
    pub fn catalog_tabs_mut(&mut self) -> impl Iterator<Item = (&TabFiles, &mut CatalogSearch)> {
        self.tabs_all_mut()
            .filter_map(|tab| Some((&tab.files, tab.catalog.as_mut()?)))
    }

    /// Matches a worker path to a tab's own path, resolving each candidate parent only once.
    pub fn matching_file<'a>(
        cwd: Option<&'a Path>,
        path: &'a Path,
    ) -> impl FnMut(&Path) -> bool + 'a {
        let mut folders = HashMap::new();
        let mut target_folder = None;
        move |file| {
            let joined;
            let file = match cwd {
                Some(cwd) if !file.is_absolute() => {
                    joined = cwd.join(file);
                    &joined
                }
                _ => file,
            };
            if file == path {
                return true;
            }
            let Some((name, other_name)) = file.file_name().zip(path.file_name()) else {
                return false;
            };
            if !same_file_name(name, other_name) {
                return false;
            }
            let Some((parent, other_parent)) = file.parent().zip(path.parent()) else {
                return false;
            };
            let target = target_folder.get_or_insert_with(|| resolved_folder(other_parent));
            let resolved = folders
                .entry(parent.to_path_buf())
                .or_insert_with(|| resolved_folder(parent));
            resolved == target
        }
    }

    /// The tabs of both sets whose folder is `folder`, compared by `same_folder`: after a move or
    /// an undo every tab of the folder gets its new list (ADR 0017 U9b, T172).
    pub fn tabs_of_folder_mut(&mut self, folder: &Path) -> impl Iterator<Item = &mut Tab> {
        self.tabs_all_mut().filter(move |tab| {
            tab.folder
                .as_deref()
                .is_some_and(|open| same_folder(open, folder))
        })
    }

    /// The folders to watch (ADR 0026 §3.2, T248): every tab's folder in tab order, the shown set
    /// first and then the hidden one (K-Q125), duplicates kept, leaving out tabs without a folder,
    /// tabs marked `unwatched`, and, with
    /// `except_drive` (a drive as `rawstride_ingest::drive_of` gives it, `"E:"`), every folder on that
    /// drive, since an eject is of the whole drive. No file access: it runs every frame during
    /// an import, and a network folder may be unreachable.
    pub fn folders_to_watch(&self, except_drive: Option<&str>) -> Vec<PathBuf> {
        self.tabs_all()
            .filter(|tab| !tab.unwatched)
            .filter_map(|tab| tab.folder.as_ref())
            .filter(|folder| {
                except_drive.is_none_or(|drive| {
                    drive_letter(folder).is_none_or(|letter| !same_drive(letter, drive))
                })
            })
            .cloned()
            .collect()
    }

    /// Notes on every tab of `folder` that its folder changed on disk (T248). Compared without
    /// file access (`same_folder_lexically`).
    pub fn note_changed_on_disk(&mut self, folder: &Path) {
        for tab in self.tabs_of_folder_lexically(folder) {
            tab.changed_on_disk = true;
        }
    }

    /// Notes on every tab of `folder` that its folder is not watched (T248). Compared without
    /// file access: an `Ended` usually means the drive is gone, and resolving the path could
    /// then hang the window.
    pub fn note_unwatched(&mut self, folder: &Path) {
        for tab in self.tabs_of_folder_lexically(folder) {
            tab.unwatched = true;
        }
    }

    /// The tabs of both sets whose folder is `folder`, without file access.
    fn tabs_of_folder_lexically(&mut self, folder: &Path) -> impl Iterator<Item = &mut Tab> {
        self.tabs_all_mut().filter(move |tab| {
            tab.folder
                .as_deref()
                .is_some_and(|open| same_folder_lexically(open, folder))
        })
    }

    /// The titles of the shown mode's tabs, in the tab row's order.
    pub fn titles(&self) -> Vec<String> {
        self.tabs
            .iter()
            .map(|tab| {
                if let Some(catalog) = &tab.catalog {
                    let kind = catalog.kind.shown(tab.meta_filter.rows());
                    return catalog_tab_title_text(&kind, tab.meta_filter.search());
                }
                tab.folder
                    .as_deref()
                    .and_then(|folder| folder.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .or_else(|| {
                        tab.folder
                            .as_deref()
                            .map(|folder| folder.display().to_string())
                    })
                    .unwrap_or_else(|| shell_text(ShellText::EmptyTab).to_string())
            })
            .collect()
    }
}

/// Whether the catalog folder `path` of the volume `volume_key` is the folder at `place` or lies
/// under it: whole parts of the path, without regard to letter case, as `at_or_under` compares
/// paths on a disk. The root of a disk (an empty `place.path`) is never a deleted folder.
fn in_place(volume_key: &str, path: &str, place: &CatalogPlace) -> bool {
    if volume_key != place.volume_key || place.path.is_empty() {
        return false;
    }
    let mut parts = path.split('\\');
    place.path.split('\\').all(|deleted| {
        parts
            .next()
            .is_some_and(|part| part.to_lowercase() == deleted.to_lowercase())
    })
}

/// Closes the tabs of one set that `closes` names, asked once for each in order, and keeps the
/// active tab active, or gives its place to the tab after it (the last when none is). A set left
/// without tabs gets one empty tab. Returns whether the active tab was closed.
fn close_tabs(
    tabs: &mut Vec<Tab>,
    active: &mut usize,
    closes: &mut dyn FnMut(&Tab) -> bool,
) -> bool {
    let mut index = 0;
    let mut closed_before = 0;
    let mut active_closed = false;
    tabs.retain(|tab| {
        let close = closes(tab);
        if close && index < *active {
            closed_before += 1;
        }
        active_closed |= close && index == *active;
        index += 1;
        !close
    });
    if tabs.is_empty() {
        tabs.push(Tab::default());
    }
    *active = active
        .saturating_sub(closed_before)
        .min(tabs.len().saturating_sub(1));
    active_closed
}

/// The one key of a folder after a folder change (`Tabs::folders_after_move`,
/// `Tabs::follow_folder_move`): made absolute (no disk access) and taken by `same_path_key`, so
/// two tabs on one folder in another letter case share it.
fn moved_folder_key(folder: &Path) -> Vec<String> {
    same_path_key(&std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf()))
}

/// Whether `a` and `b` name the same folder, however they are written (GR12): each is made
/// absolute and then resolved with `rawstride_ingest::resolve`, so case, trailing separators, `\\?\`
/// and `subst` drives do not matter. A path whose absolute or resolved form cannot be made is
/// compared as it is. Only the comparison uses the resolved forms; the tab keeps the path given.
pub fn same_folder(a: &Path, b: &Path) -> bool {
    resolved_folder(a) == resolved_folder(b)
}

/// Whether two file names are the same name: equal, or on Windows equal but for case. Two ASCII
/// names are compared without allocating (`Tabs::matching_file` runs for every file of every tab
/// on each filter-read answer); only a non-ASCII name is lower-cased.
fn same_file_name(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    if a == b {
        return true;
    }
    if !cfg!(windows) {
        return false;
    }
    if a.is_ascii() && b.is_ascii() {
        return a.eq_ignore_ascii_case(b);
    }
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

fn resolved_folder(path: &Path) -> PathBuf {
    std::path::absolute(path)
        .ok()
        .and_then(|absolute| rawstride_ingest::resolve(&absolute, "folder").ok())
        .unwrap_or_else(|| path.to_path_buf())
}

/// The drive letter of `path`, from the first component of its `std::path::absolute` form (no
/// disk access): `E:\` and `\\?\E:\` give `'E'`; a network path (`\\server\share`, `\\?\UNC\`)
/// or a path whose absolute form cannot be made gives `None`.
fn drive_letter(path: &Path) -> Option<char> {
    let absolute = std::path::absolute(path).ok()?;
    match absolute.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => Some(char::from(letter)),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the letter is the drive `drive` (`"E:"`, as `rawstride_ingest::drive_of` gives it),
/// ignoring case.
fn same_drive(letter: char, drive: &str) -> bool {
    let mut chars = drive.chars();
    matches!(
        (chars.next(), chars.next(), chars.next()),
        (Some(other), Some(':'), None) if other.eq_ignore_ascii_case(&letter)
    )
}

/// Whether `a` and `b` name the same folder without file access: both made absolute and compared
/// component by component as `path_starts_with` does, so a trailing separator or other case does
/// not matter, but a `subst` drive or a `\\?\` prefix does.
pub fn same_folder_lexically(a: &Path, b: &Path) -> bool {
    let a = std::path::absolute(a).unwrap_or_else(|_| a.to_path_buf());
    let b = std::path::absolute(b).unwrap_or_else(|_| b.to_path_buf());
    same_absolute_folder(&a, &b)
}

/// Whether two already absolute paths name the same folder, compared lexically (T415).
pub fn same_absolute_folder(a: &Path, b: &Path) -> bool {
    path_starts_with(a, b) && path_starts_with(b, a)
}

/// Whether `path` is `root` or inside it, compared as `path_starts_with` does (component by
/// component, other case equal on Windows), without file access (ADR 0026 F3, T250). T251 uses it
/// to hold back the listing of a tab inside an import's destination.
pub fn inside_lexically(path: &Path, root: &Path) -> bool {
    path_starts_with(path, root)
}

fn path_starts_with(path: &Path, root: &Path) -> bool {
    let path_components = normalized_components(path);
    let root_components = normalized_components(root);
    path_components.len() >= root_components.len()
        && path_components.iter().zip(root_components.iter()).all(
            |(path_component, root_component)| components_equal(*path_component, *root_component),
        )
}

fn normalized_components(path: &Path) -> Vec<Component<'_>> {
    let mut normalized = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(normalized.last(), Some(Component::Normal(_))) {
                    normalized.pop();
                } else if !normalized
                    .iter()
                    .any(|part| matches!(part, Component::RootDir))
                {
                    normalized.push(component);
                }
            }
            _ => normalized.push(component),
        }
    }
    normalized
}

fn components_equal(left: Component<'_>, right: Component<'_>) -> bool {
    #[cfg(windows)]
    {
        left.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&right.as_os_str().to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        left == right
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use rawstride_catalog::HitFlags;

    use super::*;
    use crate::catalog_tab::CatalogDetails;
    use crate::catalog_tab::{catalog_files_at_for_test, month_capture_row};
    use crate::meta_filter::{Field, ImageValues, Value};
    use crate::shell_text::sorting_text;
    use crate::sort::SortKey;
    use crate::tab_files::CatalogEntry;

    #[test]
    fn the_month_tab_title_follows_its_applied_capture_date_and_search() {
        let row = month_capture_row(2024, 3).unwrap();
        for (rows, search, title) in [
            (vec![row.clone()], "", "March 2024"),
            (vec![row], "alder", "March 2024: alder"),
            (vec![], "", "All Photos"),
            (vec![], "alder", "All Photos: alder"),
        ] {
            let mut tabs = Tabs::default();
            let mut filter = MetaFilter::default();
            filter.set_rows(rows);
            filter.set_search(search);
            tabs.open_catalog(
                CatalogKind::Month {
                    year: 2024,
                    month: 3,
                },
                Filter::default(),
                filter,
                SortOrder::default(),
                CatalogFiles::default(),
                (0, 0),
            )
            .unwrap();
            assert_eq!(tabs.titles()[tabs.active_index()], title);
        }
    }

    fn files(prefix: &str, count: usize) -> Vec<PathBuf> {
        (0..count)
            .map(|index| PathBuf::from(format!("{prefix}-{index}.arw")))
            .collect()
    }

    fn catalog_hits(paths: &[PathBuf]) -> CatalogFiles {
        let files = catalog_files_at_for_test(
            paths
                .iter()
                .map(|path| (path.clone(), "disk", "", true, CatalogEntry::default())),
        );
        CatalogFiles {
            files,
            ..CatalogFiles::default()
        }
    }

    fn seed_catalog_hits(tab: &mut Tab) {
        let catalog = tab.catalog.as_mut().unwrap();
        for path in tab.files.paths() {
            let mut values = ImageValues::new(path.file_name().unwrap().to_str().unwrap());
            values.set_exif(vec![(Field::Camera, Value::Text("Catalog camera".into()))]);
            values.set_iptc(vec![(Field::Title, Value::Text("fiskgjuse".into()))]);
            tab.filter_values.record_known(&path, values);
            catalog.detail_order.push_back(path.clone());
            catalog.details.insert(
                path,
                CatalogDetails {
                    rating: Rating {
                        stars: Some(4),
                        label: Some("Green".into()),
                    },
                    ..CatalogDetails::default()
                },
            );
        }
    }

    #[test]
    fn catalog_tab_keeps_positions_for_connected_and_offline_hits() {
        use crate::catalog_tab::offline_image_path;
        use crate::filter_values::ImagePosition;

        let paths = [
            crate::folder_on_letter('E', "photos").join("a.arw"),
            offline_image_path("disk", "photos", "b.arw"),
            offline_image_path("disk", "photos", "c.arw"),
        ];
        let positions = [
            ImagePosition::At {
                latitude: -33.5,
                longitude: 151.25,
            },
            ImagePosition::None,
            ImagePosition::Unreadable,
        ];
        let mut hits = catalog_hits(&paths);
        hits.files.catalog_folder_mut(1).unwrap().connected = false;
        for (index, position) in positions.into_iter().enumerate() {
            hits.files.catalog_entry_mut(index).unwrap().position = position;
        }
        let mut tabs = Tabs::default();
        tabs.open_catalog(
            CatalogKind::Search,
            Filter::default(),
            MetaFilter::default(),
            SortOrder::default(),
            hits,
            (0, 0),
        )
        .unwrap();

        let tab = tabs.active().unwrap();
        for (index, position) in positions.into_iter().enumerate() {
            assert_eq!(tab.files.catalog_entry(index).unwrap().position, position);
        }
    }

    #[test]
    fn catalog_tab_keeps_the_current_image_when_its_folder_moves() {
        let order = SortOrder {
            key: SortKey::Name,
            descending: false,
        };
        let hits = |folders: [&str; 2]| {
            let paths = folders.map(|folder| crate::folder_on_letter('E', folder).join("x.jpg"));
            let mut hits = catalog_hits(&paths);
            for (index, folder) in folders.into_iter().enumerate() {
                hits.files.catalog_folder_mut(index).unwrap().path = folder.into();
            }
            hits
        };

        for (to, new_folders) in [("New", [r"New\2024", "New"]), ("P", [r"P\2024", "P"])] {
            let mut tabs = Tabs::default();
            tabs.open_catalog(
                CatalogKind::Search,
                Filter::default(),
                MetaFilter::default(),
                order,
                hits([r"P\2024\2024", r"P\2024"]),
                (0, 0),
            )
            .unwrap();
            let tab = tabs.active_mut().unwrap();
            tab.current = 1;
            tab.catalog_folder_moved("disk", r"P\2024", to);
            assert!(tab.catalog.as_ref().unwrap().moved);
            tabs.set_catalog_files(0, order, hits(new_folders), (0, 0))
                .unwrap();
            let tab = tabs.active().unwrap();
            assert_eq!(tab.current, 1, "{to}");
            assert_eq!(
                tab.files.path(tab.current).unwrap(),
                crate::folder_on_letter('E', to).join("x.jpg")
            );
            assert!(!tab.catalog.as_ref().unwrap().moved);
        }
    }

    #[test]
    fn catalog_tab_shows_hits_and_replaces_them_while_keeping_its_view() {
        let mut tabs = Tabs::default();
        let paths = files("shoot", 3);
        let mut meta = MetaFilter::default();
        meta.set_search("  fiskgjuse   ");
        let filter = Filter {
            stars: crate::StarFilter::Stars(4),
            ..Filter::default()
        };
        let order = SortOrder {
            key: SortKey::Modified,
            descending: true,
        };

        tabs.open_catalog(
            CatalogKind::Search,
            filter,
            meta.clone(),
            order,
            catalog_hits(&paths),
            (2, 3),
        )
        .unwrap();
        assert_eq!(tabs.tabs().len(), 1);
        assert_eq!(tabs.active_index(), 0);
        let tab = tabs.active_mut().unwrap();
        assert!(tab.folder.is_none());
        assert_eq!(tab.visible, [0, 1, 2]);
        assert_eq!(tab.current, 0);
        assert_eq!(tab.mode, ViewMode::Grid);
        let catalog = tab.catalog.as_mut().unwrap();
        assert_eq!((catalog.not_connected, catalog.missing_hits), (2, 3));
        catalog.request = 9;
        catalog.answered = 8;
        catalog.error = Some("query failed".into());
        tab.current = 1;
        tab.mode = ViewMode::Loupe;
        tab.selection.all(&[1, 2]);
        tab.unplaced.push(paths[1].clone());
        tab.unread.push(paths[1].clone());
        tab.exports_hidden.insert(paths[1].clone());
        assert_eq!(tabs.titles(), ["Catalog: fiskgjuse"]);

        let replacement = [paths[2].clone(), paths[0].clone(), paths[1].clone()];
        tabs.set_catalog_files(0, order, catalog_hits(&replacement), (4, 5))
            .unwrap();
        let tab = tabs.active_mut().unwrap();
        assert_eq!(tab.current, 2);
        assert_eq!(tab.mode, ViewMode::Loupe);
        assert_eq!(tab.filter, filter);
        assert_eq!(tab.meta_filter, meta);
        assert_eq!(tab.selection, Selection::default());
        assert_eq!(tab.visible, [0, 1, 2]);
        assert!(tab.unplaced.is_empty() && tab.unread.is_empty() && tab.exports_hidden.is_empty());
        let catalog = tab.catalog.as_ref().unwrap();
        assert_eq!((catalog.request, catalog.answered), (9, 8));
        assert_eq!((catalog.not_connected, catalog.missing_hits), (4, 5));
        assert_eq!(catalog.error, None);
        tab.meta_filter.set_search(" \t ");
        assert_eq!(tabs.titles(), ["Catalog"]);

        tabs.set_catalog_files(0, order, catalog_hits(&replacement[..2]), (0, 0))
            .unwrap();
        let tab = tabs.active().unwrap();
        assert_eq!(tab.current, 0);
        assert!(
            !tab.catalog
                .as_ref()
                .unwrap()
                .details
                .contains_key(&paths[1])
        );
        assert!(tab.filter_values.values(&paths[1]).is_none());
    }

    /// A follow answer listing `names` on the offline disk `disk`, folder `photos` (T609).
    fn follow_hits(names: &[&str]) -> CatalogFiles {
        let rows: Vec<_> = names
            .iter()
            .map(|name| ("disk", "photos", *name, CatalogEntry::default()))
            .collect();
        CatalogFiles {
            files: crate::catalog_tab::catalog_files_for_test(&rows),
            ..CatalogFiles::default()
        }
    }

    fn follow_tabs(names: &[&str]) -> Tabs {
        let mut tabs = Tabs::default();
        tabs.open_catalog(
            CatalogKind::AllPhotos,
            Filter::default(),
            MetaFilter::default(),
            SortOrder::default(),
            follow_hits(names),
            (0, 0),
        )
        .unwrap();
        tabs
    }

    fn follow(tabs: &mut Tabs, answer: CatalogFiles, kept: &[HitKey]) -> FollowMerge {
        tabs.follow_catalog_files(0, answer, (0, 0), kept, true, &|_| None)
            .unwrap()
            .unwrap()
    }

    fn tab_names(tab: &Tab) -> Vec<String> {
        (0..tab.files.len())
            .map(|index| {
                tab.files
                    .catalog_identity(index)
                    .unwrap()
                    .file_name
                    .to_owned()
            })
            .collect()
    }

    fn photo(name: &str) -> PathBuf {
        crate::catalog_tab::offline_image_path("disk", "photos", name)
    }

    #[test]
    fn a_follow_merge_keeps_the_old_order_and_places_new_images_after_their_kept_predecessor() {
        let mut tabs = follow_tabs(&["a", "b", "c", "d"]);
        // The answer's own order differs; c left the catalog.
        let merged = follow(
            &mut tabs,
            follow_hits(&["n0", "d", "n1", "n2", "b", "a", "n3"]),
            &[],
        );
        let tab = tabs.active().unwrap();
        assert_eq!(
            tab_names(tab),
            ["n0", "a", "n3", "b", "d", "n1", "n2"],
            "kept images in their old order, new ones after their nearest kept predecessor, the \
             first at the start"
        );
        assert_eq!(
            merged,
            FollowMerge {
                changed: true,
                renamed: false
            }
        );
        assert_eq!(tab.visible, (0..7).collect::<Vec<_>>());
        // The same answer again changes nothing.
        let again = follow(
            &mut tabs,
            follow_hits(&["n0", "d", "n1", "n2", "b", "a", "n3"]),
            &[],
        );
        assert!(!again.changed);
        assert_eq!(
            tab_names(tabs.active().unwrap()),
            ["n0", "a", "n3", "b", "d", "n1", "n2"]
        );
    }

    #[test]
    fn a_follow_merge_remaps_the_marking_and_keeps_the_current_image_when_it_moved_index() {
        let mut tabs = follow_tabs(&["a", "b", "c", "d"]);
        let tab = tabs.active_mut().unwrap();
        tab.selection.click(1);
        tab.selection.all(&[1, 3]);
        tab.current = 2;
        let mut answer = follow_hits(&["x", "a", "b", "y", "c", "d"]);
        answer.files.catalog_entry_mut(2).unwrap().flags = HitFlags::new(false, false, true);
        follow(&mut tabs, answer, &[]);
        let tab = tabs.active().unwrap();
        assert_eq!(tab_names(tab), ["x", "a", "b", "y", "c", "d"]);
        assert_eq!(tab.files.path(tab.current), Some(photo("c")));
        assert_eq!(tab.selection.anchor(), Some(2));
        assert_eq!(tab.selection.marked_in(&tab.visible), [2, 5]);
        // A kept image takes the answer's entry.
        assert!(tab.files.catalog_entry(2).unwrap().flags.rejected());
    }

    #[test]
    fn a_follow_merge_drops_removed_images_and_their_values_as_a_delete_does() {
        let mut tabs = follow_tabs(&["a", "b", "c", "d"]);
        let tab = tabs.active_mut().unwrap();
        seed_catalog_hits(tab);
        tab.selection.all(&[1, 2]);
        tab.current = 2;
        tab.exports_hidden.insert(photo("c"));
        tab.capture.insert(photo("c"), None);
        tab.capture.insert(photo("a"), None);
        let search = tab.catalog.as_mut().unwrap();
        search.written.insert(photo("c"));
        search.missing.insert(photo("c"));
        search.absent_details.insert(HitKey {
            volume_key: "disk".into(),
            folder: "photos".into(),
            file_name: "q".into(),
        });
        let request = search.request;
        follow(&mut tabs, follow_hits(&["a", "b", "d"]), &[]);
        let tab = tabs.active().unwrap();
        assert_eq!(tab_names(tab), ["a", "b", "d"]);
        assert_eq!(
            tab.files.path(tab.current),
            Some(photo("d")),
            "the next kept image after the removed current one"
        );
        assert_eq!(tab.selection.marked_in(&tab.visible), [1]);
        assert!(tab.exports_hidden.is_empty());
        assert!(!tab.capture.embedded_read(&photo("c")));
        assert!(tab.capture.embedded_read(&photo("a")));
        assert!(tab.filter_values.values(&photo("c")).is_none());
        assert!(tab.filter_values.values(&photo("a")).is_some());
        let search = tab.catalog.as_ref().unwrap();
        assert!(!search.details.contains_key(&photo("c")));
        assert!(search.details.contains_key(&photo("a")));
        assert!(!search.detail_order.contains(&photo("c")));
        assert!(search.written.is_empty() && search.missing.is_empty());
        assert!(
            search.absent_details.is_empty(),
            "rows without details are asked again"
        );
        assert_eq!(search.request, request, "a follow raises no request");
        assert_eq!(
            search.labels.len(),
            1,
            "the labels are made again: {:?}",
            search.labels
        );
    }

    #[test]
    fn a_follow_merge_keeps_a_missing_image_the_answer_leaves_out() {
        let mut tabs = follow_tabs(&["a", "m", "b"]);
        tabs.active_mut().unwrap().current = 1;
        let kept = [HitKey {
            volume_key: "disk".into(),
            folder: "photos".into(),
            file_name: "m".into(),
        }];
        follow(&mut tabs, follow_hits(&["a", "b", "n"]), &kept);
        let tab = tabs.active().unwrap();
        assert_eq!(tab_names(tab), ["a", "m", "b", "n"]);
        assert_eq!(tab.files.path(tab.current), Some(photo("m")));
        assert!(tab.catalog.as_ref().unwrap().missing.contains(&photo("m")));
        // Not named again (no longer Missing, or gone from the catalog): it leaves.
        follow(&mut tabs, follow_hits(&["a", "b", "n"]), &[]);
        assert_eq!(tab_names(tabs.active().unwrap()), ["a", "b", "n"]);
        assert!(
            tabs.active()
                .unwrap()
                .catalog
                .as_ref()
                .unwrap()
                .missing
                .is_empty()
        );
    }

    #[test]
    fn a_follow_merge_matches_an_offline_image_whose_path_changed_by_identity() {
        let mut tabs = follow_tabs(&["a", "b"]);
        let tab = tabs.active_mut().unwrap();
        seed_catalog_hits(tab);
        tab.current = 1;
        tab.selection.all(&[1]);
        tab.catalog.as_mut().unwrap().written.insert(photo("b"));
        // The volume came back on E:.
        let connected = |name: &str| crate::folder_on_letter('E', "photos").join(name);
        let answer = CatalogFiles {
            files: catalog_files_at_for_test(["b", "a"].map(|name| {
                (
                    connected(name),
                    "disk",
                    "photos",
                    true,
                    CatalogEntry::default(),
                )
            })),
            ..CatalogFiles::default()
        };
        let merged = follow(&mut tabs, answer, &[]);
        assert!(merged.renamed && merged.changed);
        let tab = tabs.active().unwrap();
        assert_eq!(
            tab_names(tab),
            ["a", "b"],
            "matched by identity, old order kept"
        );
        assert_eq!(tab.files.path(tab.current), Some(connected("b")));
        assert!(!tab.files.is_offline_at(tab.current));
        assert_eq!(tab.selection.marked_in(&tab.visible), [1]);
        let search = tab.catalog.as_ref().unwrap();
        assert!(search.details.contains_key(&connected("a")));
        assert!(!search.details.contains_key(&photo("a")));
        assert!(search.written.contains(&connected("b")));
        assert!(search.detail_order.contains(&connected("b")));
    }

    #[test]
    fn catalog_tab_replaces_links_on_each_answer() {
        let link = |export: &str| rawstride_catalog::HitLink {
            link: rawstride_catalog::EditorLink {
                position: 0,
                program: "Editor".into(),
                edit_file: None,
                edit_mtime_ns: None,
                export_file: Some(export.into()),
                export_mtime_ns: None,
            },
            export_preserved: None,
        };
        let order = SortOrder::default();
        let mut tabs = Tabs::default();
        let paths = files("shoot", 2);
        let mut initial = catalog_hits(&paths);
        initial.links = HashMap::from([
            (paths[0].clone(), vec![link("first.jpg")]),
            (paths[1].clone(), vec![link("second.jpg")]),
        ]);
        let expected_initial = initial.links.clone();
        tabs.open_catalog(
            CatalogKind::Search,
            Filter::default(),
            MetaFilter::default(),
            order,
            initial,
            (0, 0),
        )
        .unwrap();
        assert_eq!(
            tabs.active().unwrap().catalog.as_ref().unwrap().links,
            expected_initial
        );

        let mut replacement = catalog_hits(&paths);
        let expected = HashMap::from([(paths[0].clone(), vec![link("changed.jpg")])]);
        replacement.links = expected.clone();
        tabs.set_catalog_files(0, order, replacement, (0, 0))
            .unwrap();
        assert_eq!(
            tabs.active().unwrap().catalog.as_ref().unwrap().links,
            expected
        );
    }

    #[test]
    fn folder_opening_and_catalog_ids_distinguish_catalog_tabs_from_empty_tabs() {
        let mut tabs = Tabs::default();
        let order = SortOrder::default();
        let paths = files("shoot", 1);
        let open = |tabs: &mut Tabs| {
            tabs.open_catalog(
                CatalogKind::Search,
                Filter::default(),
                MetaFilter::default(),
                order,
                catalog_hits(&paths),
                (0, 0),
            )
            .unwrap()
        };
        open(&mut tabs);
        let first = tabs.active().unwrap().catalog.as_ref().unwrap().id;
        tabs.open_new(PathBuf::from("shoot"), paths.clone(), 0)
            .unwrap();
        assert_eq!(tabs.active_index(), 1);
        assert_eq!(tabs.tabs().len(), 2);
        open(&mut tabs);
        assert_eq!(tabs.active_index(), 2);
        let second = tabs.active().unwrap().catalog.as_ref().unwrap().id;
        assert_ne!(first, second);
        tabs.set_catalog_files(2, order, catalog_hits(&paths), (0, 0))
            .unwrap();
        assert_eq!(tabs.active().unwrap().catalog.as_ref().unwrap().id, second);
        tabs.open_in_active(PathBuf::from("replacement"), paths.clone(), 0)
            .unwrap();
        assert!(tabs.active().unwrap().catalog.is_none());

        let mut tabs = Tabs::default();
        open(&mut tabs);
        tabs.close_active();
        assert_eq!(tabs.active(), Some(&Tab::default()));
        tabs.open_new(PathBuf::from("shoot"), paths, 0).unwrap();
        assert_eq!(tabs.tabs().len(), 1);
    }

    #[test]
    fn a_capture_write_updates_online_catalog_hits_and_reports_only_the_active_exif_filter() {
        use crate::filter_values::capture_seconds;
        use crate::meta_filter::{Condition, Row};

        let cwd = std::env::temp_dir();
        let relative = PathBuf::from("album/a.jpg");
        let absolute = cwd.join(&relative);
        let time = CaptureTime::parse("2024:04:15 10:00:00").unwrap();
        let date = Value::Date(capture_seconds(time.as_str()).unwrap());
        let mut filter = MetaFilter::default();
        filter.push(Row::new(Field::CaptureDate, Condition::AtLeast(0.0)).unwrap());

        let mut tabs = Tabs::default();
        tabs.open_in_active("folder".into(), vec![absolute.clone()], 0)
            .unwrap();
        tabs.active_mut().unwrap().meta_filter = filter.clone();
        tabs.record_capture(&absolute, None, None);
        tabs.record_xmp_captures(Some(&cwd), vec![(absolute.clone(), None)]);
        let folder_values = tabs.active().unwrap().filter_values.clone();

        for (path, meta_filter, offline) in [
            (&relative, filter.clone(), false),
            (&absolute, MetaFilter::default(), false),
            (&absolute, filter, true),
        ] {
            let mut hits = catalog_hits(std::slice::from_ref(path));
            if offline {
                hits.files.catalog_folder_mut(0).unwrap().connected = false;
            }
            tabs.open_catalog(
                CatalogKind::AllPhotos,
                Filter::default(),
                meta_filter,
                SortOrder::default(),
                hits,
                (1, 1),
            )
            .unwrap();
        }

        for tab in &mut tabs.tabs_mut()[1..] {
            seed_catalog_hits(tab);
        }
        assert!(!tabs.note_capture_written(Some(&cwd), &absolute, &time));
        for (index, path) in [(1, &relative), (2, &absolute), (3, &absolute)] {
            let tab = &tabs.tabs()[index];
            let known = &tab.catalog.as_ref().unwrap().details[path];
            let image = tab.filter_values.values(path).unwrap();
            let online = index != 3;
            assert_eq!(
                known.xmp_capture_time.as_deref(),
                online.then_some(time.as_str())
            );
            assert_eq!(image.value(Field::CaptureDate), online.then_some(&date));
        }
        assert!(tabs.activate(2));
        assert!(!tabs.note_capture_written(Some(&cwd), &absolute, &time));
        assert!(tabs.activate(0));
        assert!(!tabs.note_capture_written(Some(&cwd), &absolute, &time));
        assert_eq!(tabs.active().unwrap().filter_values, folder_values);
        assert!(tabs.activate(1));
        assert!(!tabs.note_capture_written(Some(&cwd), &cwd.join("absent.jpg"), &time));
        assert!(tabs.note_capture_written(Some(&cwd), &absolute, &time));
    }

    #[test]
    fn folder_sort_and_forget_leave_catalog_query_order_alone() {
        let mut tabs = Tabs::default();
        let mut paths = files("shoot", 2);
        paths.reverse();
        let order = SortOrder {
            key: SortKey::Rating,
            descending: true,
        };
        tabs.open_catalog(
            CatalogKind::Search,
            Filter::default(),
            MetaFilter::default(),
            order,
            catalog_hits(&paths),
            (0, 0),
        )
        .unwrap();
        assert_eq!(
            tabs.follow_sort(SortOrder::default(), true, &|_| None, &|_| None),
            SortFollow::Sorted
        );
        tabs.forget_sort();
        let tab = tabs.active().unwrap();
        assert_eq!(tab.sorted, Some(order));
        assert_eq!(tab.files.to_vec(), paths);
    }

    #[test]
    fn known_exif_survives_file_reads_and_written_iptc_can_change_filtering() {
        let mut tabs = Tabs::default();
        let paths = files("shoot", 2);
        let path = &paths[0];
        let mut meta = MetaFilter::default();
        meta.set_search("fiskgjuse");
        tabs.open_catalog(
            CatalogKind::Search,
            Filter::default(),
            meta,
            SortOrder::default(),
            catalog_hits(&paths),
            (0, 0),
        )
        .unwrap();
        let tab = tabs.active_mut().unwrap();
        seed_catalog_hits(tab);
        assert!(tab.filter_values.exif_wanted(&paths).is_empty());
        assert!(tab.filter_values.iptc_chunk(&paths, &|_| false).is_empty());
        let original = tab.filter_values.values(path).unwrap().clone();
        let exif = ExifSummary {
            model: Some("File camera".into()),
            ..ExifSummary::default()
        };
        tabs.record_capture(path, None, Some(&exif));
        tabs.record_xmp_captures(
            None,
            vec![(path.clone(), CaptureTime::parse("2024:02:03 04:05:06"))],
        );
        assert_eq!(
            tabs.active().unwrap().filter_values.values(path),
            Some(&original)
        );

        tabs.forget_iptc(None, path);
        let values = &mut tabs.active_mut().unwrap().filter_values;
        assert_eq!(
            values.iptc_chunk(&paths, &|_| false),
            std::slice::from_ref(path),
        );
        values.mark_in_flight(&vec![path.clone()]);
        let edited = rawstride_metadata::FilterValues {
            title: vec!["eagle".into()],
            ..rawstride_metadata::FilterValues::default()
        };
        tabs.record_iptc(None, path, Ok(&edited));
        let tab = tabs.active_mut().unwrap();
        assert_eq!(
            tab.filter_values.values(path).unwrap().value(Field::Title),
            Some(&Value::Text("eagle".into()))
        );
        assert!(tab.refilter(true, &|_| None, None));
        assert_eq!(tab.visible, [1]);
    }

    #[test]
    fn dropping_from_catalog_tabs_keeps_folder_listings_and_advances_the_current_image() {
        let mut tabs = Tabs::default();
        let parent = std::env::current_dir().unwrap();
        let paths = [
            parent.join("first.arw"),
            parent.join("second.arw"),
            parent.join("third.arw"),
        ];
        tabs.open_new(parent.clone(), paths.to_vec(), 0).unwrap();
        for _ in 0..2 {
            tabs.open_catalog(
                CatalogKind::Search,
                Filter::default(),
                MetaFilter::default(),
                SortOrder::default(),
                catalog_hits(&paths),
                (0, 0),
            )
            .unwrap();
        }
        for tab in &mut tabs.tabs_mut()[1..] {
            seed_catalog_hits(tab);
        }
        let tab = tabs.active_mut().unwrap();
        tab.current = 1;
        tab.selection.all(&[1, 2]);
        let moved = if cfg!(windows) {
            parent.canonicalize().unwrap().join("SECOND.ARW")
        } else {
            paths[1].clone()
        };
        assert!(
            tabs.drop_from_catalog_tabs(&[moved], true, &|_| None)
                .unwrap()
        );
        assert_eq!(tabs.tabs()[0].files.to_vec(), paths);
        for tab in &tabs.tabs()[1..] {
            assert_eq!(tab.files.to_vec(), [paths[0].clone(), paths[2].clone()]);
            assert!(
                !tab.catalog
                    .as_ref()
                    .unwrap()
                    .details
                    .contains_key(&paths[1])
            );
            assert!(tab.filter_values.values(&paths[1]).is_none());
        }
        let tab = tabs.active().unwrap();
        assert_eq!(tab.files.path(tab.current).unwrap(), paths[2]);
        assert_eq!(tab.selection.marked_in(&tab.visible), [1]);
        assert!(tabs.activate(0));
        assert!(
            !tabs
                .drop_from_catalog_tabs(&paths[..1], true, &|_| None)
                .unwrap()
        );
        assert_eq!(tabs.tabs()[1].files.to_vec(), [paths[2].clone()]);
        assert_eq!(tabs.tabs()[0].files.to_vec(), paths);
    }

    #[test]
    fn shown_total_excludes_hidden_exports() {
        let mut tab = Tab::default();
        tab.open(PathBuf::from("shoot"), files("shoot", 3), 0)
            .unwrap();
        tab.exports_hidden.insert(tab.files.path(1).unwrap());

        assert_eq!(tab.shown_total(), 2);
    }

    #[test]
    fn opening_a_folder_clears_the_hidden_exports_before_refiltering() {
        let folder = PathBuf::from("shoot");
        let files = files("shoot", 3);
        let mut tab = Tab::default();
        tab.open(folder.clone(), files.clone(), 0).unwrap();
        tab.exports_hidden.insert(files[1].clone());

        tab.open(folder, files, 1).unwrap();

        assert!(tab.exports_hidden.is_empty());
        assert_eq!(tab.visible, [0, 1, 2]);
        assert_eq!(tab.current, 1);
    }

    #[test]
    fn starts_with_one_empty_tab_and_opens_in_active() {
        let mut tabs = Tabs::default();
        assert_eq!(tabs.tabs(), &[Tab::default()]);

        tabs.open_in_active(PathBuf::from("first"), files("first", 3), 2)
            .unwrap();
        let tab = tabs.active().expect("active tab exists");
        assert_eq!(tab.folder, Some(PathBuf::from("first")));
        assert_eq!(tab.current, 2);
        assert_eq!(tabs.tabs().len(), 1);
    }

    #[test]
    fn opens_new_tabs_and_reuses_an_already_open_folder() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), files("first", 2), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("second"), files("second", 3), 1)
            .unwrap();
        assert_eq!(tabs.active_index(), 1);
        assert_eq!(tabs.tabs().len(), 2);

        tabs.open_new(PathBuf::from("first"), files("updated", 4), 3)
            .unwrap();
        assert_eq!(tabs.active_index(), 0);
        assert_eq!(tabs.tabs().len(), 2);
        assert_eq!(
            tabs.active().and_then(|tab| tab.files.path(0)),
            Some(PathBuf::from("updated-0.arw"))
        );
        assert_eq!(tabs.active().map(|tab| tab.current), Some(3));
    }

    #[test]
    fn a_new_tab_fills_an_empty_active_tab_first() {
        let mut tabs = Tabs::default();
        tabs.open_new(PathBuf::from("first"), files("first", 2), 0)
            .unwrap();
        assert_eq!(tabs.tabs().len(), 1, "the empty start tab is filled");
        tabs.open_new(PathBuf::from("second"), files("second", 2), 0)
            .unwrap();
        assert_eq!(tabs.tabs().len(), 2);
        assert_eq!(tabs.active_index(), 1);
        tabs.close_active();
        tabs.close_active();
        assert_eq!(tabs.titles(), vec!["Empty"]);
        tabs.open_new(PathBuf::from("third"), files("third", 1), 0)
            .unwrap();
        assert_eq!(tabs.titles(), vec!["third"]);
    }

    #[test]
    fn next_and_previous_wrap_and_activation_checks_the_index() {
        let mut tabs = Tabs::default();
        // Fill the start tab first: `open_new` would otherwise reuse it (it is empty).
        tabs.open_in_active(PathBuf::from("first"), files("first", 1), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("second"), files("second", 1), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("third"), files("third", 1), 0)
            .unwrap();
        assert!(tabs.activate(0));
        tabs.previous();
        assert_eq!(tabs.active_index(), 2);
        tabs.next();
        assert_eq!(tabs.active_index(), 0);
        assert!(!tabs.activate(3));
        assert_eq!(tabs.active_index(), 0);
    }

    #[test]
    fn closing_last_tab_leaves_it_empty() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), files("first", 2), 1)
            .unwrap();
        tabs.close_active();
        assert_eq!(tabs.tabs(), &[Tab::default()]);
        assert_eq!(tabs.titles(), vec!["Empty"]);
    }

    #[test]
    fn closing_a_middle_tab_activates_the_next_tab_at_its_index() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), files("first", 1), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("middle"), files("middle", 1), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("last"), files("last", 1), 0)
            .unwrap();
        assert!(tabs.activate(1));
        tabs.close_active();
        assert_eq!(tabs.active_index(), 1);
        assert_eq!(
            tabs.active().and_then(|tab| tab.folder.as_deref()),
            Some(std::path::Path::new("last"))
        );
        assert_eq!(tabs.tabs().len(), 2);
    }

    #[test]
    fn each_tab_remembers_its_current_image_and_titles() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), files("first", 3), 0)
            .unwrap();
        tabs.set_current(2);
        tabs.set_mode(ViewMode::Loupe);
        tabs.open_new(PathBuf::from("second"), files("second", 4), 1)
            .unwrap();
        tabs.set_current(3);
        assert_eq!(tabs.active().map(|tab| tab.mode), Some(ViewMode::Grid));
        assert_eq!(tabs.titles(), vec!["first", "second"]);
        tabs.previous();
        assert_eq!(tabs.active().map(|tab| tab.current), Some(2));
        assert_eq!(tabs.active().map(|tab| tab.mode), Some(ViewMode::Loupe));
        tabs.next();
        assert_eq!(tabs.active().map(|tab| tab.current), Some(3));
        assert_eq!(tabs.active().map(|tab| tab.mode), Some(ViewMode::Grid));

        tabs.close_active();
        assert_eq!(tabs.titles(), vec!["first"]);
        tabs.close_active();
        assert_eq!(tabs.titles(), vec!["Empty"]);
    }

    #[test]
    fn clear_inside_clears_root_and_subfolders_but_not_similar_names() {
        let root = PathBuf::from(r"E:\DCIM");
        let mut tabs = Tabs::default();
        tabs.open_in_active(root.clone(), files("root", 1), 0)
            .unwrap();
        tabs.open_new(root.join("100TEST"), files("nested", 1), 0)
            .unwrap();
        tabs.open_new(PathBuf::from(r"E:\DCIM2"), files("similar", 1), 0)
            .unwrap();
        assert!(tabs.activate(1));

        assert!(tabs.clear_inside(&root));

        assert_eq!(tabs.tabs()[0], Tab::default());
        assert_eq!(tabs.tabs()[1], Tab::default());
        assert_eq!(tabs.tabs()[2].folder, Some(PathBuf::from(r"E:\DCIM2")));
        assert_eq!(tabs.active_index(), 1);
    }

    #[test]
    fn clear_inside_uses_lexical_parent_components_without_file_access() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(
            PathBuf::from("card").join("..").join("other"),
            files("other", 1),
            0,
        )
        .unwrap();

        assert!(!tabs.clear_inside(Path::new("card")));
        let expected = PathBuf::from("card").join("..").join("other");
        assert_eq!(
            tabs.active().and_then(|tab| tab.folder.as_deref()),
            Some(expected.as_path())
        );
    }

    fn unrated() -> Filter {
        Filter {
            stars: crate::filter::StarFilter::Unrated,
            condition: crate::filter::StarCondition::AtLeast,
            label: crate::filter::LabelFilter::all(),
        }
    }

    fn red() -> Filter {
        Filter {
            stars: crate::filter::StarFilter::All,
            condition: crate::filter::StarCondition::AtLeast,
            label: crate::filter::LabelFilter::only(crate::filter::LabelChoice::Label("Red")),
        }
    }

    #[test]
    fn a_new_tab_and_tab_open_start_without_a_filter() {
        let mut tabs = Tabs::default();
        assert_eq!(tabs.active().map(|tab| tab.filter), Some(Filter::default()));

        tabs.open_in_active(PathBuf::from("first"), files("first", 2), 0)
            .unwrap();
        assert_eq!(tabs.active().map(|tab| tab.filter), Some(Filter::default()));

        tabs.set_filter(unrated());
        assert_eq!(tabs.active().map(|tab| tab.filter), Some(unrated()));
        // Opening a folder again in the same tab (a refresh) resets the filter (Q1).
        tabs.open_in_active(PathBuf::from("first"), files("first", 2), 0)
            .unwrap();
        assert_eq!(tabs.active().map(|tab| tab.filter), Some(Filter::default()));

        tabs.set_filter(unrated());
        // `open_new` on a folder that is already open refreshes that tab.
        tabs.open_new(PathBuf::from("first"), files("first", 3), 0)
            .unwrap();
        assert_eq!(tabs.active().map(|tab| tab.filter), Some(Filter::default()));

        tabs.open_new(PathBuf::from("second"), files("second", 1), 0)
            .unwrap();
        assert_eq!(tabs.active_index(), 1);
        assert_eq!(tabs.active().map(|tab| tab.filter), Some(Filter::default()));
    }

    #[test]
    fn set_filter_changes_only_the_active_tab() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), files("first", 1), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("second"), files("second", 1), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("third"), files("third", 1), 0)
            .unwrap();
        assert!(tabs.activate(1));

        tabs.set_filter(red());

        let filters: Vec<Filter> = tabs.tabs().iter().map(|tab| tab.filter).collect();
        assert_eq!(filters, vec![Filter::default(), red(), Filter::default()]);
    }

    #[test]
    fn two_tabs_keep_different_filters_across_next_and_previous() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), files("first", 1), 0)
            .unwrap();
        tabs.set_filter(unrated());
        tabs.open_new(PathBuf::from("second"), files("second", 1), 0)
            .unwrap();
        tabs.set_filter(red());

        tabs.previous();
        assert_eq!(tabs.active_index(), 0);
        assert_eq!(tabs.active().map(|tab| tab.filter), Some(unrated()));
        tabs.next();
        assert_eq!(tabs.active_index(), 1);
        assert_eq!(tabs.active().map(|tab| tab.filter), Some(red()));
        tabs.next();
        assert_eq!(tabs.active().map(|tab| tab.filter), Some(unrated()));
    }

    #[test]
    fn tab_open_clears_the_selection_and_active_mut_changes_only_the_active_tab() {
        let mut tabs = Tabs::default();
        assert_eq!(
            tabs.active().map(|tab| tab.selection.clone()),
            Some(Selection::default())
        );
        tabs.open_in_active(PathBuf::from("first"), files("first", 4), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("second"), files("second", 4), 0)
            .unwrap();

        if let Some(tab) = tabs.active_mut() {
            tab.selection.ctrl_click(1, 3);
        }
        assert_eq!(tabs.active().map(|tab| tab.selection.count()), Some(2));
        assert_eq!(tabs.tabs()[0].selection, Selection::default());

        // Opening the folder again (a refresh) clears the marking and the anchor.
        tabs.open_new(PathBuf::from("second"), files("second", 4), 0)
            .unwrap();
        let selection = tabs.active().map(|tab| tab.selection.clone());
        assert_eq!(selection, Some(Selection::default()));
        assert_eq!(selection.and_then(|selection| selection.anchor()), None);
    }

    #[cfg(windows)]
    #[test]
    fn clear_inside_compares_path_components_without_case_on_windows() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from(r"e:\dcim\100test"), files("nested", 1), 0)
            .unwrap();

        assert!(tabs.clear_inside(Path::new(r"E:\DCIM")));
        assert_eq!(tabs.tabs(), &[Tab::default()]);
    }

    /// A temporary folder made by the test, removed when dropped.
    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("rawstride-tabs-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("Foto")).expect("temporary folder is made");
            Self(root)
        }

        fn foto(&self) -> PathBuf {
            self.0.join("Foto")
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Opens `first` in the start tab, `other` in a second tab and then `again` with `open_new`.
    fn open_twice(first: &Path, again: &Path) -> Tabs {
        let mut tabs = Tabs::default();
        tabs.open_in_active(first.to_path_buf(), files("first", 2), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("other"), files("other", 1), 0)
            .unwrap();
        tabs.open_new(again.to_path_buf(), files("again", 3), 2)
            .unwrap();
        tabs
    }

    #[cfg(windows)]
    #[test]
    fn the_same_folder_in_other_letter_case_opens_in_one_tab() {
        let temp = TempFolder::new("case");
        let first = temp.foto();
        let again = PathBuf::from(first.to_string_lossy().to_uppercase());
        assert_ne!(first, again);

        let tabs = open_twice(&first, &again);

        assert_eq!(tabs.tabs().len(), 2);
        assert_eq!(tabs.active_index(), 0, "the first tab is active");
        // The tab keeps the path given the second time (point 2), not the resolved form.
        assert_eq!(tabs.tabs()[0].folder, Some(again));
        assert_eq!(tabs.tabs()[0].current, 2);
        assert_eq!(
            tabs.tabs()[0].files.path(0),
            Some(PathBuf::from("again-0.arw"))
        );
    }

    #[test]
    fn the_same_folder_with_a_trailing_separator_opens_in_one_tab() {
        let temp = TempFolder::new("trailing");
        let first = temp.foto();
        let again = PathBuf::from(format!("{}{}", first.display(), std::path::MAIN_SEPARATOR));
        assert_ne!(first.as_os_str(), again.as_os_str());

        let tabs = open_twice(&first, &again);

        assert_eq!(tabs.tabs().len(), 2);
        assert_eq!(tabs.active_index(), 0);
        assert_eq!(tabs.tabs()[0].folder, Some(again));
    }

    #[test]
    fn absolute_folder_comparison_accepts_other_spellings_but_excludes_subfolders() {
        let folder = std::env::temp_dir().join("rawstride-t415").join("Photos");
        let trailing = PathBuf::from(format!("{}{}", folder.display(), std::path::MAIN_SEPARATOR));
        assert!(same_absolute_folder(&folder, &trailing));
        #[cfg(windows)]
        {
            let uppercase = PathBuf::from(folder.to_string_lossy().to_ascii_uppercase());
            assert!(same_absolute_folder(&folder, &uppercase));
        }
        let child = folder.join("Child");
        assert!(!same_absolute_folder(&folder, &child));
        assert!(!same_absolute_folder(&child, &folder));
    }

    /// The relative path is made from the current directory without changing it: changing the
    /// current directory would affect the other tests running at the same time, and writing a
    /// folder there would write into the source tree. `cargo test` runs this test in the crate's
    /// folder, so its existing `src` folder is used, read only.
    #[test]
    fn a_relative_path_to_an_open_folder_opens_in_one_tab() {
        let current = std::env::current_dir().expect("current directory is known");
        let relative = PathBuf::from("src");
        let absolute = current.join(&relative);
        assert!(absolute.is_dir(), "the test runs in the crate's folder");

        let tabs = open_twice(&absolute, &relative);

        assert_eq!(tabs.tabs().len(), 2);
        assert_eq!(tabs.active_index(), 0);
        assert_eq!(tabs.tabs()[0].folder, Some(relative));
    }

    #[test]
    fn two_different_folders_open_in_two_tabs() {
        let temp = TempFolder::new("different");
        let first = temp.foto();
        let second = temp.0.join("Other");
        std::fs::create_dir_all(&second).expect("second folder is made");

        let mut tabs = Tabs::default();
        tabs.open_new(first.clone(), files("first", 1), 0).unwrap();
        tabs.open_new(second.clone(), files("second", 1), 0)
            .unwrap();

        assert_eq!(tabs.tabs().len(), 2);
        assert_eq!(tabs.active_index(), 1);
        assert_eq!(tabs.tabs()[0].folder, Some(first));
        assert_eq!(tabs.tabs()[1].folder, Some(second));
    }

    #[test]
    fn a_folder_that_does_not_exist_compared_with_itself_opens_in_one_tab() {
        let temp = TempFolder::new("missing");
        let missing = temp.0.join("missing").join("Foto");
        assert!(!missing.exists());

        let tabs = open_twice(&missing, &missing);
        assert_eq!(tabs.tabs().len(), 2);
        assert_eq!(tabs.active_index(), 0);
        assert_eq!(tabs.tabs()[0].folder, Some(missing));

        // `rawstride_ingest::resolve` refuses a path with `..` (kept by `absolute` outside Windows); such a
        // path is then compared as it is.
        let parent = temp.0.join("missing").join("..").join("gone");
        assert!(same_folder(&parent, &parent));
    }

    /// After a move every tab of the folder gets its new list (ADR 0017 U9b, T172): two tabs of
    /// one folder, one with a trailing separator, are found, and a third of another folder is not.
    #[test]
    fn tabs_of_folder_mut_finds_both_tabs_of_a_folder_and_not_a_third() {
        let temp = TempFolder::new("of-folder");
        let foto = temp.foto();
        let other = temp.0.join("Other");
        std::fs::create_dir_all(&other).expect("other folder is made");
        let again = PathBuf::from(format!("{}{}", foto.display(), std::path::MAIN_SEPARATOR));

        let mut tabs = Tabs::default();
        tabs.open_in_active(foto.clone(), files("first", 2), 0)
            .unwrap();
        tabs.open_new(other.clone(), files("other", 1), 0).unwrap();
        // `open_new` would activate the first tab again; a third tab is opened in place.
        tabs.open_new(temp.0.join("third"), files("third", 1), 0)
            .unwrap();
        tabs.open_in_active(again.clone(), files("again", 3), 0)
            .unwrap();
        assert_eq!(tabs.tabs().len(), 3);

        let found: Vec<Option<PathBuf>> = tabs
            .tabs_of_folder_mut(&foto)
            .map(|tab| tab.folder.clone())
            .collect();
        assert_eq!(found, vec![Some(foto.clone()), Some(again)]);

        // The tabs are changed in place.
        for tab in tabs.tabs_of_folder_mut(&foto) {
            tab.current = 1;
        }
        let currents: Vec<usize> = tabs.tabs().iter().map(|tab| tab.current).collect();
        assert_eq!(currents, vec![1, 0, 1]);
        assert_eq!(tabs.tabs_of_folder_mut(&temp.0.join("none")).count(), 0);
    }

    // --- the folder watcher's notes (ADR 0026 F2, T248) ---

    /// One tab per written folder, opened without `open_new` so nothing is read from disk (a
    /// network path or a drive that does not exist must not be resolved).
    fn tabs_on(folders: &[PathBuf]) -> Tabs {
        Tabs {
            tabs: folders
                .iter()
                .map(|folder| {
                    let mut tab = Tab::default();
                    tab.open(folder.clone(), Vec::new(), 0).unwrap();
                    tab
                })
                .collect(),
            ..Tabs::default()
        }
    }

    #[test]
    fn folders_to_watch_gives_the_folders_in_order_without_empty_or_unwatched_tabs() {
        let base = std::env::temp_dir().join("rawstride-watch-order");
        let (first, cleared, unwatched, last) = (
            base.join("First"),
            base.join("Cleared"),
            base.join("Unwatched"),
            base.join("Last"),
        );
        let mut tabs = tabs_on(&[
            first.clone(),
            cleared.clone(),
            unwatched.clone(),
            last.clone(),
            first.clone(),
        ]);
        tabs.clear_inside(&cleared);
        tabs.note_unwatched(&unwatched);

        assert_eq!(tabs.tabs().len(), 5);
        assert_eq!(tabs.tabs()[1].folder, None);
        // Duplicates are kept (`FolderWatcher::set_folders` collapses them).
        assert_eq!(
            tabs.folders_to_watch(None),
            vec![first.clone(), last, first]
        );
    }

    #[cfg(windows)]
    #[test]
    fn folders_to_watch_leaves_out_every_folder_on_the_ejected_drive_without_file_access() {
        let on_card = [r"E:\", r"E:\DCIM", r"e:\PRIVATE", r"\\?\E:\DCIM"];
        let kept = [
            r"D:\Photos",
            r"\\server\share\photos",
            r"\\?\UNC\server\share\photos",
        ];
        let folders: Vec<PathBuf> = on_card
            .iter()
            .chain(kept.iter())
            .map(PathBuf::from)
            .collect();
        let tabs = tabs_on(&folders);

        assert_eq!(tabs.folders_to_watch(None), folders);
        let expected: Vec<PathBuf> = kept.iter().map(PathBuf::from).collect();
        assert_eq!(tabs.folders_to_watch(Some("E:")), expected);
        assert_eq!(tabs.folders_to_watch(Some("e:")), expected);
    }

    #[cfg(windows)]
    #[test]
    fn folders_to_watch_leaves_out_a_real_folder_on_the_drive_also_in_its_canonical_form() {
        let temp = TempFolder::new("watch-drive");
        let foto = temp.foto();
        let canonical = std::fs::canonicalize(&foto).expect("the folder exists");
        assert!(canonical.to_string_lossy().starts_with(r"\\?\"));
        let drive = rawstride_ingest::drive_of(&foto).expect("the temporary folder is on a drive");
        let tabs = tabs_on(&[foto.clone(), canonical.clone()]);

        assert_eq!(tabs.folders_to_watch(None), vec![foto, canonical]);
        assert_eq!(tabs.folders_to_watch(Some(&drive)), Vec::<PathBuf>::new());
    }

    #[test]
    fn the_notes_are_set_on_every_tab_of_the_folder_and_on_no_other() {
        let base = std::env::temp_dir().join("rawstride-watch-notes");
        let shoot = base.join("Shoot");
        let trailing = PathBuf::from(format!("{}{}", shoot.display(), std::path::MAIN_SEPARATOR));
        let mut folders = vec![
            shoot.clone(),
            trailing.clone(),
            shoot.join("Sub"),
            base.join("Shoot2"),
        ];
        #[cfg(windows)]
        folders.push(PathBuf::from(shoot.to_string_lossy().to_uppercase()));
        let marked = |tabs: &Tabs, note: fn(&Tab) -> bool| -> Vec<bool> {
            tabs.tabs().iter().map(note).collect()
        };
        let mut expected = vec![true, true, false, false];
        #[cfg(windows)]
        expected.push(true);

        let mut tabs = tabs_on(&folders);
        tabs.note_changed_on_disk(&shoot);
        assert_eq!(marked(&tabs, |tab| tab.changed_on_disk), expected);
        assert!(tabs.tabs().iter().all(|tab| !tab.unwatched));

        let mut tabs = tabs_on(&folders);
        tabs.note_unwatched(&trailing);
        assert_eq!(marked(&tabs, |tab| tab.unwatched), expected);
        assert!(tabs.tabs().iter().all(|tab| !tab.changed_on_disk));

        #[cfg(windows)]
        {
            let mut tabs = tabs_on(&folders);
            tabs.note_unwatched(Path::new(&shoot.to_string_lossy().to_lowercase()));
            assert_eq!(marked(&tabs, |tab| tab.unwatched), expected);
        }
    }

    #[test]
    fn opening_a_tab_again_clears_its_notes_and_watches_its_folder_again() {
        let folder = std::env::temp_dir().join("rawstride-watch-again");
        let mut tabs = tabs_on(std::slice::from_ref(&folder));
        tabs.note_changed_on_disk(&folder);
        tabs.note_unwatched(&folder);
        assert!(
            tabs.active()
                .is_some_and(|tab| tab.changed_on_disk && tab.unwatched)
        );
        assert_eq!(tabs.folders_to_watch(None), Vec::<PathBuf>::new());

        tabs.open_in_active(folder.clone(), files("again", 1), 0)
            .unwrap();

        assert!(
            tabs.active()
                .is_some_and(|tab| !tab.changed_on_disk && !tab.unwatched)
        );
        assert_eq!(tabs.folders_to_watch(None), vec![folder]);
    }

    #[test]
    fn clear_inside_leaves_a_tab_without_notes() {
        let folder = std::env::temp_dir().join("rawstride-watch-clear");
        let mut tabs = tabs_on(std::slice::from_ref(&folder));
        tabs.note_changed_on_disk(&folder);
        tabs.note_unwatched(&folder);

        assert!(tabs.clear_inside(&folder));

        assert_eq!(tabs.tabs(), &[Tab::default()]);
        assert!(
            tabs.active()
                .is_some_and(|tab| !tab.changed_on_disk && !tab.unwatched)
        );
    }

    // --- the sort order (ADR 0017 U14, T138) ---

    fn by(key: SortKey, descending: bool) -> SortOrder {
        SortOrder { key, descending }
    }

    fn no_time(_: &Path) -> Option<SystemTime> {
        None
    }

    fn no_rating(_: &Path) -> Option<Rating> {
        None
    }

    fn named(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    fn file_names(tab: &Tab) -> Vec<String> {
        tab.files
            .paths()
            .map(|path| path.display().to_string())
            .collect()
    }

    fn stars(stars: i8) -> Rating {
        Rating {
            stars: Some(stars),
            label: None,
        }
    }

    #[test]
    fn filter_values_follow_matching_tabs_and_resolved_paths() {
        use crate::meta_filter::{Field, Group, Value};
        let cwd = Path::new("C:/photos");
        let file = PathBuf::from("album/a.jpg");
        let resolved = cwd.join(&file);
        let mut tabs = Tabs::default();
        tabs.open_in_active("one".into(), vec![file.clone()], 0)
            .unwrap();
        tabs.open_new("two".into(), vec![file.clone(), resolved.clone()], 0)
            .unwrap();
        tabs.open_new("three".into(), vec!["other.jpg".into()], 0)
            .unwrap();
        let summary = ExifSummary {
            model: Some("Camera".into()),
            ..Default::default()
        };
        tabs.record_capture(&file, None, Some(&summary));
        tabs.record_xmp_captures(Some(cwd), vec![(resolved.clone(), None)]);
        for tab in &mut tabs.tabs {
            tab.filter_values.mark_in_flight(&tab.files);
        }
        tabs.record_iptc(
            Some(cwd),
            &resolved,
            Ok(&rawstride_metadata::FilterValues::default()),
        );
        for tab in tabs.tabs().iter().take(2) {
            let image = tab.filter_values.values(&file).unwrap();
            assert_eq!(
                image.value(Field::Camera),
                Some(&Value::Text("Camera".into()))
            );
            assert!(image.is_read(Group::Iptc));
        }
        assert!(
            tabs.tabs()[1]
                .filter_values
                .values(&resolved)
                .unwrap()
                .is_read(Group::Iptc)
        );
        assert!(active(&tabs).filter_values.values(&file).is_none());
        assert_eq!(
            active(&tabs)
                .filter_values
                .counts(Group::Iptc, &active(&tabs).files),
            (0, 1, 0)
        );
        tabs.forget_iptc(Some(cwd), &resolved);
        for tab in tabs.tabs().iter().take(2) {
            assert_eq!(
                tab.filter_values.iptc_chunk(&tab.files, &|_| false),
                tab.files.to_vec()
            );
        }
    }

    #[test]
    fn xmp_capture_reaches_absolute_and_relative_paths_in_every_matching_tab() {
        use crate::meta_filter::{Condition, Field, Row, Value};

        let cwd = std::env::temp_dir();
        let relative = PathBuf::from("album/a.jpg");
        let absolute = cwd.join(&relative);
        let other = PathBuf::from("other.jpg");
        let mut tabs = Tabs::default();
        tabs.open_in_active("one".into(), vec![relative.clone()], 0)
            .unwrap();
        tabs.open_new("two".into(), vec![absolute.clone()], 0)
            .unwrap();
        tabs.open_new("three".into(), vec![other.clone()], 0)
            .unwrap();
        for tab in &mut tabs.tabs {
            tab.meta_filter
                .push(Row::new(Field::CaptureDate, Condition::AtLeast(0.0)).unwrap());
        }
        let time = CaptureTime::parse("2026:11:29 10:00:00");
        tabs.record_capture(&relative, None, None);
        tabs.record_capture(&absolute, None, None);
        assert!(!tabs.record_xmp_captures(Some(&cwd), vec![(absolute.clone(), time.clone())]));
        for (tab, path) in tabs.tabs().iter().zip([&relative, &absolute]) {
            assert!(tab.capture.is_read(path));
            assert_eq!(tab.capture.get(path), time.as_ref());
            let image = tab.filter_values.values(path).unwrap();
            assert!(image.is_read(Group::Exif));
            assert!(matches!(
                image.value(Field::CaptureDate),
                Some(Value::Date(_))
            ));
        }
        assert!(tabs.activate(0));
        assert!(tabs.record_xmp_captures(Some(&cwd), vec![(absolute.clone(), time)]));
        assert!(tabs.record_xmp_captures(Some(&cwd), vec![(relative.clone(), None)]));
        assert!(active(&tabs).capture.is_read(&relative));
        assert_eq!(active(&tabs).capture.get(&relative), None);
        let image = active(&tabs).filter_values.values(&relative).unwrap();
        assert_eq!(image.value(Field::CaptureDate), None);
        tabs.active_mut().unwrap().meta_filter.set_rows(Vec::new());
        assert!(!tabs.record_xmp_captures(Some(&cwd), vec![(absolute, None)]));
    }

    #[test]
    fn xmp_capture_batch_delivers_named_files_and_keeps_the_last_read_per_path() {
        use crate::meta_filter::{Condition, Field, Row};

        let cwd = std::env::temp_dir();
        let relative = named(&["album/a.jpg", "album/b.jpg", "album/c.jpg"]);
        let absolute: Vec<_> = relative.iter().map(|path| cwd.join(path)).collect();
        let mut tabs = Tabs::default();
        tabs.open_in_active("relative".into(), relative.clone(), 0)
            .unwrap();
        tabs.open_new("absolute".into(), absolute.clone(), 0)
            .unwrap();
        tabs.active_mut()
            .unwrap()
            .meta_filter
            .push(Row::new(Field::CaptureDate, Condition::AtLeast(0.0)).unwrap());
        for path in relative.iter().chain(&absolute) {
            tabs.record_capture(path, None, None);
        }

        let old = CaptureTime::parse("2026:11:28 10:00:00");
        let corrected = CaptureTime::parse("2026:11:29 10:00:00");
        assert!(tabs.record_xmp_captures(
            Some(&cwd),
            vec![
                (absolute[0].clone(), old),
                (relative[1].clone(), corrected.clone()),
                (absolute[1].clone(), None),
                (absolute[0].clone(), corrected.clone()),
            ],
        ));
        for (tab, files) in tabs.tabs().iter().zip([relative, absolute]) {
            assert_eq!(tab.capture.get(&files[0]), corrected.as_ref());
            assert_eq!(tab.capture.get(&files[1]), None);
            for path in &files[..2] {
                assert!(tab.capture.is_read(path));
                assert!(tab.filter_values.values(path).unwrap().is_read(Group::Exif));
            }
            assert!(!tab.capture.is_read(&files[2]));
            assert!(
                !tab.filter_values
                    .values(&files[2])
                    .unwrap()
                    .is_read(Group::Exif)
            );
        }
    }

    #[test]
    fn relist_drops_removed_values_and_open_resets_the_filter() {
        let files = named(&["a.jpg", "b.jpg"]);
        let mut tab = Tab::default();
        tab.open("folder".into(), files.clone(), 0).unwrap();
        tab.meta_filter.set_search("needle");
        for file in &files {
            tab.filter_values.record_exif(file, None);
        }
        tab.relist(
            files[..1].to_vec(),
            None,
            &|_| false,
            by(SortKey::Name, false),
            true,
            &no_rating,
            &no_time,
        )
        .unwrap();
        assert!(tab.filter_values.values(&files[0]).is_some());
        assert!(tab.filter_values.values(&files[1]).is_none());
        assert!(tab.meta_filter.is_active());
        tab.open("folder".into(), files.clone(), 0).unwrap();
        assert_eq!(tab.filter_values, TabValues::default());
        assert!(!tab.meta_filter.is_active());
    }

    fn active(tabs: &Tabs) -> &Tab {
        match tabs.active() {
            Some(tab) => tab,
            None => panic!("there is always an active tab"),
        }
    }

    #[test]
    fn the_order_is_applied_once_and_a_rating_change_does_not_reorder() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(
            PathBuf::from("first"),
            named(&["a.arw", "b.arw", "c.arw"]),
            0,
        )
        .unwrap();
        let ratings = RefCell::new(HashMap::from([
            (PathBuf::from("a.arw"), stars(1)),
            (PathBuf::from("b.arw"), stars(5)),
            (PathBuf::from("c.arw"), stars(3)),
        ]));
        let rating_of = |path: &Path| ratings.borrow().get(path).cloned();
        let best_first = by(SortKey::Rating, true);

        assert_eq!(
            tabs.follow_sort(best_first, true, &rating_of, &no_time),
            SortFollow::Reordered { moved: true }
        );
        let tab = active(&tabs);
        assert_eq!(file_names(tab), ["b.arw", "c.arw", "a.arw"]);
        assert_eq!(
            tab.files.path(tab.current).as_ref(),
            Some(&PathBuf::from("a.arw"))
        );
        assert_eq!(tab.sorted, Some(best_first));

        // Culling: a.arw gets 5 stars. Neither the rating nor the next frame moves it (U14-Q5).
        ratings
            .borrow_mut()
            .insert(PathBuf::from("a.arw"), stars(5));
        if let Some(tab) = tabs.active_mut() {
            tab.rated(true, &rating_of);
        }
        assert_eq!(
            tabs.follow_sort(best_first, true, &rating_of, &no_time),
            SortFollow::Sorted
        );
        assert_eq!(file_names(active(&tabs)), ["b.arw", "c.arw", "a.arw"]);

        // Choosing the order again applies it again.
        tabs.forget_sort();
        assert_eq!(
            tabs.follow_sort(best_first, true, &rating_of, &no_time),
            SortFollow::Reordered { moved: true }
        );
        assert_eq!(file_names(active(&tabs)), ["a.arw", "b.arw", "c.arw"]);
    }

    #[test]
    fn a_tab_waiting_for_its_capture_times_keeps_its_order_and_reports_how_many_are_read() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(
            PathBuf::from("first"),
            named(&["a.arw", "b.arw", "c.arw"]),
            1,
        )
        .unwrap();
        let capture = by(SortKey::Capture, false);

        tabs.record_capture(
            Path::new("a.arw"),
            CaptureTime::parse("2026:10:30 14:03:15"),
            None,
        );
        tabs.record_xmp_captures(None, vec![("a.arw".into(), None)]);
        let follow = tabs.follow_sort(capture, true, &no_rating, &no_time);
        assert_eq!(
            follow,
            SortFollow::ReadingCaptureTimes { read: 1, total: 3 }
        );
        let SortFollow::ReadingCaptureTimes { read, total } = follow else {
            panic!("the tab waits");
        };
        assert_eq!(sorting_text(read, total), "Sorting by capture time: 1 of 3");
        assert_eq!(file_names(active(&tabs)), ["a.arw", "b.arw", "c.arw"]);
        assert_eq!(active(&tabs).sorted, None);

        tabs.record_capture(Path::new("b.arw"), None, None);
        tabs.record_xmp_captures(None, vec![("b.arw".into(), None)]);
        tabs.record_capture(
            Path::new("c.arw"),
            CaptureTime::parse("2026:10:30 14:03:12"),
            None,
        );
        tabs.record_xmp_captures(None, vec![("c.arw".into(), None)]);
        assert_eq!(
            tabs.follow_sort(capture, true, &no_rating, &no_time),
            SortFollow::Reordered { moved: true }
        );
        let tab = active(&tabs);
        // b.arw has no date: last.
        assert_eq!(file_names(tab), ["c.arw", "a.arw", "b.arw"]);
        assert_eq!(
            tab.files.path(tab.current).as_ref(),
            Some(&PathBuf::from("b.arw"))
        );
    }

    #[test]
    fn every_open_tab_follows_the_order_and_opening_a_folder_again_applies_it_again() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), named(&["a.jpg", "b.arw"]), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("second"), named(&["c.jpg", "d.arw"]), 0)
            .unwrap();
        let by_type = by(SortKey::Type, false);

        assert_eq!(
            tabs.follow_sort(by_type, false, &no_rating, &no_time),
            SortFollow::Reordered { moved: true }
        );
        let names: Vec<Vec<String>> = tabs.tabs().iter().map(file_names).collect();
        assert_eq!(names, [["b.arw", "a.jpg"], ["d.arw", "c.jpg"]]);

        // A rating order waits for the ratings, which only the active tab has.
        let rated = by(SortKey::Rating, false);
        assert_eq!(
            tabs.follow_sort(rated, true, &no_rating, &no_time),
            SortFollow::Reordered { moved: true }
        );
        assert_eq!(tabs.tabs()[0].sorted, Some(by_type), "the other tab waits");
        assert_eq!(tabs.tabs()[1].sorted, Some(rated));

        // Opening the folder again lists it by name and applies the order again.
        tabs.open_new(
            PathBuf::from("second"),
            named(&["c.jpg", "d.arw", "e.arw"]),
            0,
        )
        .unwrap();
        assert_eq!(active(&tabs).sorted, None);
        assert_eq!(
            tabs.follow_sort(by_type, false, &no_rating, &no_time),
            SortFollow::Reordered { moved: true }
        );
        assert_eq!(file_names(active(&tabs)), ["d.arw", "e.arw", "c.jpg"]);
    }

    /// ADR 0026 §2 point 4 (T240): a file listed after the order was applied waits for its
    /// capture time, then `follow_sort` places it and says so; a new order or an open empties the
    /// waiting files.
    #[test]
    fn follow_sort_places_a_waiting_file_once_its_capture_time_is_read() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(
            PathBuf::from("first"),
            named(&["a.arw", "b.arw", "c.arw"]),
            0,
        )
        .unwrap();
        tabs.record_capture(
            Path::new("a.arw"),
            CaptureTime::parse("2026:10:30 12:00:02"),
            None,
        );
        tabs.record_capture(
            Path::new("b.arw"),
            CaptureTime::parse("2026:10:30 12:00:03"),
            None,
        );
        tabs.record_capture(
            Path::new("c.arw"),
            CaptureTime::parse("2026:10:30 12:00:01"),
            None,
        );
        tabs.record_xmp_captures(
            None,
            vec![
                ("a.arw".into(), None),
                ("b.arw".into(), None),
                ("c.arw".into(), None),
            ],
        );
        let capture = by(SortKey::Capture, false);
        assert_eq!(
            tabs.follow_sort(capture, true, &no_rating, &no_time),
            SortFollow::Reordered { moved: true }
        );
        assert_eq!(file_names(active(&tabs)), ["c.arw", "a.arw", "b.arw"]);

        let never = |_: &Path| false;
        let listed = named(&["a.arw", "b.arw", "c.arw", "d.arw"]);
        if let Some(tab) = tabs.active_mut() {
            tab.relist(listed, None, &never, capture, true, &no_rating, &no_time)
                .unwrap();
        }
        assert_eq!(active(&tabs).unplaced, named(&["d.arw"]));
        assert_eq!(
            tabs.follow_sort(capture, true, &no_rating, &no_time),
            SortFollow::Sorted,
            "d.arw still waits"
        );
        assert_eq!(
            file_names(active(&tabs)),
            ["c.arw", "a.arw", "b.arw", "d.arw"]
        );

        tabs.record_capture(
            Path::new("d.arw"),
            CaptureTime::parse("2026:10:30 12:00:00"),
            None,
        );
        tabs.record_xmp_captures(None, vec![("d.arw".into(), None)]);
        assert_eq!(
            tabs.follow_sort(capture, true, &no_rating, &no_time),
            SortFollow::Placed { moved: true }
        );
        assert_eq!(
            file_names(active(&tabs)),
            ["d.arw", "c.arw", "a.arw", "b.arw"]
        );
        assert!(active(&tabs).unplaced.is_empty());
        assert_eq!(active(&tabs).sorted, Some(capture));

        // Another file waits; applying a new order empties `unplaced`.
        let listed = named(&["a.arw", "b.arw", "c.arw", "d.arw", "e.arw"]);
        if let Some(tab) = tabs.active_mut() {
            tab.relist(
                listed.clone(),
                None,
                &never,
                capture,
                true,
                &no_rating,
                &no_time,
            )
            .unwrap();
        }
        assert_eq!(active(&tabs).unplaced, named(&["e.arw"]));

        // Opening the folder again empties it.
        let mut reopened = tabs.clone();
        reopened
            .open_new(PathBuf::from("first"), listed, 0)
            .unwrap();
        assert!(active(&reopened).unplaced.is_empty());

        let by_name = by(SortKey::Name, false);
        assert_eq!(
            tabs.follow_sort(by_name, true, &no_rating, &no_time),
            SortFollow::Reordered { moved: true }
        );
        assert!(active(&tabs).unplaced.is_empty());
        assert_eq!(
            file_names(active(&tabs)),
            ["a.arw", "b.arw", "c.arw", "d.arw", "e.arw"]
        );
    }

    #[test]
    fn a_capture_time_is_kept_by_the_tabs_listing_the_file_until_the_folder_is_opened_again() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), named(&["a.arw"]), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("second"), named(&["b.arw"]), 0)
            .unwrap();
        tabs.record_capture(
            Path::new("a.arw"),
            CaptureTime::parse("2026:10:30 14:03:12"),
            None,
        );
        tabs.record_xmp_captures(None, vec![("a.arw".into(), None)]);
        assert!(tabs.tabs()[0].capture.is_read(Path::new("a.arw")));
        assert!(!tabs.tabs()[1].capture.is_read(Path::new("a.arw")));
        // Switching tabs keeps it; opening the folder again empties it.
        tabs.next();
        assert!(tabs.tabs()[0].capture.is_read(Path::new("a.arw")));
        tabs.open_new(PathBuf::from("first"), named(&["a.arw"]), 0)
            .unwrap();
        assert!(!tabs.tabs()[0].capture.is_read(Path::new("a.arw")));
    }

    // --- files whose rating is read on their own (ADR 0026 F3, T250) ---

    /// T250: opening the folder again empties `unread` (the whole tab is read anew).
    #[test]
    fn opening_a_tab_again_empties_unread() {
        let mut tabs = Tabs::default();
        let folder = PathBuf::from("first");
        tabs.open_in_active(folder.clone(), named(&["a.arw", "b.arw"]), 0)
            .unwrap();
        if let Some(tab) = tabs.active_mut() {
            tab.mark_unread(&named(&["b.arw"]));
        }
        assert_eq!(active(&tabs).unread, named(&["b.arw"]));

        tabs.open_new(folder, named(&["a.arw", "b.arw"]), 0)
            .unwrap();

        assert!(active(&tabs).unread.is_empty());
    }

    /// T250: the whole rating order, not yet applied, waits while a file's rating is read on its
    /// own, as while the ratings are not ready, and is applied once it is read; another key does
    /// not wait for it.
    #[test]
    fn follow_sort_under_a_rating_order_waits_for_the_unread_files() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(
            PathBuf::from("first"),
            named(&["a.arw", "b.arw", "c.arw"]),
            0,
        )
        .unwrap();
        let ratings = HashMap::from([
            (PathBuf::from("a.arw"), stars(1)),
            (PathBuf::from("b.arw"), stars(5)),
            (PathBuf::from("c.arw"), stars(3)),
        ]);
        let rating_of = |path: &Path| ratings.get(path).cloned();
        let best_first = by(SortKey::Rating, true);
        if let Some(tab) = tabs.active_mut() {
            tab.mark_unread(&named(&["c.arw"]));
        }

        assert_eq!(
            tabs.follow_sort(best_first, true, &rating_of, &no_time),
            SortFollow::WaitingForRatings
        );
        assert_eq!(active(&tabs).sorted, None);
        assert_eq!(file_names(active(&tabs)), ["a.arw", "b.arw", "c.arw"]);

        // Another key does not wait for the rating.
        let name_desc = by(SortKey::Name, true);
        assert_eq!(
            tabs.follow_sort(name_desc, true, &rating_of, &no_time),
            SortFollow::Reordered { moved: true }
        );
        assert_eq!(file_names(active(&tabs)), ["c.arw", "b.arw", "a.arw"]);

        if let Some(tab) = tabs.active_mut() {
            assert!(tab.clear_read(&|_| true));
        }
        assert_eq!(
            tabs.follow_sort(best_first, true, &rating_of, &no_time),
            SortFollow::Reordered { moved: true }
        );
        assert_eq!(file_names(active(&tabs)), ["b.arw", "c.arw", "a.arw"]);
        assert_eq!(active(&tabs).sorted, Some(best_first));
    }

    /// T250: `inside_lexically` is true for the folder itself and a subfolder, false for a
    /// sibling with a longer name; a trailing separator does not matter.
    #[test]
    fn inside_lexically_compares_whole_components() {
        let root = PathBuf::from(r"D:\Import\2026");
        assert!(inside_lexically(&root, &root));
        assert!(inside_lexically(&root.join("Card A"), &root));
        assert!(!inside_lexically(Path::new(r"D:\Import\2026-11"), &root));
        assert!(!inside_lexically(Path::new(r"D:\Import"), &root));
        assert!(inside_lexically(Path::new(r"D:\Import\2026\"), &root));
        assert!(inside_lexically(
            &root.join("Card A"),
            Path::new(r"D:\Import\2026\")
        ));
    }

    /// T259: `index_of_folder` finds the first tab of a folder, `None` for a folder not open.
    #[test]
    fn index_of_folder_finds_the_first_tab_of_a_folder() {
        let mut tabs = Tabs::default();
        assert_eq!(tabs.index_of_folder(Path::new("first")), None);
        tabs.open_in_active(PathBuf::from("first"), files("first", 2), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("second"), files("second", 2), 0)
            .unwrap();
        assert_eq!(tabs.index_of_folder(Path::new("first")), Some(0));
        assert_eq!(tabs.index_of_folder(Path::new("second")), Some(1));
        assert_eq!(tabs.index_of_folder(Path::new("third")), None);
    }

    /// T259: `open_behind` adds a tab at the end on the first file and the contact sheet, and
    /// leaves the active tab as it was.
    #[test]
    fn open_behind_adds_a_tab_without_changing_the_active_one() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), files("first", 3), 2)
            .unwrap();
        tabs.set_mode(ViewMode::Loupe);
        let before = tabs.active().cloned();

        let index = tabs
            .open_behind(PathBuf::from("second"), files("second", 3))
            .unwrap();
        assert_eq!(index, 1);
        assert_eq!(tabs.active_index(), 0);
        assert_eq!(tabs.active().cloned(), before);
        let added = tabs.tabs().get(1).expect("the new tab exists");
        assert_eq!(added.folder, Some(PathBuf::from("second")));
        assert_eq!(added.files.to_vec(), files("second", 3));
        assert_eq!(added.current, 0);
        assert_eq!(added.mode, ViewMode::Grid);
        assert_eq!(added.visible, vec![0, 1, 2]);
    }

    /// T259: unlike `open_new`, `open_behind` does not fill an empty active tab.
    #[test]
    fn open_behind_leaves_an_empty_active_tab_empty() {
        let mut tabs = Tabs::default();
        let index = tabs
            .open_behind(PathBuf::from("first"), files("first", 2))
            .unwrap();
        assert_eq!(index, 1);
        assert_eq!(tabs.active_index(), 0);
        assert_eq!(tabs.active(), Some(&Tab::default()));
        assert_eq!(tabs.tabs().len(), 2);
        assert_eq!(
            tabs.tabs().get(1).and_then(|tab| tab.folder.clone()),
            Some(PathBuf::from("first"))
        );
    }

    /// T259: a folder already open gives its tab's index and keeps its files, filter and marks.
    #[test]
    fn open_behind_leaves_an_open_folders_tab_as_it_was() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), files("first", 4), 1)
            .unwrap();
        tabs.open_new(PathBuf::from("second"), files("second", 2), 0)
            .unwrap();
        tabs.activate(0);
        tabs.set_filter(red());
        if let Some(tab) = tabs.active_mut() {
            tab.selection.ctrl_click(1, 3);
        }
        tabs.activate(1);
        let before = tabs.clone();

        let index = tabs
            .open_behind(PathBuf::from("first"), files("other", 1))
            .unwrap();
        assert_eq!(index, 0);
        assert_eq!(tabs, before);
        let first = tabs.tabs().first().expect("the first tab exists");
        assert_eq!(first.files.to_vec(), files("first", 4));
        assert_eq!(first.filter, red());
        assert_eq!(first.selection.count(), 2);
    }

    /// T250: on Windows other case is the same folder.
    #[cfg(windows)]
    #[test]
    fn inside_lexically_ignores_case_on_windows() {
        assert!(inside_lexically(
            Path::new(r"d:\import\2026\card a"),
            Path::new(r"D:\IMPORT\2026")
        ));
    }

    // --- the two sets of tabs, Folders and Catalog (ADR 0030 §5.8, K-Q125, T610) ---

    fn open_search(tabs: &mut Tabs, hits: CatalogFiles) {
        tabs.open_catalog(
            CatalogKind::Search,
            Filter::default(),
            MetaFilter::default(),
            SortOrder::default(),
            hits,
            (0, 0),
        )
        .unwrap();
    }

    fn hidden(tabs: &Tabs) -> Vec<&Tab> {
        tabs.tabs_all().skip(tabs.tabs().len()).collect()
    }

    #[test]
    fn switch_mode_keeps_each_modes_tabs_and_active_tab() {
        let mut tabs = Tabs::default();
        assert_eq!(tabs.mode(), LibraryMode::Folders);
        tabs.open_in_active(PathBuf::from("first"), files("first", 3), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("second"), files("second", 2), 0)
            .unwrap();
        assert!(tabs.activate(0));
        tabs.set_current(2);
        let folders = tabs.tabs().to_vec();

        // The catalog's set starts with one empty tab, and its tabs open there.
        tabs.switch_mode();
        assert_eq!(tabs.mode(), LibraryMode::Catalog);
        assert_eq!(tabs.tabs(), [Tab::default()]);
        assert_eq!(tabs.active_index(), 0);
        open_search(&mut tabs, catalog_hits(&files("hit", 2)));
        open_search(&mut tabs, catalog_hits(&files("other", 1)));
        assert_eq!(tabs.tabs().len(), 2);
        assert!(tabs.activate(0));
        let catalog = tabs.tabs().to_vec();

        tabs.switch_mode();
        assert_eq!(tabs.mode(), LibraryMode::Folders);
        assert_eq!(tabs.tabs(), folders);
        assert_eq!(tabs.active_index(), 0);
        assert_eq!(tabs.active().unwrap().current, 2);
        assert_eq!(hidden(&tabs), catalog.iter().collect::<Vec<_>>());

        tabs.switch_mode();
        assert_eq!(tabs.mode(), LibraryMode::Catalog);
        assert_eq!(tabs.tabs(), catalog);
        assert_eq!(tabs.active_index(), 0);
        // One id counter for both sets: the two catalog tabs have ids 1 and 2.
        let ids: Vec<u64> = tabs
            .tabs_all()
            .filter_map(|tab| Some(tab.catalog.as_ref()?.id))
            .collect();
        assert_eq!(ids, [1, 2]);
    }

    /// T624: a catalog tab is found by its id in the hidden set although its index there is the
    /// shown set's active index, and it never counts as the active tab.
    #[test]
    fn catalog_tab_by_id_mut_finds_a_hidden_tab_at_the_shown_active_index() {
        let mut tabs = Tabs::default();
        tabs.switch_mode();
        open_search(&mut tabs, catalog_hits(&files("hit", 2)));
        assert_eq!(tabs.active_index(), 0);
        assert_eq!(tabs.active_catalog_id(), Some(1));
        tabs.switch_mode();
        tabs.open_in_active(PathBuf::from("first"), files("first", 3), 0)
            .unwrap();
        assert_eq!(tabs.mode(), LibraryMode::Folders);
        assert_eq!(tabs.active_index(), 0);
        let shown = tabs.tabs().to_vec();

        assert_eq!(tabs.active_catalog_id(), None);
        let hidden_tab = tabs.catalog_tab_by_id_mut(1).unwrap();
        assert_eq!(hidden_tab.catalog.as_ref().unwrap().id, 1);
        hidden_tab.current = 1;
        tabs.set_catalog_files_by_id(
            1,
            SortOrder::default(),
            catalog_hits(&files("new", 1)),
            (0, 0),
        )
        .unwrap();
        assert!(tabs.catalog_tab_by_id(2).is_none());

        // The shown folder tab at the same index is untouched.
        assert_eq!(tabs.tabs(), shown);
        let hidden_tab = hidden(&tabs)[0];
        assert_eq!(hidden_tab.catalog.as_ref().unwrap().id, 1);
        assert_eq!(hidden_tab.files.to_vec(), files("new", 1));
    }

    #[test]
    fn titles_list_only_the_shown_modes_tabs() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), files("first", 1), 0)
            .unwrap();
        tabs.open_new(PathBuf::from("second"), files("second", 1), 0)
            .unwrap();
        assert_eq!(tabs.titles(), ["first", "second"]);

        tabs.switch_mode();
        assert_eq!(tabs.titles(), [shell_text(ShellText::EmptyTab)]);
        open_search(&mut tabs, catalog_hits(&files("hit", 1)));
        let catalog_title = tabs.titles();
        assert_eq!(catalog_title.len(), 1);
        assert!(!["first", "second"].contains(&catalog_title[0].as_str()));

        tabs.switch_mode();
        assert_eq!(tabs.titles(), ["first", "second"]);
    }

    #[test]
    fn a_folder_change_reaches_a_folder_tab_of_the_hidden_mode() {
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), files("first", 3), 0)
            .unwrap();
        tabs.switch_mode();
        open_search(&mut tabs, catalog_hits(&files("hit", 1)));

        let found: Vec<Option<PathBuf>> = tabs
            .tabs_of_folder_mut(Path::new("first"))
            .map(|tab| {
                tab.current = 2;
                tab.folder.clone()
            })
            .collect();
        assert_eq!(found, [Some(PathBuf::from("first"))]);
        tabs.note_changed_on_disk(Path::new("first"));
        // The watch covers the hidden tab's folder too.
        assert_eq!(tabs.folders_to_watch(None), [PathBuf::from("first")]);

        tabs.switch_mode();
        let tab = tabs.active().unwrap();
        assert_eq!(tab.current, 2);
        assert!(tab.changed_on_disk);
    }

    #[test]
    fn a_hidden_tab_with_the_shown_active_index_is_not_the_active_tab() {
        // Dropping images: the hidden catalog tab 0 loses one, the shown active tab 0 does not.
        let parent = std::env::current_dir().unwrap();
        let paths = [parent.join("first.arw"), parent.join("second.arw")];
        let mut tabs = Tabs::default();
        open_search(&mut tabs, catalog_hits(&paths));
        tabs.switch_mode();
        open_search(&mut tabs, catalog_hits(&[parent.join("other.arw")]));
        assert_eq!(tabs.active_index(), 0);
        assert!(
            !tabs
                .drop_from_catalog_tabs(&paths[1..], true, &|_| None)
                .unwrap(),
            "only a hidden tab lost an image"
        );
        assert_eq!(hidden(&tabs)[0].files.to_vec(), paths[..1]);
        assert_eq!(tabs.active().unwrap().files.len(), 1);

        // Following the sort: the hidden folder tab 0 gets no ratings, as an inactive tab.
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("first"), named(&["a.jpg", "b.arw"]), 0)
            .unwrap();
        tabs.switch_mode();
        tabs.open_in_active(PathBuf::from("second"), named(&["c.jpg", "d.arw"]), 0)
            .unwrap();
        let by_type = by(SortKey::Type, false);
        assert_eq!(
            tabs.follow_sort(by_type, false, &no_rating, &no_time),
            SortFollow::Reordered { moved: true }
        );
        assert_eq!(
            hidden(&tabs)[0].sorted,
            Some(by_type),
            "the hidden tab follows"
        );
        let rated = by(SortKey::Rating, false);
        assert_eq!(
            tabs.follow_sort(rated, true, &no_rating, &no_time),
            SortFollow::Reordered { moved: true }
        );
        assert_eq!(tabs.active().unwrap().sorted, Some(rated));
        assert_eq!(
            hidden(&tabs)[0].sorted,
            Some(by_type),
            "the hidden tab waits for its ratings"
        );
    }

    #[test]
    fn catalog_folder_moved_reaches_a_hidden_catalog_tab() {
        let path = crate::folder_on_letter('E', r"P\2024").join("x.jpg");
        let mut hits = catalog_hits(std::slice::from_ref(&path));
        hits.files.catalog_folder_mut(0).unwrap().path = r"P\2024".into();
        let mut tabs = Tabs::default();
        open_search(&mut tabs, hits);
        tabs.switch_mode();
        assert!(tabs.tabs().iter().all(|tab| tab.catalog.is_none()));

        tabs.catalog_folder_moved("disk", r"P\2024", "New");
        assert!(hidden(&tabs)[0].catalog.as_ref().unwrap().moved);
    }

    fn in_folder(folder: &Path, names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|name| folder.join(name)).collect()
    }

    #[test]
    fn folder_tabs_on_a_moved_folder_and_under_it_are_opened_again_on_the_new_folder() {
        let root = std::env::current_dir().unwrap().join("fo4a-tabs");
        let old = root.join("Summer");
        let new = root.join("Autumn");
        let day = old.join("Day 1");
        let beside = root.join("Summer 2");

        let mut tabs = Tabs::default();
        // The tab on a subfolder is in the hidden set.
        tabs.open_new(day.clone(), in_folder(&day, &["p.arw", "q.arw"]), 1)
            .unwrap();
        tabs.switch_mode();
        tabs.open_new(
            old.clone(),
            in_folder(&old, &["a.arw", "b.arw", "c.arw"]),
            1,
        )
        .unwrap();
        let tab = tabs.active_mut().unwrap();
        tab.selection.click(0);
        tab.selection.all(&[0, 2]);
        tab.filter = red();
        tab.meta_filter.set_search("beach");
        tab.mode = ViewMode::Loupe;
        tab.map.shown = true;
        tab.map.only_without = true;
        tab.map.followed = Some(old.join("b.arw"));
        let meta_filter = tab.meta_filter.clone();
        tabs.open_new(root.clone(), in_folder(&root, &["r.arw"]), 0)
            .unwrap();
        tabs.open_new(beside.clone(), in_folder(&beside, &["s.arw"]), 0)
            .unwrap();
        let parent_before = tabs.tabs()[1].clone();
        let beside_before = tabs.tabs()[2].clone();

        let new_day = new.join("Day 1");
        assert_eq!(
            tabs.folders_after_move(&old, &new),
            [new.clone(), new_day.clone()]
        );
        let listings = HashMap::from([
            // c.arw is gone from the new listing; the others are listed in another case.
            (new.clone(), in_folder(&new, &["A.ARW", "B.ARW", "x.arw"])),
            (new_day.clone(), in_folder(&new_day, &["p.arw"])),
        ]);
        let moved = tabs.follow_folder_move(&old, &new, &|folder| listings.get(folder).cloned());
        assert_eq!(
            moved,
            FolderTabsMoved {
                reopened: 2,
                active: false,
                failed: Vec::new(),
            }
        );

        let tab = &tabs.tabs()[0];
        assert_eq!(tab.folder.as_deref(), Some(new.as_path()));
        assert_eq!(
            tab.files.to_vec(),
            in_folder(&new, &["A.ARW", "B.ARW", "x.arw"])
        );
        assert_eq!(tab.files.path(tab.current), Some(new.join("B.ARW")));
        assert!(tab.selection.is_marked(0), "a.arw stays marked");
        assert_eq!(tab.selection.count(), 1, "the missing c.arw is not marked");
        assert_eq!(tab.selection.anchor(), Some(0));
        assert_eq!(tab.filter, red());
        assert_eq!(tab.meta_filter, meta_filter);
        assert_eq!(tab.mode, ViewMode::Loupe);
        assert!(tab.map.shown, "the map stays shown, as after F5");
        assert!(tab.map.only_without);
        assert_eq!(tab.map.followed, None, "the map's old paths are reset");
        assert_eq!(tab.sorted, None, "the sort is applied again");

        let day_tab = hidden(&tabs)[0];
        assert_eq!(day_tab.folder.as_deref(), Some(new_day.as_path()));
        assert_eq!(day_tab.files.to_vec(), in_folder(&new_day, &["p.arw"]));
        assert_eq!(
            day_tab.current, 0,
            "the missing current image gives the first"
        );

        // The parent's tab and the tab beside are left.
        assert_eq!(tabs.tabs()[1], parent_before);
        assert_eq!(tabs.tabs()[2], beside_before);
    }

    #[test]
    fn a_moved_folders_tab_keeps_the_map_area_check_box_but_not_the_area() {
        let root = std::env::current_dir().unwrap().join("t661-tabs");
        let old = root.join("Summer");
        let new = root.join("Autumn");
        let mut tabs = Tabs::default();
        tabs.open_new(old.clone(), in_folder(&old, &["a.arw", "b.arw"]), 1)
            .unwrap();
        let tab = tabs.active_mut().unwrap();
        tab.map.shown = true;
        tab.map.only_in_area = true;
        tab.map.area = rawstride_map::MapView::new(256.0, 128.0, 12.0);
        assert!(tab.map.area.is_some());

        let moved = tabs.follow_folder_move(&old, &new, &|folder| {
            (folder == new).then(|| in_folder(&new, &["a.arw", "b.arw"]))
        });
        assert_eq!(moved.reopened, 1);
        let tab = tabs.active().unwrap();
        assert_eq!(tab.folder.as_deref(), Some(new.as_path()));
        assert!(tab.map.shown);
        assert!(tab.map.only_in_area);
        assert!(!tab.map.only_without);
        assert_eq!(tab.map.area, None);
        assert_eq!(crate::map_state::strip_list(tab), [0, 1]);
    }

    #[test]
    fn two_tabs_on_one_moved_folder_in_another_letter_case_share_its_one_listing() {
        let root = std::env::current_dir().unwrap().join("fo4a-tabs");
        let old = root.join("Summer");
        let new = root.join("Autumn");
        let upper = root.join("SUMMER");
        let mut tabs = Tabs::default();
        tabs.open_new(old.clone(), in_folder(&old, &["a.arw"]), 0)
            .unwrap();
        tabs.switch_mode();
        tabs.open_new(upper.clone(), in_folder(&upper, &["A.ARW"]), 0)
            .unwrap();

        assert_eq!(
            tabs.folders_after_move(&old, &new),
            std::slice::from_ref(&new)
        );
        let asked = RefCell::new(Vec::new());
        let moved = tabs.follow_folder_move(&old, &new, &|folder| {
            asked.borrow_mut().push(folder.to_path_buf());
            (folder == new.as_path()).then(|| in_folder(folder, &["a.arw"]))
        });
        assert_eq!(
            asked.into_inner(),
            std::slice::from_ref(&new),
            "one listing, asked once"
        );
        assert_eq!((moved.reopened, moved.failed), (2, Vec::new()));
        for tab in tabs.tabs_all() {
            assert_eq!(tab.folder.as_deref(), Some(new.as_path()));
            assert_eq!(tab.files.to_vec(), [new.join("a.arw")]);
        }
    }

    #[test]
    fn a_moved_folder_tab_without_a_listing_is_left_and_reported() {
        let root = std::env::current_dir().unwrap().join("fo4a-tabs");
        let old = root.join("Summer");
        let new = root.join("Autumn");
        let mut tabs = Tabs::default();
        tabs.open_new(old.clone(), in_folder(&old, &["a.arw"]), 0)
            .unwrap();
        let before = tabs.tabs()[0].clone();
        let moved = tabs.follow_folder_move(&old, &new, &|_| None);
        assert_eq!(
            moved,
            FolderTabsMoved {
                reopened: 0,
                active: false,
                failed: vec![new.clone()],
            }
        );
        assert_eq!(tabs.tabs()[0], before);

        let moved =
            tabs.follow_folder_move(&old, &new, &|folder| Some(in_folder(folder, &["a.arw"])));
        assert_eq!((moved.reopened, moved.active), (1, true));
    }

    #[test]
    fn a_catalog_tab_with_an_image_under_the_moved_folder_follows_again() {
        let root = std::env::current_dir().unwrap().join("fo4a-tabs");
        let old = root.join("Summer");
        let mut tabs = Tabs::default();
        for hits in [
            vec![root.join("r.arw"), old.join("Day 1").join("a.arw")],
            vec![root.join("Summer 2").join("b.arw"), root.join("c.arw")],
        ] {
            tabs.open_catalog(
                CatalogKind::Search,
                Filter::default(),
                MetaFilter::default(),
                SortOrder::default(),
                catalog_hits(&hits),
                (0, 0),
            )
            .unwrap();
        }
        let ids: Vec<u64> = tabs
            .tabs_all()
            .filter_map(|tab| Some(tab.catalog.as_ref()?.id))
            .collect();
        assert_eq!(ids.len(), 2);
        let now = std::time::Instant::now();
        let due = |tabs: &Tabs, id| {
            tabs.catalog_tab_by_id(id)
                .and_then(|tab| tab.catalog.as_ref())
                .and_then(|search| search.follow_wait(now, std::time::Duration::ZERO))
                .is_some()
        };
        assert!(!due(&tabs, ids[0]) && !due(&tabs, ids[1]));

        assert_eq!(tabs.catalog_tabs_after_folder_move(&old), [ids[0]]);
        assert!(
            due(&tabs, ids[0]),
            "the tab with a file under the folder follows again"
        );
        assert!(!due(&tabs, ids[1]), "the tab without one is left");
    }

    // --- a deleted folder (ADR 0035 §2.10, T648) ---

    fn deleted_root() -> PathBuf {
        std::env::current_dir().unwrap().join("fo5-tabs")
    }

    fn place(volume_key: &str, path: &str) -> CatalogPlace {
        CatalogPlace {
            volume_key: volume_key.into(),
            label: None,
            letter: 'D',
            path: path.into(),
        }
    }

    fn forget(tabs: &mut Tabs, folder: &Path, place: Option<&CatalogPlace>) -> FolderTabsDeleted {
        tabs.folder_deleted(folder, place, true, &|_| None)
    }

    /// Opens a tab on each folder in the shown set, whose tab is empty before.
    fn open_folders(tabs: &mut Tabs, folders: &[PathBuf]) {
        for folder in folders {
            tabs.open_new(folder.clone(), in_folder(folder, &["a.arw"]), 0)
                .unwrap();
        }
    }

    fn open_kind(tabs: &mut Tabs, kind: CatalogKind, hits: CatalogFiles) -> u64 {
        tabs.open_catalog(
            kind,
            Filter::default(),
            MetaFilter::default(),
            SortOrder::default(),
            hits,
            (0, 0),
        )
        .unwrap();
        tabs.active_catalog_id().unwrap()
    }

    fn open_place(tabs: &mut Tabs, volume_key: &str, folder: &str) -> u64 {
        let kind = CatalogKind::Folder {
            volume_key: volume_key.into(),
            folder: folder.into(),
            name: folder.into(),
        };
        open_kind(tabs, kind, CatalogFiles::default())
    }

    fn open_folder_paths(tabs: &[&Tab]) -> Vec<Option<PathBuf>> {
        tabs.iter().map(|tab| tab.folder.clone()).collect()
    }

    fn catalog_ids(tabs: &[&Tab]) -> Vec<u64> {
        tabs.iter()
            .filter_map(|tab| Some(tab.catalog.as_ref()?.id))
            .collect()
    }

    /// Hits as (connected, volume, folder, name), a connected one shown on drive D.
    fn placed_hits(rows: &[(bool, &str, &str, &str)]) -> CatalogFiles {
        let files =
            catalog_files_at_for_test(rows.iter().map(|&(connected, volume, folder, name)| {
                let path = if connected {
                    crate::folder_on_letter('D', folder).join(name)
                } else {
                    crate::catalog_tab::offline_image_path(volume, folder, name)
                };
                (path, volume, folder, connected, CatalogEntry::default())
            }));
        CatalogFiles {
            files,
            ..CatalogFiles::default()
        }
    }

    fn follow_is_due(tabs: &Tabs, id: u64) -> bool {
        tabs.catalog_tab_by_id(id)
            .and_then(|tab| tab.catalog.as_ref())
            .is_some_and(|search| search.follow_due)
    }

    #[test]
    fn folder_tabs_in_a_deleted_folder_are_closed_in_both_sets_and_no_other() {
        let root = deleted_root();
        let sommar = root.join("Sommar");
        let kept = [
            root.clone(),
            root.join("Sommar 2"),
            root.join("Sommar 2").join("Dag 1"),
            root.join("Vinter"),
        ];
        let gone = [sommar.join("Dag 1"), root.join("SOMMAR").join("dag 2")];
        let mut tabs = Tabs::default();
        for _ in 0..2 {
            open_folders(&mut tabs, &kept[..2]);
            open_folders(&mut tabs, &gone);
            open_folders(&mut tabs, std::slice::from_ref(&sommar));
            open_folders(&mut tabs, &kept[2..]);
            tabs.switch_mode();
        }
        assert_eq!(tabs.tabs().len(), 7);

        let deleted = forget(&mut tabs, &sommar, None);
        assert_eq!(deleted, FolderTabsDeleted::default());
        let expected: Vec<_> = kept.iter().cloned().map(Some).collect();
        assert_eq!(
            open_folder_paths(&tabs.tabs().iter().collect::<Vec<_>>()),
            expected
        );
        assert_eq!(open_folder_paths(&hidden(&tabs)), expected);
        assert_eq!(tabs.active_index(), 3, "Vinter stays active");
        tabs.switch_mode();
        assert_eq!(tabs.active_index(), 3);
    }

    #[test]
    fn the_active_tab_stays_or_gives_its_place_to_the_tab_after_it() {
        let root = deleted_root();
        let sommar = root.join("Sommar");
        let folders = [
            root.join("A"),
            sommar.clone(),
            sommar.join("Dag 1"),
            root.join("B"),
            sommar.join("Dag 2"),
        ];
        // The active tab, whether it closes, and the folder active afterwards.
        for (active, closed, after) in [
            (0, false, "A"),
            (1, true, "B"),
            (2, true, "B"),
            (3, false, "B"),
            (4, true, "B"),
        ] {
            let mut tabs = Tabs::default();
            // The hidden set has the same tabs with another one active.
            open_folders(&mut tabs, &folders);
            assert!(tabs.activate(0));
            tabs.switch_mode();
            open_folders(&mut tabs, &folders);
            assert!(tabs.activate(active));

            let deleted = forget(&mut tabs, &sommar, None);
            assert_eq!(deleted.active, closed, "tab {active}");
            assert_eq!(tabs.tabs().len(), 2);
            assert_eq!(tabs.active().unwrap().folder, Some(root.join(after)));
            tabs.switch_mode();
            assert_eq!(tabs.active().unwrap().folder, Some(root.join("A")));
        }
    }

    #[test]
    fn a_set_that_loses_its_last_tab_keeps_one_empty_tab() {
        let sommar = deleted_root().join("Sommar");
        let mut tabs = Tabs::default();
        open_folders(&mut tabs, &[sommar.join("Dag 1"), sommar.clone()]);
        tabs.switch_mode();
        let id = open_place(&mut tabs, "disk", r"Foto\Sommar");

        let deleted = forget(&mut tabs, &sommar, Some(&place("disk", r"Foto\Sommar")));
        assert_eq!(
            deleted,
            FolderTabsDeleted {
                closed: vec![id],
                following: Vec::new(),
                active: true,
            }
        );
        for _ in 0..2 {
            assert_eq!(tabs.tabs(), [Tab::default()]);
            assert_eq!(tabs.active_index(), 0);
            tabs.switch_mode();
        }

        // An empty tab is not closed.
        assert_eq!(
            forget(&mut tabs, &sommar, None),
            FolderTabsDeleted::default()
        );
    }

    #[test]
    fn catalog_tabs_opened_in_a_deleted_folder_are_closed_by_its_place() {
        let sommar = deleted_root().join("Sommar");
        let mut tabs = Tabs::default();
        let mut kept = Vec::new();
        let mut gone = Vec::new();
        for _ in 0..2 {
            let mut kept_here = Vec::new();
            for (volume, folder, closes) in [
                ("disk", "", false),
                ("disk", r"Foto\Sommar", true),
                ("disk", "Foto", false),
                ("disk", r"foto\SOMMAR\Dag 1", true),
                ("disk", r"Foto\Sommar 2", false),
                ("disk", r"Sommar", false),
                ("disk", r"Annat\Foto\Sommar", false),
                ("other", r"Foto\Sommar", false),
            ] {
                let id = open_place(&mut tabs, volume, folder);
                if closes { &mut gone } else { &mut kept_here }.push(id);
            }
            kept.push(kept_here);
            tabs.switch_mode();
        }

        // Without a place in the catalog, and with a disk's root as the place, none is closed.
        let before = tabs.clone();
        for place in [None, Some(place("disk", ""))] {
            assert_eq!(
                forget(&mut tabs, &sommar, place.as_ref()),
                FolderTabsDeleted::default()
            );
            assert_eq!(tabs, before);
        }

        let deleted = forget(&mut tabs, &sommar, Some(&place("disk", r"Foto\Sommar")));
        assert_eq!(
            deleted,
            FolderTabsDeleted {
                closed: gone,
                following: Vec::new(),
                active: false,
            }
        );
        assert_eq!(
            catalog_ids(&tabs.tabs().iter().collect::<Vec<_>>()),
            kept[0]
        );
        assert_eq!(catalog_ids(&hidden(&tabs)), kept[1]);
    }

    #[test]
    fn images_in_a_deleted_folder_leave_the_other_catalog_tabs() {
        let sommar = crate::folder_on_letter('D', r"Foto\Sommar");
        let rows = [
            (true, "disk", "Foto", "a"),
            (true, "disk", r"Foto\Sommar", "b"),
            (true, "disk", r"Foto\Sommar 2", "c"),
            (true, "disk", r"foto\SOMMAR\Dag 1", "d"),
            // Shown as not connected: found by the place, and only on its own disk.
            (false, "disk", r"Foto\Sommar\Dag 2", "e"),
            (false, "other", r"Foto\Sommar", "f"),
            (true, "disk", "Vinter", "g"),
        ];
        let mut tabs = Tabs::default();
        let hidden_id = open_kind(&mut tabs, CatalogKind::LastImport, placed_hits(&rows));
        tabs.switch_mode();
        let without = open_kind(&mut tabs, CatalogKind::Undated, placed_hits(&rows[5..]));
        let above = CatalogKind::Folder {
            volume_key: "disk".into(),
            folder: "Foto".into(),
            name: "Foto".into(),
        };
        let above = open_kind(&mut tabs, above, placed_hits(&rows));
        let all = open_kind(&mut tabs, CatalogKind::AllPhotos, placed_hits(&rows));
        let tab = tabs.active_mut().unwrap();
        seed_catalog_hits(tab);
        // b is current; the marked images are on both sides of it, d leaves too.
        tab.current = 1;
        tab.selection.click(0);
        tab.selection.all(&[0, 1, 3, 6]);
        let without_before = tabs.catalog_tab_by_id(without).unwrap().clone();

        let deleted = forget(&mut tabs, &sommar, Some(&place("disk", r"Foto\Sommar")));
        assert_eq!(
            deleted,
            FolderTabsDeleted {
                closed: Vec::new(),
                following: vec![above, all, hidden_id],
                active: true,
            }
        );
        for id in [above, all, hidden_id] {
            let tab = tabs.catalog_tab_by_id(id).unwrap();
            assert_eq!(tab_names(tab), ["a", "c", "f", "g"]);
            assert!(follow_is_due(&tabs, id));
        }
        let tab = tabs.active().unwrap();
        assert_eq!(tab.current, 1, "c comes after b");
        assert_eq!(tab.selection.marked_in(&tab.visible), [0, 3]);
        assert_eq!(tab.selection.anchor(), Some(0));
        let search = tab.catalog.as_ref().unwrap();
        assert_eq!(search.details.len(), 4);
        assert!(!search.details.contains_key(&sommar.join("b")));
        assert!(tab.filter_values.values(&sommar.join("b")).is_none());

        assert_eq!(tabs.catalog_tab_by_id(without).unwrap(), &without_before);
        assert!(!follow_is_due(&tabs, without));
    }

    #[test]
    fn the_last_image_is_current_when_none_comes_after_the_deleted_one() {
        let sommar = crate::folder_on_letter('D', r"Foto\Sommar");
        let at = place("disk", r"Foto\Sommar");
        let mut tabs = Tabs::default();
        open_kind(
            &mut tabs,
            CatalogKind::AllPhotos,
            placed_hits(&[
                (true, "disk", "Foto", "a"),
                (true, "disk", "Foto", "b"),
                (true, "disk", r"Foto\Sommar", "c"),
                (true, "disk", r"Foto\Sommar", "d"),
            ]),
        );
        tabs.set_current(2);
        assert!(forget(&mut tabs, &sommar, Some(&at)).active);
        let tab = tabs.active().unwrap();
        assert_eq!(
            (tab_names(tab), tab.current),
            (vec!["a".into(), "b".into()], 1)
        );

        // A current image that stays is still current.
        tabs.set_current(0);
        let vinter = open_kind(
            &mut tabs,
            CatalogKind::AllPhotos,
            placed_hits(&[
                (true, "disk", r"Foto\Sommar", "c"),
                (true, "disk", "Vinter", "e"),
                (true, "disk", "Vinter", "f"),
            ]),
        );
        tabs.set_current(2);
        assert_eq!(forget(&mut tabs, &sommar, Some(&at)).following, [vinter]);
        let tab = tabs.active().unwrap();
        assert_eq!(
            (tab_names(tab), tab.current),
            (vec!["e".into(), "f".into()], 1)
        );

        // A tab left without images stays, empty.
        let only = open_kind(
            &mut tabs,
            CatalogKind::AllPhotos,
            placed_hits(&[(true, "disk", r"Foto\Sommar", "c")]),
        );
        assert_eq!(forget(&mut tabs, &sommar, Some(&at)).following, [only]);
        let tab = tabs.catalog_tab_by_id(only).unwrap();
        assert_eq!((tab.files.len(), tab.current), (0, 0));
    }

    #[test]
    fn without_a_place_a_connected_image_is_found_by_its_path() {
        let sommar = crate::folder_on_letter('D', r"Foto\Sommar");
        let mut tabs = Tabs::default();
        let id = open_kind(
            &mut tabs,
            CatalogKind::AllPhotos,
            placed_hits(&[
                (true, "disk", r"Foto\SOMMAR", "a"),
                (true, "disk", r"Foto\Sommar 2", "b"),
                (false, "disk", r"Foto\Sommar", "c"),
            ]),
        );
        assert_eq!(forget(&mut tabs, &sommar, None).following, [id]);
        assert_eq!(tab_names(tabs.active().unwrap()), ["b", "c"]);
    }

    /// The tab shows the path from before a rename until its next answer: another folder deleted
    /// at the old path takes nothing, and the renamed folder deleted takes the image.
    #[test]
    fn an_image_shown_at_its_folders_old_path_is_found_by_its_place() {
        let mut tabs = Tabs::default();
        let id = open_kind(
            &mut tabs,
            CatalogKind::AllPhotos,
            placed_hits(&[(true, "disk", r"Foto\Sommar", "a")]),
        );
        tabs.catalog_folder_moved("disk", r"Foto\Sommar", r"Foto\Vinter");
        let old = crate::folder_on_letter('D', r"Foto\Sommar");
        let new = crate::folder_on_letter('D', r"Foto\Vinter");
        assert_eq!(
            forget(&mut tabs, &old, Some(&place("disk", r"Foto\Sommar"))),
            FolderTabsDeleted::default()
        );
        assert_eq!(
            forget(&mut tabs, &new, Some(&place("disk", r"Foto\Vinter"))).following,
            [id]
        );
        assert!(tabs.active().unwrap().files.is_empty());
    }

    #[test]
    fn a_follow_answer_read_before_the_folder_was_deleted_is_thrown_away() {
        let sommar = crate::folder_on_letter('D', r"Foto\Sommar");
        let now = std::time::Instant::now();
        let mut tabs = Tabs::default();
        let without = open_kind(
            &mut tabs,
            CatalogKind::AllPhotos,
            placed_hits(&[(true, "disk", r"Foto\Sommar 2", "a")]),
        );
        let with = open_kind(
            &mut tabs,
            CatalogKind::AllPhotos,
            placed_hits(&[(true, "disk", r"Foto\Sommar", "a")]),
        );
        for (_, search) in tabs.catalog_tabs_mut() {
            search.follow_changed();
            search.follow_sending();
        }
        let at = place("disk", r"Foto\Sommar");
        assert_eq!(forget(&mut tabs, &sommar, Some(&at)).following, [with]);
        for (id, stale) in [(with, true), (without, false)] {
            let tab = tabs.catalog_tab_by_id_mut(id).unwrap();
            let search = tab.catalog.as_mut().unwrap();
            assert_eq!(search.follow_thrown_away(now), stale);
            assert_eq!(search.follow_due, stale, "asked again");
        }
    }
}
