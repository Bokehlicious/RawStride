use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use rawstride_catalog::{
    CatalogError, HitDetails, HitKey, HitLink, HitList, Scope, SortBy, export_location,
};
use rawstride_core::dates::{SECONDS_PER_DAY, day_number};
use rawstride_metadata::Rating;

use crate::catalog_volumes::{folder_on_letter, moved_path};
use crate::editor_files::{ExportLink, active_program_names, catalog_preserved_link};
use crate::filter_values::ImagePosition;
use crate::library::{display_name, list_names};
use crate::meta_filter::{Condition, Field, Row};
use crate::settings::ExternalProgram;
use crate::smart_collections::{CollectionId, GroupId};
use crate::sort::SortKey;
use crate::tab_files::{CatalogEntry, CatalogFolder, TabFiles};
use crate::{FileList, Tab};
use rawstride_core::smart_collection::RuleSet;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum CatalogKind {
    #[default]
    Search,
    AllPhotos,
    Month {
        year: i32,
        month: u8,
    },
    Undated,
    Folder {
        volume_key: String,
        folder: String,
        name: String,
    },
    LastImport,
    Missing,
    Unreadable,
    /// A smart collection, known by its id; the name and the rules are as last read.
    Collection {
        id: CollectionId,
        name: String,
        rules: RuleSet,
    },
    /// A group of smart collections, known by its id; the rest is as last read.
    Group {
        id: GroupId,
        name: String,
        /// The rules of every collection in it, at any depth, in the order of the list of
        /// collections, so that a move within the group leaves them the same.
        sets: Arc<[RuleSet]>,
        /// How many collections in it cannot be opened, so that their images are not among the
        /// tab's (ADR 0030 K-Q225).
        left_out: usize,
    },
}

impl CatalogKind {
    /// The kind shown by the tab with its applied filter rows.
    pub fn shown(&self, rows: &[Row]) -> CatalogKind {
        if let Self::Month { year, month } = *self
            && month_capture_row(year, month).is_none_or(|row| !rows.contains(&row))
        {
            return Self::AllPhotos;
        }
        self.clone()
    }

    pub fn scope(&self) -> Scope<'_> {
        match self {
            Self::Search | Self::AllPhotos | Self::Month { .. } => Scope::Search,
            Self::Undated => Scope::Undated,
            Self::Folder {
                volume_key, folder, ..
            } => Scope::Folder { volume_key, folder },
            Self::LastImport => Scope::LastImport,
            Self::Missing => Scope::Missing,
            Self::Unreadable => Scope::Unreadable,
            Self::Collection { rules, .. } => Scope::Smart(rules),
            Self::Group { sets, .. } => Scope::SmartGroup(sets),
        }
    }
}

pub(crate) fn month_capture_range(year: i32, month: u8) -> Option<(i64, i64)> {
    let (year, month) = (i64::from(year), i64::from(month));
    let first = day_number(year, month, 1)?;
    let next = day_number(year + month / 12, month % 12 + 1, 1)?;
    Some((first * SECONDS_PER_DAY, next * SECONDS_PER_DAY - 1))
}

/// The Capture Date row of a month's catalog tab, from its first second to its last.
pub fn month_capture_row(year: i32, month: u8) -> Option<Row> {
    let (first, last) = month_capture_range(year, month)?;
    Row::new(
        Field::CaptureDate,
        Condition::Between(first as f64, last as f64),
    )
    .ok()
}

/// Why an offline catalog image's disk is unavailable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfflineKind {
    NotConnected,
    NotUnique,
}

/// State kept with an open catalog tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CatalogSearch {
    pub kind: CatalogKind,
    pub id: u64,
    pub request: u64,
    pub answered: u64,
    /// An image to make current when this tab's requested query is applied.
    pub pending_current: Option<HitKey>,
    pub error: Option<String>,
    /// Hit counts from the last successful query.
    pub not_connected: u64,
    pub missing_hits: u64,
    pub folder_disconnected: bool,
    /// Missing images noticed while showing this tab's current query answer.
    pub missing: HashSet<PathBuf>,
    pub not_unique: HashSet<String>,
    pub disk_names: HashMap<String, String>,
    pub labels: HashMap<PathBuf, String>,
    pub details: HashMap<PathBuf, CatalogDetails>,
    pub detail_order: VecDeque<PathBuf>,
    pub absent_details: HashSet<HitKey>,
    /// Images a rating, label, reject or turn command of this tab wrote since its last query
    /// answer (T607): their values stay in `details`, past the cap, and no details answer
    /// replaces them until the next answer.
    pub written: HashSet<PathBuf>,
    pub links: HashMap<PathBuf, Vec<HitLink>>,
    /// The next query answer should match the current image by its updated identity.
    pub moved: bool,
    /// The catalog's images changed since this tab's list: a follow query is due (ADR 0030
    /// K-Q152, T609). The methods are in `catalog_query.rs`.
    pub follow_due: bool,
    /// A follow query of this tab is sent and not answered yet.
    pub follow_sent: bool,
    /// When this tab's last query answer came; a follow is sent no sooner than the shell's
    /// interval after it.
    pub follow_answered: Option<Instant>,
    /// A move or a delete took images out of this tab while its follow answer was held or on its
    /// way: that answer was read before the catalog write and is thrown away (K-Q152).
    pub follow_stale: bool,
}

impl Tab {
    /// Make the image current if the tab lists its catalog identity.
    pub fn select_catalog_image(&mut self, key: &HitKey) -> bool {
        let Some(index) = (0..self.files.len()).find(|&index| {
            self.files.catalog_identity(index).is_some_and(|image| {
                image.volume_key == key.volume_key
                    && image.folder == key.folder
                    && image.file_name == key.file_name
            })
        }) else {
            return false;
        };
        self.current = index;
        true
    }

    pub fn cancel_pending_current_after_move(&mut self, previous: usize) {
        if self.current != previous
            && let Some(search) = &mut self.catalog
        {
            search.pending_current = None;
        }
    }

    pub fn catalog_folder_moved(&mut self, volume: &str, from: &str, to: &str) {
        let Some(search) = &mut self.catalog else {
            return;
        };
        if let CatalogKind::Folder {
            volume_key,
            folder,
            name,
        } = &mut search.kind
            && volume_key == volume
            && let Some(moved) = moved_path(folder, from, to)
            && moved != *folder
        {
            if folder == from
                && !to.is_empty()
                && let Some(last) = to.rsplit('\\').next()
            {
                *name = last.to_owned();
            }
            *folder = moved;
            search.moved = true;
        }
        // Keep the displayed paths from the last answer until the queued query comes back.
        // Match that answer using the updated catalog paths.
        for folder in self.files.catalog_folders_mut() {
            if folder.volume_key == volume
                && let Some(moved) = moved_path(&folder.path, from, to)
                && moved != folder.path
            {
                folder.path = moved;
                search.moved = true;
            }
        }
    }

    pub fn catalog_volume_moved(&mut self, from: &str, to: &str, name: &str) {
        let Some(search) = &mut self.catalog else {
            return;
        };
        if from == to {
            return;
        }
        if let CatalogKind::Folder {
            volume_key,
            folder,
            name: folder_name,
        } = &mut search.kind
            && volume_key == from
        {
            to.clone_into(volume_key);
            if folder.is_empty() {
                name.clone_into(folder_name);
            }
            search.moved = true;
        }
        if search.disk_names.remove(from).is_some() {
            search.disk_names.insert(to.to_owned(), name.to_owned());
        }
        search.not_unique.remove(from);
        for folder in self
            .files
            .catalog_folders_mut()
            .filter(|folder| folder.volume_key == from)
        {
            to.clone_into(&mut folder.volume_key);
            search.moved = true;
        }
    }
}

impl CatalogSearch {
    pub fn collection(&self) -> Option<CollectionId> {
        match &self.kind {
            CatalogKind::Collection { id, .. } => Some(*id),
            _ => None,
        }
    }

    pub fn group(&self) -> Option<GroupId> {
        match &self.kind {
            CatalogKind::Group { id, .. } => Some(*id),
            _ => None,
        }
    }

    /// How many collections of this tab's group cannot be opened.
    pub fn left_out(&self) -> usize {
        match &self.kind {
            CatalogKind::Group { left_out, .. } => *left_out,
            _ => 0,
        }
    }

    /// Takes the name and the rules of `read`, this tab's collection or group as it now is, and
    /// how many collections a group leaves out. Returns whether the rules are others.
    pub fn take_collection(&mut self, read: &CatalogKind) -> bool {
        let others = match (&self.kind, read) {
            (
                CatalogKind::Collection { id, rules, .. },
                CatalogKind::Collection {
                    id: read_id,
                    rules: read_rules,
                    ..
                },
            ) if id == read_id => rules != read_rules,
            (
                CatalogKind::Group { id, sets, .. },
                CatalogKind::Group {
                    id: read_id,
                    sets: read_sets,
                    ..
                },
            ) if id == read_id => sets != read_sets,
            _ => return false,
        };
        self.kind.clone_from(read);
        others
    }

    /// Discards the oldest details that neither the view nor a write needs; an image written in
    /// this tab is kept.
    pub fn trim_details(&mut self, keep: impl Fn(&Path) -> bool) -> HashSet<PathBuf> {
        let mut removed = HashSet::new();
        self.detail_order.retain(|path| {
            if self.details.len() > CATALOG_DETAILS_LIMIT
                && !self.written.contains(path)
                && !keep(path)
            {
                self.details.remove(path);
                removed.insert(path.clone());
                false
            } else {
                self.details.contains_key(path)
            }
        });
        removed
    }
    pub fn offline_kind(&self, files: &TabFiles, path: &Path) -> Option<OfflineKind> {
        let folder = files.catalog_folder(files.position(path)?)?;
        (!folder.connected).then(|| {
            if self.not_unique.contains(&folder.volume_key) {
                OfflineKind::NotUnique
            } else {
                OfflineKind::NotConnected
            }
        })
    }

    /// Keeps the rating and turn to use when the tab is loaded again after a write.
    pub fn note_written(&mut self, path: &Path, rating: Rating, turn: Option<u16>) {
        if let Some(details) = self.details.get_mut(path) {
            details.rating = rating;
            details.turn = turn;
        }
    }

    /// Keeps the rating confirmed by the write for this hit.
    pub fn note_rating(&mut self, path: &Path, rating: Rating) {
        if let Some(details) = self.details.get_mut(path) {
            details.rating = rating;
        }
    }

    /// Keeps the turn confirmed by the write for this hit.
    pub fn note_turn(&mut self, path: &Path, turn: u16) {
        if let Some(details) = self.details.get_mut(path) {
            details.turn = Some(turn);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CatalogDetails {
    pub rating: Rating,
    pub turn: Option<u16>,
    pub xmp_capture_time: Option<String>,
}

impl CatalogDetails {
    pub fn from_hit(hit: &HitDetails) -> Self {
        Self {
            rating: Rating {
                stars: hit.stars,
                label: hit.label.clone(),
            },
            turn: hit.orientation,
            xmp_capture_time: hit.xmp_capture_time.clone(),
        }
    }
}

pub const CATALOG_DETAILS_LIMIT: usize = 5_000;

/// The listed hits in query order.
#[derive(Debug)]
pub struct CatalogFiles {
    pub files: TabFiles,
    pub links: HashMap<PathBuf, Vec<HitLink>>,
    pub not_unique: HashSet<String>,
    pub disk_names: HashMap<String, String>,
    /// The folder's volume was disconnected, independently of its hit count.
    pub folder_disconnected: bool,
}

impl Default for CatalogFiles {
    fn default() -> Self {
        Self {
            files: TabFiles::new_catalog(0),
            links: HashMap::new(),
            not_unique: HashSet::new(),
            disk_names: HashMap::new(),
            folder_disconnected: false,
        }
    }
}

pub fn offline_image_path(volume_key: &str, folder: &str, file_name: &str) -> PathBuf {
    let mut path = offline_folder_path(volume_key, folder).into_os_string();
    path.push("\\");
    path.push(file_name);
    path.into()
}

fn offline_folder_path(volume_key: &str, folder: &str) -> PathBuf {
    let mut path = String::from(r"\\?\RawStrideOffline\");
    for byte in volume_key.bytes() {
        let _ = write!(path, "{byte:02x}");
    }
    if !folder.is_empty() {
        path.push('\\');
        path.push_str(folder);
    }
    PathBuf::from(path)
}

/// Returns keys in hit order for the details read that follows the hit-list read.
pub fn catalog_hit_keys(list: &HitList) -> Result<Vec<HitKey>, CatalogError> {
    list.hits
        .iter()
        .map(|hit| {
            let (folder, volume) = list
                .folders
                .get(hit.folder as usize)
                .and_then(|folder| Some((folder, list.volumes.get(folder.volume as usize)?)))
                .ok_or_else(|| CatalogError::InvalidRecord("hit folder".into()))?;
            Ok(HitKey {
                volume_key: volume.volume_key.clone(),
                folder: folder.path.clone(),
                file_name: hit.file_name.clone(),
            })
        })
        .collect()
}

pub fn catalog_files(
    list: HitList,
    letters: &HashMap<String, char>,
) -> Result<CatalogFiles, CatalogError> {
    let count = list.hits.len();
    let mut answer = CatalogFiles {
        files: TabFiles::new_catalog(count),
        ..CatalogFiles::default()
    };
    let mut folders = vec![None; list.folders.len()];
    let mut links = list.links.into_iter().peekable();
    let capacity_error = |_| CatalogError::InvalidRecord("hit list index".into());
    for (index, hit) in list.hits.into_iter().enumerate() {
        let hit_links = links
            .next_if(|(hit_index, _)| *hit_index as usize == index)
            .map(|(_, links)| links);
        let folder_index = hit.folder as usize;
        let slot = folders
            .get_mut(folder_index)
            .ok_or_else(|| CatalogError::InvalidRecord("hit folder".into()))?;
        let folder = if let Some(folder) = *slot {
            folder
        } else {
            let folder = list
                .folders
                .get(folder_index)
                .ok_or_else(|| CatalogError::InvalidRecord("hit folder".into()))?;
            let volume = list
                .volumes
                .get(folder.volume as usize)
                .ok_or_else(|| CatalogError::InvalidRecord("hit volume".into()))?;
            let letter = letters.get(&volume.volume_key).filter(|_| volume.connected);
            let path = letter.map_or_else(
                || offline_folder_path(&volume.volume_key, &folder.path),
                |&letter| folder_on_letter(letter, &folder.path),
            );
            let folder = answer
                .files
                .add_catalog_folder(
                    &path,
                    CatalogFolder {
                        volume_key: volume.volume_key.clone(),
                        path: folder.path.clone(),
                        connected: letter.is_some(),
                    },
                )
                .map_err(capacity_error)?;
            *slot = Some(folder);
            folder
        };
        let position = match hit.position {
            Some((latitude, longitude)) => ImagePosition::At {
                latitude,
                longitude,
            },
            None if hit.flags.unreadable() => ImagePosition::Unreadable,
            None => ImagePosition::None,
        };
        let file_index = answer.files.len();
        answer
            .files
            .append_catalog_name(
                folder,
                hit.file_name.as_ref(),
                CatalogEntry {
                    flags: hit.flags,
                    position,
                },
            )
            .map_err(capacity_error)?;
        if let Some(links) = hit_links.filter(|links| !links.is_empty())
            && let Some(path) = answer.files.path(file_index)
        {
            answer.links.insert(path, links);
        }
    }
    Ok(answer)
}

/// Makes a catalog list with offline paths for synthetic hits.
#[doc(hidden)]
pub fn catalog_files_for_test(rows: &[(&str, &str, &str, CatalogEntry)]) -> TabFiles {
    catalog_files_at_for_test(rows.iter().map(|&(volume, folder, name, entry)| {
        (
            offline_image_path(volume, folder, name),
            volume,
            folder,
            false,
            entry,
        )
    }))
}

#[doc(hidden)]
pub fn catalog_files_at_for_test<'a>(
    rows: impl IntoIterator<Item = (PathBuf, &'a str, &'a str, bool, CatalogEntry)>,
) -> TabFiles {
    let mut files = TabFiles::new_catalog(0);
    for (path, volume_key, folder, connected, entry) in rows {
        let _ = files.append_catalog(
            &path,
            CatalogFolder {
                volume_key: volume_key.into(),
                path: folder.into(),
                connected,
            },
            entry,
        );
    }
    files
}

/// Both callers supply only links between images in their result. A tab supplies
/// paths in tab order, while a count only needs snapshot-local image ids.
struct ExportCandidates<'a, K> {
    active: HashSet<&'a str>,
    originals: HashMap<K, Vec<K>>,
}

impl<'a, K: Eq + std::hash::Hash + Clone> ExportCandidates<'a, K> {
    fn new(programs: &'a [ExternalProgram]) -> Self {
        Self {
            active: active_program_names(programs),
            originals: HashMap::new(),
        }
    }

    fn consider(
        &mut self,
        original: &K,
        export: &K,
        program: &str,
        name: &str,
        preserved: Option<&str>,
    ) {
        if self.active.contains(program)
            && catalog_preserved_link(preserved, name) == ExportLink::Confirmed
        {
            self.originals
                .entry(export.clone())
                .or_default()
                .push(original.clone());
        }
    }

    fn hidden(&self) -> impl Iterator<Item = (&K, &K)> {
        self.originals.iter().filter_map(|(export, originals)| {
            let original = originals
                .iter()
                .find(|original| !self.originals.contains_key(*original))?;
            Some((export, original))
        })
    }
}

/// Number shown by a newly opened smart collection without additional filters (K-Q186).
pub fn smart_collection_number(
    reader: &rawstride_catalog::Reader,
    rules: &RuleSet,
    programs: &[ExternalProgram],
    show_exports: bool,
) -> Result<u64, CatalogError> {
    smart_group_number(reader, std::slice::from_ref(rules), programs, show_exports)
}

/// Number shown by a newly opened tab with the images of several smart collections, each image
/// once (K-Q189). An export is hidden when any of the collections finds its original.
pub fn smart_group_number(
    reader: &rawstride_catalog::Reader,
    sets: &[RuleSet],
    programs: &[ExternalProgram],
    show_exports: bool,
) -> Result<u64, CatalogError> {
    let mut candidates = ExportCandidates::new(programs);
    if show_exports || candidates.active.is_empty() {
        return reader.smart_group_count(sets);
    }
    let (count, links) = reader.smart_group_count_with_exports(sets)?;
    for link in links {
        candidates.consider(
            &link.original,
            &link.export,
            &link.program,
            &link.original_name,
            link.preserved.as_deref(),
        );
    }
    // Each distinct hidden export is itself a match.
    Ok(count - candidates.hidden().count() as u64)
}

/// Hide exports under their first eligible original in tab order (P-Q27, K-Q140).
/// Only originals in the tab that are present and have an active profile can hide an export.
/// Like `hidden_exports`, a candidate export cannot serve as an original. Here subfolder
/// exports count too (K-Q148), and only confirmed links hide an export, never unread values
/// (K-Q135). Compare exact catalog identities because offline paths come from `offline_image_path`.
pub fn catalog_hidden_exports(
    files: &TabFiles,
    links: &HashMap<PathBuf, Vec<HitLink>>,
    missing: &HashSet<PathBuf>,
    programs: &[ExternalProgram],
) -> HashMap<PathBuf, PathBuf> {
    let mut candidates = ExportCandidates::new(programs);
    if candidates.active.is_empty() || links.is_empty() {
        return HashMap::new();
    }

    let images: HashMap<_, _> = (0..files.len())
        .filter_map(|index| Some((files.catalog_identity(index)?, files.path(index)?)))
        .collect();

    for index in 0..files.len() {
        let Some(original) = files.path(index).filter(|path| !missing.contains(path)) else {
            continue;
        };
        let (Some(file), Some(links)) = (files.catalog_identity(index), links.get(&original))
        else {
            continue;
        };
        for hit in links {
            let Some(export) = hit.link.export_file.as_deref() else {
                continue;
            };

            let (folder, name) = export_location(file.folder, export);
            let identity = crate::tab_files::CatalogIdentity {
                volume_key: file.volume_key,
                folder: &folder,
                file_name: name,
            };
            if let Some(path) = images.get(&identity) {
                candidates.consider(
                    &original,
                    path,
                    &hit.link.program,
                    file.file_name,
                    hit.export_preserved.as_deref(),
                );
            }
        }
    }

    candidates
        .hidden()
        .map(|(export, original)| (export.clone(), original.clone()))
        .collect()
}

/// Names the distinct parent folders using the same disambiguation as the Recent list.
/// For offline images, the labels come from the catalog's relative folders.
pub fn folder_labels(files: &TabFiles) -> HashMap<PathBuf, String> {
    let connected: Vec<_> = files
        .catalog_folders()
        .filter(|(path, folder)| folder.connected && !path.as_os_str().is_empty())
        .map(|(path, _)| path.to_path_buf())
        .collect();
    let names = folder_list_names(&connected);
    let mut labels: HashMap<_, _> = connected.into_iter().zip(names).collect();

    let mut seen = HashSet::new();
    let offline: Vec<_> = files
        .catalog_folders()
        .filter(|(_, folder)| {
            !folder.connected && !folder.path.is_empty() && seen.insert(&folder.path)
        })
        .map(|(_, folder)| PathBuf::from(&folder.path))
        .collect();
    let names = folder_list_names(&offline);
    let names: HashMap<_, _> = offline.into_iter().zip(names).collect();
    labels.extend(files.catalog_folders().filter_map(|(path, folder)| {
        let label = names
            .get(Path::new(&folder.path))
            .filter(|_| !folder.connected)?;
        Some((path.to_owned(), label.clone()))
    }));
    labels
}

/// [`list_names`] of `paths`, called only within groups of folders whose names could clash (the
/// same name, case aside), so a tab of thousands of folders is named in linear time (T609: the
/// labels are remade on every follow merge). The names are the same as one call would give, as
/// `list_names` only compares folders whose names are equal.
fn folder_list_names(paths: &[PathBuf]) -> Vec<String> {
    let mut names: Vec<String> = paths.iter().map(|path| display_name(path)).collect();
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, name) in names.iter().enumerate() {
        groups.entry(name.to_lowercase()).or_default().push(index);
    }
    for group in groups.into_values().filter(|group| group.len() > 1) {
        let members: Vec<PathBuf> = group
            .iter()
            .filter_map(|&index| paths.get(index).cloned())
            .collect();
        for (index, name) in group.into_iter().zip(list_names(&members)) {
            if let Some(slot) = names.get_mut(index) {
                *slot = name;
            }
        }
    }
    names
}

pub fn sort_by(key: SortKey) -> SortBy {
    match key {
        SortKey::Name => SortBy::Name,
        SortKey::Capture => SortBy::Capture,
        SortKey::Modified => SortBy::Modified,
        SortKey::Type => SortBy::Type,
        SortKey::Rating => SortBy::Rating,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta_filter::ImageValues;
    use rawstride_catalog::{Hit, HitEntry, HitFlags, HitFolder, HitVolume};

    fn hit_list_for_test(hits: Vec<Hit>) -> HitList {
        let mut list = HitList {
            total: hits.len() as u64,
            ..HitList::default()
        };
        for hit in hits {
            let volume = HitVolume {
                volume_key: hit.volume_key,
                connected: hit.connected,
            };
            let volume = list
                .volumes
                .iter()
                .position(|v| v == &volume)
                .unwrap_or_else(|| {
                    list.volumes.push(volume);
                    list.volumes.len() - 1
                });
            let folder = HitFolder {
                volume: volume as u32,
                path: hit.folder,
            };
            let folder = list
                .folders
                .iter()
                .position(|f| f == &folder)
                .unwrap_or_else(|| {
                    list.folders.push(folder);
                    list.folders.len() - 1
                });
            let flags = HitFlags::new(false, hit.unreadable, hit.stars == Some(-1));
            if !hit.links.is_empty() {
                list.links.push((list.hits.len() as u32, hit.links));
            }
            list.hits.push(HitEntry {
                folder: folder as u32,
                file_name: hit.file_name,
                flags,
                position: hit.position,
            });
        }
        list
    }

    fn from_hits(hits: Vec<Hit>, letters: &HashMap<String, char>) -> CatalogFiles {
        catalog_files(hit_list_for_test(hits), letters).unwrap()
    }

    fn exports_for_test(hits: Vec<Hit>) -> CatalogFiles {
        let files = catalog_files_for_test(
            &hits
                .iter()
                .map(|hit| {
                    (
                        hit.volume_key.as_str(),
                        hit.folder.as_str(),
                        hit.file_name.as_str(),
                        CatalogEntry::default(),
                    )
                })
                .collect::<Vec<_>>(),
        );
        let links = files
            .paths()
            .zip(hits.into_iter().map(|hit| hit.links))
            .filter(|(_, links)| !links.is_empty())
            .collect();
        CatalogFiles {
            files,
            links,
            ..CatalogFiles::default()
        }
    }

    fn test_tab(search: CatalogSearch, files: TabFiles) -> Tab {
        Tab {
            catalog: Some(search),
            files,
            ..Tab::default()
        }
    }

    #[test]
    fn a_month_is_shown_only_with_its_own_capture_date_row() {
        let december = CatalogKind::Month {
            year: 2026,
            month: 12,
        };
        let row = month_capture_row(2026, 12).unwrap();
        let november = month_capture_row(2026, 11).unwrap();
        assert_eq!(december.shown(std::slice::from_ref(&row)), december);
        assert_eq!(december.shown(&[november.clone(), row]), december);
        assert_eq!(december.shown(&[november]), CatalogKind::AllPhotos);
        assert_eq!(december.shown(&[]), CatalogKind::AllPhotos);

        let folder = CatalogKind::Folder {
            volume_key: "disk".into(),
            folder: "photos".into(),
            name: "Photos".into(),
        };
        assert_eq!(folder.shown(&[]), folder);
    }

    #[test]
    fn the_december_capture_range_ends_one_second_before_january() {
        assert_eq!(
            month_capture_range(2026, 12),
            Some((1_796_083_200, 1_798_761_599))
        );
    }

    #[test]
    fn moving_a_volume_changes_matching_folder_scopes_and_only_renames_the_whole_disk() {
        let kind = |disk: &str, folder: &str, name: &str| CatalogKind::Folder {
            volume_key: disk.into(),
            folder: folder.into(),
            name: name.into(),
        };
        for (before, after) in [
            (kind("old", "", "Old Disk"), kind("new", "", "New Disk")),
            (
                kind("old", r"Photos\Day", "Day"),
                kind("new", r"Photos\Day", "Day"),
            ),
            (kind("other", "", "Other"), kind("other", "", "Other")),
            (CatalogKind::AllPhotos, CatalogKind::AllPhotos),
        ] {
            let mut tab = test_tab(
                CatalogSearch {
                    kind: before.clone(),
                    ..CatalogSearch::default()
                },
                TabFiles::default(),
            );
            tab.catalog_volume_moved("old", "old", "Ignored");
            let search = tab.catalog.as_ref().unwrap();
            assert_eq!(search.kind, before);
            assert!(!search.moved);
            tab.catalog_volume_moved("old", "new", "New Disk");
            let search = tab.catalog.as_ref().unwrap();
            assert_eq!(search.kind, after);
            assert_eq!(search.moved, before != after);
            assert!(search.disk_names.is_empty());
        }
    }

    #[test]
    fn moving_a_volume_changes_known_keys_and_disk_names_in_all_photos() {
        let files = catalog_files_for_test(&[
            ("old", "Photos", "a.jpg", CatalogEntry::default()),
            ("other", "Photos", "a.jpg", CatalogEntry::default()),
        ]);
        let original = CatalogSearch {
            kind: CatalogKind::AllPhotos,
            folder_disconnected: true,
            not_unique: HashSet::from(["old".into(), "other".into()]),
            disk_names: HashMap::from([
                ("old".into(), "Old Disk".into()),
                ("other".into(), "Other Disk".into()),
            ]),
            ..CatalogSearch::default()
        };
        let mut tab = test_tab(original.clone(), files);
        let before = tab.clone();
        tab.catalog_volume_moved("old", "old", "Ignored");
        assert_eq!(tab, before);

        tab.catalog_volume_moved("old", "new", "New Disk");
        assert_eq!(
            tab.catalog.unwrap(),
            CatalogSearch {
                not_unique: HashSet::from(["other".into()]),
                disk_names: HashMap::from([
                    ("new".into(), "New Disk".into()),
                    ("other".into(), "Other Disk".into()),
                ]),
                moved: true,
                ..original
            }
        );
        assert_eq!(tab.files.to_vec(), before.files.to_vec());
        assert_eq!(tab.files.catalog_identity(0).unwrap().volume_key, "new");
        assert_eq!(tab.files.catalog_identity(1).unwrap().volume_key, "other");
    }

    #[test]
    fn moving_a_volume_retires_its_conflict_key_even_without_a_disk_name() {
        let mut tab = test_tab(
            CatalogSearch {
                not_unique: HashSet::from(["old".into(), "other".into()]),
                disk_names: HashMap::from([("new".into(), "Existing Name".into())]),
                ..CatalogSearch::default()
            },
            TabFiles::default(),
        );
        tab.catalog_volume_moved("old", "new", "New Disk");
        let search = tab.catalog.unwrap();
        assert_eq!(search.not_unique, HashSet::from(["other".into()]));
        assert_eq!(
            search.disk_names,
            HashMap::from([("new".into(), "Existing Name".into())])
        );
        assert!(!search.moved);
    }

    #[cfg(windows)]
    #[test]
    fn a_tab_keeps_its_current_image_when_the_moved_volume_gets_new_paths() {
        use crate::meta_filter::Filter as MetaFilter;
        use crate::{Filter, SortOrder, Tabs};

        let order = SortOrder {
            key: SortKey::Name,
            descending: false,
        };
        let files = |key: &str, letter: char, connected| {
            from_hits(
                ["a.jpg", "b.jpg"]
                    .into_iter()
                    .map(|file_name| Hit {
                        volume_key: key.into(),
                        connected,
                        folder: "Photos".into(),
                        file_name: file_name.into(),
                        stars: None,
                        label: None,
                        orientation: None,
                        xmp_capture_time: None,
                        position: None,
                        unreadable: false,
                        values: ImageValues::new(file_name),
                        links: Vec::new(),
                    })
                    .collect(),
                &HashMap::from([(key.into(), letter)]),
            )
        };
        for connected in [false, true] {
            let mut tabs = Tabs::default();
            let mut initial = files("old", 'E', connected);
            initial.folder_disconnected = !connected;
            tabs.open_catalog(
                CatalogKind::Folder {
                    volume_key: "old".into(),
                    folder: "Photos".into(),
                    name: "Photos".into(),
                },
                Filter::default(),
                MetaFilter::default(),
                order,
                initial,
                (0, 0),
            )
            .unwrap();
            let tab = tabs.active_mut().unwrap();
            tab.current = 1;
            let old_path = tab.files.path(tab.current).unwrap();
            assert_eq!(tab.files.is_offline(&old_path), !connected);
            tab.catalog_volume_moved("old", "new", "New Disk");

            tabs.set_catalog_files(0, order, files("new", 'F', true), (0, 0))
                .unwrap();

            let tab = tabs.active().unwrap();
            assert_eq!(tab.current, 1);
            assert_eq!(
                tab.files.path(tab.current).unwrap(),
                Path::new(r"F:\Photos\b.jpg")
            );
            let search = tab.catalog.as_ref().unwrap();
            assert!(!search.moved);
            assert!(!search.folder_disconnected);
            assert!(tab.files.offline_paths().next().is_none());
        }
    }

    #[test]
    fn moving_a_catalog_folder_updates_only_matching_tab_scopes_and_names() {
        for (disk, folder, to, expected_folder, expected_name, moved) in [
            (
                "one",
                "Old",
                r"Somewhere\New",
                r"Somewhere\New",
                "New",
                true,
            ),
            (
                "one",
                r"Old\Day",
                r"Somewhere\New",
                r"Somewhere\New\Day",
                "Kept",
                true,
            ),
            ("one", "Old", "", "", "Kept", true),
            ("one", r"Old\Day", "", "Day", "Kept", true),
            ("one", "Old2", "New", "Old2", "Kept", false),
            ("two", "Old", "New", "Old", "Kept", false),
            ("one", "Old", "Old", "Old", "Kept", false),
        ] {
            let kind = |folder: &str, name: &str| CatalogKind::Folder {
                volume_key: disk.into(),
                folder: folder.into(),
                name: name.into(),
            };
            let mut tab = test_tab(
                CatalogSearch {
                    kind: kind(folder, "Kept"),
                    ..CatalogSearch::default()
                },
                TabFiles::default(),
            );
            tab.catalog_folder_moved("one", "Old", to);
            let search = tab.catalog.unwrap();
            assert_eq!(search.kind, kind(expected_folder, expected_name));
            assert_eq!(search.moved, moved);
        }
    }

    #[test]
    fn moving_a_catalog_folder_updates_known_identities_under_their_old_keys() {
        let cases = [
            ("root.jpg", "one", "Old", "New"),
            ("child.jpg", "one", r"Old\Day", r"New\Day"),
            ("similar.jpg", "one", "Old2", "Old2"),
            ("other.jpg", "two", "Old", "Old"),
        ];
        let rows =
            cases.map(|(name, disk, folder, _)| (disk, folder, name, CatalogEntry::default()));
        let mut tab = test_tab(CatalogSearch::default(), catalog_files_for_test(&rows));
        tab.catalog_folder_moved("one", "Old", "New");
        let search = tab.catalog.unwrap();
        assert!(search.moved);
        assert_eq!(search.kind, CatalogKind::Search);
        assert_eq!(tab.files.len(), cases.len());
        for (name, disk, folder, expected_folder) in cases {
            let path = offline_image_path(disk, folder, name);
            let file = tab.files.catalog_identity_of(&path).unwrap();
            assert_eq!(file.folder, expected_folder);
            assert_eq!(file.volume_key, disk);
            assert_eq!(file.file_name, name);
        }
    }

    #[test]
    fn catalog_kinds_give_their_query_scopes() {
        for (kind, scope) in [
            (CatalogKind::Search, Scope::Search),
            (CatalogKind::AllPhotos, Scope::Search),
            (
                CatalogKind::Month {
                    year: 2024,
                    month: 3,
                },
                Scope::Search,
            ),
            (CatalogKind::Undated, Scope::Undated),
            (
                CatalogKind::Folder {
                    volume_key: "disk".into(),
                    folder: "photos".into(),
                    name: "Photos".into(),
                },
                Scope::Folder {
                    volume_key: "disk",
                    folder: "photos",
                },
            ),
            (CatalogKind::LastImport, Scope::LastImport),
            (CatalogKind::Missing, Scope::Missing),
            (CatalogKind::Unreadable, Scope::Unreadable),
        ] {
            assert_eq!(kind.scope(), scope);
        }
    }

    #[cfg(windows)]
    #[test]
    fn offline_paths_are_distinct_and_fail_quickly() {
        let path = offline_image_path("{1234-ABCD}", "", "a.jpg");
        assert_eq!(
            path,
            Path::new(r"\\?\RawStrideOffline\7b313233342d414243447d\a.jpg")
        );
        let paths = HashSet::from([
            path.clone(),
            offline_image_path("[1234-ABCD]", "", "a.jpg"),
            offline_image_path("{1234-ABCD}", r"photos\one", "a.jpg"),
            offline_image_path("{1234-ABCD}", r"photos\two", "a.jpg"),
            offline_image_path("{1234-ABCD}", "", "b.jpg"),
        ]);
        assert_eq!(paths.len(), 5);
        let start = std::time::Instant::now();
        assert!(std::fs::metadata(&path).is_err());
        assert!(std::fs::canonicalize(&path).is_err());
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
    }

    #[cfg(windows)]
    #[test]
    fn catalog_files_follow_hit_order_and_keep_offline_hit_identities() {
        use crate::meta_filter::{Field, Value};

        let hit = |disk: &str, folder: &str, title: &str, stars, label: &str, turn, time: &str| {
            let mut values = ImageValues::new("x.arw");
            values.set_exif(Vec::new());
            values.set_iptc(vec![(Field::Title, Value::Text(title.into()))]);
            Hit {
                volume_key: disk.into(),
                connected: true,
                folder: folder.into(),
                file_name: "x.arw".into(),
                stars: Some(stars),
                label: Some(label.into()),
                orientation: Some(turn),
                xmp_capture_time: Some(time.into()),
                position: None,
                unreadable: false,
                values,
                links: Vec::new(),
            }
        };
        let mut offline = hit("offline", "b", "Eagle", 2, "Red", 1, "2023:02:03 04:05:06");
        offline.connected = false;
        let hits = vec![
            hit("first", "a", "Osprey", 4, "Green", 6, "2024:02:03 04:05:06"),
            offline,
            hit("lost", "", "Hawk", 3, "Blue", 8, "2019:02:03 04:05:06"),
        ];
        let files = from_hits(
            hits,
            &HashMap::from([("first".into(), 'E'), ("offline".into(), 'G')]),
        );
        let offline = offline_image_path("offline", "b", "x.arw");
        let lost = offline_image_path("lost", "", "x.arw");
        let paths = files.files.to_vec();
        assert_eq!(
            paths,
            [PathBuf::from(r"E:\a\x.arw"), offline.clone(), lost.clone()]
        );
        assert_eq!(
            files.files.offline_paths().collect::<HashSet<_>>(),
            HashSet::from([offline, lost])
        );
        assert_eq!(files.files.len(), 3);
        for (index, (disk, folder)) in [("first", "a"), ("offline", "b"), ("lost", "")]
            .into_iter()
            .enumerate()
        {
            let identity = files.files.catalog_identity(index).unwrap();
            assert_eq!(
                (identity.volume_key, identity.folder, identity.file_name),
                (disk, folder, "x.arw")
            );
        }
    }

    #[test]
    fn catalog_files_keep_both_hits_and_their_links_without_details() {
        let list = hit_list_for_test(vec![
            catalog_hit(
                "photos",
                "removed.arw",
                vec![editor_export("Editor", "out.jpg", None)],
            ),
            catalog_hit(
                "photos",
                "kept.arw",
                vec![editor_export("Editor", "kept.jpg", None)],
            ),
        ]);
        let answer = catalog_files(list, &HashMap::new()).unwrap();
        let first = offline_image_path("disk", "photos", "removed.arw");
        let second = offline_image_path("disk", "photos", "kept.arw");
        assert_eq!(answer.files.to_vec(), [first.clone(), second.clone()]);
        assert_eq!(
            answer.links,
            HashMap::from([
                (first, vec![editor_export("Editor", "out.jpg", None)]),
                (second, vec![editor_export("Editor", "kept.jpg", None)]),
            ])
        );
    }

    fn editor_export(program: &str, file: &str, preserved: Option<&str>) -> HitLink {
        HitLink {
            link: rawstride_catalog::EditorLink {
                position: 0,
                program: program.into(),
                edit_file: None,
                edit_mtime_ns: None,
                export_file: Some(file.into()),
                export_mtime_ns: None,
            },
            export_preserved: preserved.map(str::to_owned),
        }
    }

    fn catalog_hit(folder: &str, file_name: &str, links: Vec<HitLink>) -> Hit {
        Hit {
            volume_key: "disk".into(),
            connected: false,
            folder: folder.into(),
            file_name: file_name.into(),
            stars: None,
            label: None,
            orientation: None,
            xmp_capture_time: None,
            position: None,
            unreadable: false,
            values: ImageValues::new(file_name),
            links,
        }
    }

    #[test]
    fn catalog_files_keep_positions_by_connected_and_offline_path() {
        let mut connected = catalog_hit("photos", "a.arw", vec![]);
        connected.connected = true;
        connected.position = Some((-33.5, 151.25));
        let mut offline = catalog_hit("photos", "b.arw", vec![]);
        offline.position = Some((59.0, 18.0));
        offline.unreadable = true;
        let absent = catalog_hit("photos", "c.arw", vec![]);
        let mut unreadable = catalog_hit("photos", "d.arw", vec![]);
        unreadable.unreadable = true;
        let files = from_hits(
            vec![connected, offline, absent, unreadable],
            &HashMap::from([("disk".into(), 'E')]),
        );
        assert_eq!(
            files
                .files
                .paths()
                .enumerate()
                .map(|(index, path)| { (path, files.files.catalog_entry(index).unwrap().position) })
                .collect::<HashMap<_, _>>(),
            HashMap::from([
                (
                    folder_on_letter('E', "photos").join("a.arw"),
                    ImagePosition::At {
                        latitude: -33.5,
                        longitude: 151.25,
                    },
                ),
                (
                    offline_image_path("disk", "photos", "b.arw"),
                    ImagePosition::At {
                        latitude: 59.0,
                        longitude: 18.0,
                    },
                ),
                (
                    offline_image_path("disk", "photos", "c.arw"),
                    ImagePosition::None,
                ),
                (
                    offline_image_path("disk", "photos", "d.arw"),
                    ImagePosition::Unreadable,
                ),
            ])
        );
    }

    fn editor_program(name: &str) -> ExternalProgram {
        ExternalProgram {
            name: name.into(),
            path: PathBuf::from("editor.exe"),
            profile: crate::dxo_photolab_profile(),
        }
    }

    #[cfg(windows)]
    #[test]
    fn catalog_files_keep_links_by_connected_and_offline_path() {
        let connected_link = editor_export("Editor", "a-out.jpg", Some("a.arw"));
        let offline_link = editor_export("Editor", "b-out.jpg", None);
        let mut connected = catalog_hit("photos", "a.arw", vec![connected_link.clone()]);
        connected.connected = true;
        let files = from_hits(
            vec![
                connected,
                catalog_hit("photos", "b.arw", vec![offline_link.clone()]),
                catalog_hit("photos", "c.arw", vec![]),
            ],
            &HashMap::from([("disk".into(), 'E')]),
        );
        assert_eq!(
            files.links,
            HashMap::from([
                (PathBuf::from(r"E:\photos\a.arw"), vec![connected_link]),
                (
                    offline_image_path("disk", "photos", "b.arw"),
                    vec![offline_link]
                ),
            ])
        );
    }

    #[test]
    fn catalog_hides_confirmed_offline_exports_next_to_the_original_and_in_subfolders() {
        let mut other_disk = catalog_hit("Exports", "out.jpg", vec![]);
        other_disk.volume_key = "other".into();
        let answer = exports_for_test(vec![
            catalog_hit(
                "",
                "original.arw",
                vec![
                    editor_export("Editor", "out.jpg", Some("ORIGINAL.ARW")),
                    editor_export("Editor", r"Exports\out.jpg", Some("original.arw")),
                ],
            ),
            catalog_hit("", "out.jpg", vec![]),
            catalog_hit("Exports", "out.jpg", vec![]),
            catalog_hit("exports", "out.jpg", vec![]),
            catalog_hit("Exports", "OUT.jpg", vec![]),
            other_disk,
        ]);
        let original = offline_image_path("disk", "", "original.arw");
        assert_eq!(
            catalog_hidden_exports(
                &answer.files,
                &answer.links,
                &HashSet::new(),
                &[editor_program("Editor")],
            ),
            HashMap::from([
                (offline_image_path("disk", "", "out.jpg"), original.clone()),
                (offline_image_path("disk", "Exports", "out.jpg"), original),
            ])
        );
    }

    #[test]
    fn catalog_hides_shared_exports_only_under_the_confirmed_raw_in_the_tab() {
        let answer = exports_for_test(vec![
            catalog_hit(
                "photos",
                "IMG_1.JPG",
                vec![editor_export("Editor", "IMG_1_DxO.jpg", Some("IMG_1.ARW"))],
            ),
            catalog_hit(
                "photos",
                "IMG_1.ARW",
                vec![
                    editor_export("Editor", "IMG_1_DxO.jpg", Some("IMG_1.ARW")),
                    editor_export("Editor", "unread.jpg", None),
                    editor_export("Editor", "absent.jpg", Some("")),
                    editor_export("Editor", "unlisted.jpg", Some("IMG_1.ARW")),
                ],
            ),
            catalog_hit("photos", "IMG_1_DxO.jpg", vec![]),
            catalog_hit("photos", "unread.jpg", vec![]),
            catalog_hit("photos", "absent.jpg", vec![]),
            catalog_hit("photos", "unlisted.jpg", vec![]),
        ]);
        let programs = [editor_program("Editor")];
        let hidden = |files: &TabFiles, missing: &HashSet<PathBuf>| {
            catalog_hidden_exports(files, &answer.links, missing, &programs)
        };
        let paths = answer.files.to_vec();
        let mut files = answer.files.clone();
        files.take(5);
        let raw = &paths[1];
        assert_eq!(
            hidden(&files, &HashSet::new()),
            HashMap::from([(paths[2].clone(), raw.clone())])
        );
        let mut without_raw = files.clone();
        without_raw.keep(|path| path != raw);
        assert!(hidden(&without_raw, &HashSet::new()).is_empty());
        assert!(hidden(&files, &HashSet::from([raw.clone()])).is_empty());
    }

    #[test]
    fn catalog_candidate_exports_cannot_hide_other_exports() {
        let answer = exports_for_test(vec![
            catalog_hit(
                "photos",
                "a.jpg",
                vec![editor_export("Editor", "b.jpg", Some("a.jpg"))],
            ),
            catalog_hit(
                "photos",
                "b.jpg",
                vec![editor_export("Editor", "c.jpg", Some("b.jpg"))],
            ),
            catalog_hit("photos", "c.jpg", vec![]),
        ]);
        let paths = answer.files.to_vec();
        assert_eq!(
            catalog_hidden_exports(
                &answer.files,
                &answer.links,
                &HashSet::new(),
                &[editor_program("Editor")],
            ),
            HashMap::from([(paths[1].clone(), paths[0].clone())])
        );
    }

    #[test]
    fn catalog_uses_the_first_eligible_original_with_an_active_profile() {
        let answer = exports_for_test(vec![
            catalog_hit(
                "photos",
                "original.arw",
                vec![editor_export(
                    "First",
                    r"Exports\out.jpg",
                    Some("original.arw"),
                )],
            ),
            catalog_hit(
                r"photos\Exports",
                "original.arw",
                vec![editor_export("Second", "out.jpg", Some("original.arw"))],
            ),
            catalog_hit(r"photos\Exports", "out.jpg", vec![]),
        ]);
        let mut programs = [editor_program("First"), editor_program("Second")];
        let hidden = |programs: &[ExternalProgram]| {
            catalog_hidden_exports(&answer.files, &answer.links, &HashSet::new(), programs)
        };
        let paths = answer.files.to_vec();
        let export = &paths[2];
        assert_eq!(
            hidden(&programs),
            HashMap::from([(export.clone(), paths[0].clone())])
        );
        programs[0].profile = Default::default();
        assert_eq!(
            hidden(&programs),
            HashMap::from([(export.clone(), paths[1].clone())])
        );
        assert!(hidden(&programs[..1]).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn folder_labels_disambiguate_only_distinct_folders_with_the_same_name() {
        let first = PathBuf::from(r"E:\2024\fåglar");
        let second = PathBuf::from(r"G:\2019\fåglar");
        let name = |files: Vec<PathBuf>| {
            folder_labels(&catalog_files_at_for_test(
                files
                    .into_iter()
                    .map(|path| (path, "disk", "", true, CatalogEntry::default())),
            ))
        };
        assert_eq!(
            name(vec![first.join("x.arw"), first.join("y.arw")]),
            HashMap::from([(first.clone(), "fåglar".into())])
        );
        assert_eq!(
            name(vec![
                first.join("x.arw"),
                second.join("x.arw"),
                first.join("y.arw")
            ]),
            HashMap::from([
                (first, "fåglar (2024)".into()),
                (second, "fåglar (2019)".into())
            ])
        );
    }

    #[cfg(windows)]
    #[test]
    fn offline_folder_labels_use_catalog_names_and_skip_the_disk_top() {
        let archive = offline_image_path("first", "synthetic-a", "x.arw");
        let backup = offline_image_path("second", "synthetic-b", "x.arw");
        let archive_on_another_disk = offline_image_path("third", "synthetic-c", "x.arw");
        let top = offline_image_path("first", "", "x.arw");
        let connected = PathBuf::from(r"E:\Photos\2019\x.arw");
        let row = |path: &Path, folder: &'static str, connected| {
            (
                path.to_path_buf(),
                "disk",
                folder,
                connected,
                CatalogEntry::default(),
            )
        };
        let labels = folder_labels(&catalog_files_at_for_test([
            row(&archive, r"Archive\2019", false),
            row(&top, "", false),
        ]));
        assert_eq!(
            labels,
            HashMap::from([(archive.parent().unwrap().into(), "2019".into())])
        );
        assert_eq!(
            folder_labels(&catalog_files_at_for_test([
                row(&archive, r"Archive\2019", false),
                row(&backup, r"Backup\2019", false),
                row(&archive_on_another_disk, r"Archive\2019", false),
                row(&top, "", false),
                row(&connected, r"Photos\2019", true),
            ])),
            HashMap::from([
                (archive.parent().unwrap().into(), "2019 (Archive)".into()),
                (backup.parent().unwrap().into(), "2019 (Backup)".into()),
                (
                    archive_on_another_disk.parent().unwrap().into(),
                    "2019 (Archive)".into()
                ),
                (connected.parent().unwrap().into(), "2019".into()),
            ])
        );
    }

    #[test]
    fn note_written_changes_only_the_written_paths_rating_and_turn() {
        let first = PathBuf::from("first.arw");
        let second = PathBuf::from("second.arw");
        let original = CatalogDetails {
            xmp_capture_time: Some("2024:02:03 04:05:06".into()),
            ..CatalogDetails::default()
        };
        let mut search = CatalogSearch {
            details: HashMap::from([
                (first.clone(), original.clone()),
                (second.clone(), original.clone()),
            ]),
            ..CatalogSearch::default()
        };
        let rating = Rating {
            stars: Some(5),
            label: Some("Green".into()),
        };
        search.note_written(&first, rating.clone(), Some(8));
        search.note_written(Path::new("absent.arw"), Rating::default(), None);
        assert_eq!(
            search.details,
            HashMap::from([
                (
                    first,
                    CatalogDetails {
                        rating,
                        turn: Some(8),
                        ..original.clone()
                    }
                ),
                (second, original),
            ])
        );
    }

    #[test]
    fn note_rating_and_note_turn_each_change_only_the_written_value() {
        let path = PathBuf::from("online.arw");
        let original = CatalogDetails {
            turn: Some(6),
            xmp_capture_time: Some("2024:02:03 04:05:06".into()),
            ..CatalogDetails::default()
        };
        let mut search = CatalogSearch {
            details: HashMap::from([(path.clone(), original.clone())]),
            ..CatalogSearch::default()
        };
        let rating = Rating {
            stars: Some(4),
            label: Some("Green".into()),
        };
        search.note_rating(&path, rating.clone());
        let mut expected = CatalogDetails { rating, ..original };
        assert_eq!(search.details[&path], expected);

        search.note_turn(&path, 3);
        expected.turn = Some(3);
        let absent = Path::new("absent.arw");
        search.note_rating(absent, Rating::default());
        search.note_turn(absent, 8);
        assert_eq!(search.details, HashMap::from([(path, expected)]));
    }

    #[test]
    fn trim_details_keeps_an_image_written_in_the_tab_past_the_cap() {
        let paths: Vec<_> = (0..CATALOG_DETAILS_LIMIT + 2)
            .map(|index| PathBuf::from(format!("catalog-{index}.jpg")))
            .collect();
        let mut search = CatalogSearch {
            details: paths
                .iter()
                .map(|path| (path.clone(), CatalogDetails::default()))
                .collect(),
            detail_order: paths.iter().cloned().collect(),
            written: HashSet::from([paths[0].clone()]),
            ..CatalogSearch::default()
        };
        let removed = search.trim_details(|_| false);
        assert_eq!(removed, HashSet::from([paths[1].clone(), paths[2].clone()]));
        assert_eq!(search.details.len(), CATALOG_DETAILS_LIMIT);
        assert!(search.details.contains_key(&paths[0]));
    }

    #[test]
    fn sort_by_maps_each_sort_key() {
        for (key, expected) in crate::sort::SORT_KEYS.into_iter().zip([
            SortBy::Name,
            SortBy::Capture,
            SortBy::Modified,
            SortBy::Type,
            SortBy::Rating,
        ]) {
            assert_eq!(sort_by(key), expected);
        }
    }
}
