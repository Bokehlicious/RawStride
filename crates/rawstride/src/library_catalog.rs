//! Rows and actions for the catalog section of the library, and the rows of the Collections
//! section below it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use rawstride_catalog::{LibrarySummary, RootRow};

use crate::catalog_tab::CatalogKind;
use crate::catalog_volumes::{RootState, folder_on_letter, lies_under, moved_path, root_state};
use crate::collection_numbers::NumberedRow;
use crate::library::{Drive, DriveKind, folder_key};
use crate::library_text::{
    CatalogRowText, catalog_folder_row_text, catalog_library_disk_name, catalog_row_text,
    collection_number_row_text, collection_row_text,
};
use crate::smart_collections::{CollectionId, GroupId, SmartCollection, SmartCollections};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CatalogRowId {
    AllPhotos,
    Year(i32),
    Month(i32, u8),
    Undated,
    LastImport,
    Missing,
    Unreadable,
    Disk(String),
    Folder { volume_key: String, path: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum CatalogRowAction {
    Catalog(CatalogKind),
    Open(PathBuf),
}

#[derive(Debug)]
pub struct CatalogRow {
    pub id: CatalogRowId,
    pub text: String,
    /// The text without "(not found)", for a tab's name.
    pub name: String,
    pub action: Option<CatalogRowAction>,
    pub drive: Option<DriveKind>,
    pub not_found_root: bool,
    /// A folder under a found catalog folder that is no longer on its connected disk (ADR 0030
    /// K-Q177).
    pub not_found_folder: bool,
    /// The path of the catalog folder above, for a folder under one.
    catalog_folder: Option<String>,
    pub not_connected_disk: bool,
    children: Vec<CatalogRow>,
}

/// A smart collection's row (ADR 0030 K-Q179).
#[derive(Clone, Debug, PartialEq)]
pub struct CollectionRow {
    pub id: CollectionId,
    pub text: String,
    /// The tab a click opens; `None` for a collection whose rules are not known.
    pub kind: Option<CatalogKind>,
}

impl CollectionRow {
    pub fn selected(&self, kind: Option<&CatalogKind>) -> bool {
        matches!(kind, Some(CatalogKind::Collection { id, .. }) if *id == self.id)
    }

    /// Shows the number of images, or the name alone while it is not known. A collection that
    /// cannot be opened has none.
    pub fn show_number(&mut self, images: Option<u64>) {
        if let Some(CatalogKind::Collection { name, .. }) = &self.kind {
            self.text = numbered_text(name, images);
        }
    }
}

fn numbered_text(name: &str, images: Option<u64>) -> String {
    match images {
        Some(images) => collection_number_row_text(name, images),
        None => collection_row_text(name, true),
    }
}

/// The rows in the order of the library's folder names; equal names by their identity.
pub fn collection_rows(collections: &[SmartCollection]) -> Vec<CollectionRow> {
    let mut collections: Vec<_> = collections.iter().collect();
    collections.sort_by_cached_key(|collection| (name_order(collection.name()), collection.id()));
    collections
        .into_iter()
        .map(|collection| CollectionRow {
            id: collection.id(),
            text: collection_row_text(collection.name(), collection.rules().is_some()),
            kind: collection.rules().map(|rules| CatalogKind::Collection {
                id: collection.id(),
                name: collection.name().to_owned(),
                rules: rules.clone(),
            }),
        })
        .collect()
}

/// The order of the library's folder names.
fn name_order(name: &str) -> (String, String) {
    (name.to_lowercase(), name.to_owned())
}

/// The row of a group of smart collections (ADR 0030 K-Q188). What its tab shows is not kept here:
/// `group_kinds` gathers it when a tab needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRow {
    pub id: GroupId,
    pub name: String,
    /// The name, with the number of images while it is known.
    pub text: String,
}

impl GroupRow {
    pub fn selected(&self, kind: Option<&CatalogKind>) -> bool {
        matches!(kind, Some(CatalogKind::Group { id, .. }) if *id == self.id)
    }
}

/// A row as the section Collections draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CollectionTreeRow<'a> {
    Group { row: &'a GroupRow, unfolded: bool },
    Collection(&'a CollectionRow),
}

/// Where a row of a level is found.
#[derive(Clone, Copy, Debug)]
enum LevelRow {
    /// In `CollectionTree::groups`.
    Group(usize),
    /// In the rows that `collection_rows` made.
    Collection(usize),
}

/// The groups of the section Collections and what each level holds: groups first, then
/// collections, each in the order of `collection_rows` (ADR 0030 K-Q191). Groups can lie in each
/// other thousands deep, so nothing here is nested or recursive.
#[derive(Debug, Default)]
pub struct CollectionTree {
    groups: Vec<GroupRow>,
    /// The rows of each group that holds something, and of the top level (`None`).
    levels: HashMap<Option<GroupId>, Vec<LevelRow>>,
    /// Where each row is found: a group in `groups`, a collection in the rows of `collection_rows`.
    at: HashMap<NumberedRow, usize>,
}

impl CollectionTree {
    /// `rows` are the rows that `collection_rows` made of the same list.
    pub fn new(list: &SmartCollections, rows: &[CollectionRow]) -> Self {
        let mut tree = Self::default();
        let mut groups: Vec<_> = list.groups().iter().collect();
        groups.sort_by_cached_key(|group| (name_order(group.name()), group.id()));
        for (index, group) in groups.into_iter().enumerate() {
            tree.groups.push(GroupRow {
                id: group.id(),
                name: group.name().to_owned(),
                text: numbered_text(group.name(), None),
            });
            tree.at.insert(group.id().into(), index);
            let level = tree.levels.entry(group.place()).or_default();
            level.push(LevelRow::Group(index));
        }
        let places: HashMap<_, _> = list
            .collections()
            .iter()
            .map(|collection| (collection.id(), collection.place()))
            .collect();
        for (index, row) in rows.iter().enumerate() {
            tree.at.insert(row.id.into(), index);
            let place = places.get(&row.id).copied().flatten();
            let level = tree.levels.entry(place).or_default();
            level.push(LevelRow::Collection(index));
        }
        tree
    }

    /// Whether there is neither a group nor a collection.
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    /// Shows the number of images in one row of the tree or of `rows`, or its name alone while the
    /// number is not known.
    pub fn show_number(
        &mut self,
        rows: &mut [CollectionRow],
        row: NumberedRow,
        images: Option<u64>,
    ) {
        let Some(&index) = self.at.get(&row) else {
            return;
        };
        match row {
            NumberedRow::Collection(_) => {
                if let Some(row) = rows.get_mut(index) {
                    row.show_number(images);
                }
            }
            NumberedRow::Group(_) => {
                if let Some(row) = self.groups.get_mut(index) {
                    row.text = numbered_text(&row.name, images);
                }
            }
        }
    }

    /// `show_number` for every row.
    pub fn show_numbers(
        &mut self,
        rows: &mut [CollectionRow],
        number: impl Fn(NumberedRow) -> Option<u64>,
    ) {
        for row in rows {
            row.show_number(number(row.id.into()));
        }
        for row in &mut self.groups {
            row.text = numbered_text(&row.name, number(row.id.into()));
        }
    }

    /// The rows to draw with their depths: those of a group follow it when it is `unfolded`.
    pub fn visible_rows<'a>(
        &'a self,
        rows: &'a [CollectionRow],
        unfolded: &BTreeSet<GroupId>,
    ) -> Vec<(usize, CollectionTreeRow<'a>)> {
        let level = |place| self.levels.get(&place).into_iter().flatten();
        let mut visible = Vec::new();
        // The levels being gone through, each inside the one before it.
        let mut open = vec![level(None)];
        while let Some(mut rest) = open.pop() {
            let Some(row) = rest.next() else {
                continue;
            };
            let depth = open.len();
            open.push(rest);
            match *row {
                LevelRow::Group(index) => {
                    let Some(row) = self.groups.get(index) else {
                        continue;
                    };
                    let unfolded = unfolded.contains(&row.id);
                    visible.push((depth, CollectionTreeRow::Group { row, unfolded }));
                    if unfolded {
                        open.push(level(Some(row.id)));
                    }
                }
                LevelRow::Collection(index) => {
                    let row = rows.get(index).map(CollectionTreeRow::Collection);
                    visible.extend(row.map(|row| (depth, row)));
                }
            }
        }
        visible
    }
}

/// What the tab of each of the groups `wanted` shows; a group that is not in the list has none.
/// The rules are gathered in the order of the list, never in the rows' order, so that a new name
/// or a move within the group leaves them the same.
pub fn group_kinds(
    list: &SmartCollections,
    wanted: impl IntoIterator<Item = GroupId>,
) -> HashMap<GroupId, CatalogKind> {
    let names: HashMap<_, _> = list
        .groups()
        .iter()
        .map(|group| (group.id(), group.name()))
        .collect();
    let mut inside: HashMap<GroupId, Vec<GroupId>> = HashMap::new();
    for group in list.groups() {
        if let Some(place) = group.place() {
            inside.entry(place).or_default().push(group.id());
        }
    }
    let mut kinds = HashMap::new();
    for id in wanted {
        let Some(name) = names.get(&id) else {
            continue;
        };
        let mut held = HashSet::from([id]);
        let mut next = vec![id];
        while let Some(at) = next.pop() {
            let below = inside.get(&at).into_iter().flatten().copied();
            next.extend(below.filter(|&group| held.insert(group)));
        }
        let mut sets = Vec::new();
        let mut left_out = 0;
        for collection in list.collections() {
            if !collection
                .place()
                .is_some_and(|place| held.contains(&place))
            {
                continue;
            }
            match collection.rules() {
                Some(rules) => sets.push(rules.clone()),
                None => left_out += 1,
            }
        }
        let kind = CatalogKind::Group {
            id,
            name: (*name).to_owned(),
            sets: sets.into(),
            left_out,
        };
        kinds.insert(id, kind);
    }
    kinds
}

impl CatalogRowId {
    /// The disk's key and the path on it that a Folder rule keeps for this row; a disk's own row is
    /// the empty path. `None` for a row that is no disk or folder.
    pub fn rule_place(&self) -> Option<(&str, &str)> {
        match self {
            Self::Disk(volume_key) => Some((volume_key, "")),
            Self::Folder { volume_key, path } => Some((volume_key, path)),
            _ => None,
        }
    }

    /// Drive letters can change between the library query and opening the menu.
    pub fn connected_folder(&self) -> Option<PathBuf> {
        let Self::Folder { volume_key, path } = self else {
            return None;
        };
        found_letter(volume_key, path).map(|letter| folder_on_letter(letter, path))
    }
}

/// The letter of the connected disk `volume_key` when the folder `path` is found on it now.
fn found_letter(volume_key: &str, path: &str) -> Option<char> {
    let drives = crate::library::read_drives();
    let RootState::Connected(letter) = root_state(volume_key, path, &drives, Path::is_dir) else {
        return None;
    };
    let place = crate::catalog_volumes::catalog_place(&folder_on_letter(letter, path)).ok()?;
    (place.volume_key == volume_key).then_some(letter)
}

/// A stored path in the form Windows does not rewrite: a name that ends in a dot or a space is
/// not read as its neighbour without it.
fn verbatim(letter: char, path: &str) -> PathBuf {
    PathBuf::from(format!(r"\\?\{letter}:\{path}"))
}

/// Whether the disk answers that nothing is at `path`; a link is not followed, and any other
/// error says nothing about the folder.
pub(crate) fn not_on_disk(letter: char, path: &str) -> bool {
    std::fs::symlink_metadata(verbatim(letter, path))
        .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

/// The full path of the catalog's folder `path` when it is known to be gone from its disk (ADR
/// 0030 K-Q177): it lies under a catalog folder of `roots` that is found on its connected disk, no
/// catalog folder is the folder or lies in it, and the first parent that exists, no higher than
/// that catalog folder, can be read and does not hold the next folder of the path.
pub fn known_missing_folder(roots: &[RootRow], volume_key: &str, path: &str) -> Option<PathBuf> {
    let folder_key = path.to_lowercase();
    let mut above: Option<&str> = None;
    for root in roots.iter().filter(|root| root.volume_key == volume_key) {
        if lies_under(&root.path.to_lowercase(), &folder_key) {
            return None;
        }
        if lies_under(path, &root.path) && above.is_none_or(|path| path.len() < root.path.len()) {
            above = Some(&root.path);
        }
    }
    let above = above?;
    let letter = found_letter(volume_key, above)?;
    let mut child = path;
    loop {
        let (parent, name) = child.rsplit_once('\\').unwrap_or(("", child));
        match std::fs::read_dir(verbatim(letter, parent)) {
            Ok(entries) => {
                let name = name.to_lowercase();
                for entry in entries {
                    if entry.ok()?.file_name().to_string_lossy().to_lowercase() == name {
                        return None;
                    }
                }
                return Some(folder_on_letter(letter, path));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound && parent != above => {
                child = parent;
            }
            Err(_) => return None,
        }
    }
}

/// Read each component without resolving a junction among the parents.
#[cfg(windows)]
pub fn folder_spelling(folder: &Path) -> Option<PathBuf> {
    let absolute = std::path::absolute(folder).ok()?;
    let root = absolute.ancestors().last()?;
    let rest = absolute.strip_prefix(root).ok()?.to_str()?;
    // disk_spelling supplies its own verbatim prefix, including for network shares.
    let text = root.to_str()?;
    let unc;
    let lookup = if let Some(verbatim) = text.strip_prefix(r"\\?\") {
        verbatim
    } else if let Some(share) = text.strip_prefix(r"\\") {
        unc = format!(r"UNC\{share}");
        &unc
    } else {
        text
    };
    let spelling = crate::catalog_volumes::disk_spelling(lookup, rest).ok()?;
    Some(root.join(spelling))
}

impl CatalogRow {
    fn new(id: CatalogRowId, text: String, kind: Option<CatalogKind>) -> Self {
        Self {
            id,
            name: text.clone(),
            text,
            action: kind.map(CatalogRowAction::Catalog),
            drive: None,
            not_found_root: false,
            not_found_folder: false,
            catalog_folder: None,
            not_connected_disk: false,
            children: Vec::new(),
        }
    }

    /// Whether this folder under a catalog folder is gone from its disk now, by the rule of
    /// `mark_missing_folders`: the row can be older than the folder's removal.
    pub fn gone_from_disk(&self) -> bool {
        let (CatalogRowId::Folder { volume_key, path }, Some(root)) =
            (&self.id, &self.catalog_folder)
        else {
            return false;
        };
        found_letter(volume_key, root).is_some_and(|letter| not_on_disk(letter, path))
    }

    fn mark_missing(
        &mut self,
        letter: char,
        parent_missing: bool,
        gone: &impl Fn(char, &str) -> bool,
    ) {
        let CatalogRowId::Folder { path, .. } = &self.id else {
            return;
        };
        self.not_found_folder = parent_missing || gone(letter, path);
        if self.not_found_folder {
            self.text = catalog_folder_row_text(&self.name, "", true);
        }
        for child in &mut self.children {
            child.mark_missing(letter, self.not_found_folder, gone);
        }
    }

    pub fn expandable(&self) -> bool {
        !self.children.is_empty()
    }

    pub fn selected(&self, kind: Option<&CatalogKind>, active_folder: Option<&str>) -> bool {
        match (&self.id, kind) {
            (
                CatalogRowId::Folder { volume_key, path },
                Some(CatalogKind::Folder {
                    volume_key: active_volume,
                    folder,
                    ..
                }),
            ) => volume_key == active_volume && path == folder,
            _ => match &self.action {
                Some(CatalogRowAction::Catalog(row_kind)) => kind == Some(row_kind),
                Some(CatalogRowAction::Open(path)) => {
                    active_folder.is_some_and(|active| active == folder_key(path))
                }
                None => false,
            },
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LibraryCatalog {
    open: HashSet<CatalogRowId>,
}

impl LibraryCatalog {
    /// Open only the ancestors on the way to the requested row (K-Q176).
    pub fn reveal<'a>(
        &mut self,
        rows: &'a [CatalogRow],
        target: &CatalogRowId,
    ) -> Option<&'a CatalogRow> {
        for row in rows {
            if &row.id == target {
                return Some(row);
            }
            if let Some(found) = self.reveal(&row.children, target) {
                self.open.insert(row.id.clone());
                return Some(found);
            }
        }
        None
    }

    pub fn folder_name(path: &str, disk: &str) -> String {
        catalog_folder_row_text(path, disk, false)
    }

    pub fn is_open(&self, id: &CatalogRowId) -> bool {
        self.open.contains(id)
    }

    pub fn toggle(&mut self, id: CatalogRowId) {
        if !self.open.remove(&id) {
            self.open.insert(id);
        }
    }

    pub fn visible_rows<'a>(&self, rows: &'a [CatalogRow]) -> Vec<(usize, &'a CatalogRow)> {
        let mut visible = Vec::new();
        self.collect_visible(rows, 0, &mut visible);
        visible
    }

    pub fn catalog_folder_moved(&mut self, volume: &str, from: &str, to: &str) {
        self.open = self
            .open
            .drain()
            .map(|mut id| {
                if let CatalogRowId::Folder { volume_key, path } = &mut id
                    && volume_key == volume
                    && let Some(moved) = moved_path(path, from, to)
                {
                    *path = moved;
                }
                id
            })
            .collect();
    }

    pub fn catalog_volume_moved(&mut self, from: &str, to: &str) {
        self.open = self
            .open
            .drain()
            .map(|mut id| {
                match &mut id {
                    CatalogRowId::Disk(volume_key) | CatalogRowId::Folder { volume_key, .. }
                        if volume_key == from =>
                    {
                        to.clone_into(volume_key);
                    }
                    _ => {}
                }
                id
            })
            .collect();
    }

    fn collect_visible<'a>(
        &self,
        rows: &'a [CatalogRow],
        depth: usize,
        visible: &mut Vec<(usize, &'a CatalogRow)>,
    ) {
        for row in rows {
            visible.push((depth, row));
            if self.is_open(&row.id) {
                self.collect_visible(&row.children, depth + 1, visible);
            }
        }
    }
}

pub fn catalog_rows(
    summary: LibrarySummary,
    roots: Vec<RootRow>,
    drives: &[Drive],
    exists: impl Fn(&Path) -> bool,
) -> Vec<CatalogRow> {
    use CatalogKind as Kind;
    use CatalogRowId as Id;
    use CatalogRowText as Text;

    let mut all = CatalogRow::new(
        Id::AllPhotos,
        catalog_row_text(Text::AllPhotos),
        Some(Kind::AllPhotos),
    );
    let mut years = BTreeMap::<i32, BTreeSet<u8>>::new();
    for (year, month) in summary.months {
        years.entry(year).or_default().insert(month);
    }
    for (year, months) in years.into_iter().rev() {
        let mut row = CatalogRow::new(Id::Year(year), catalog_row_text(Text::Year(year)), None);
        row.children = months
            .into_iter()
            .rev()
            .map(|month| {
                CatalogRow::new(
                    Id::Month(year, month),
                    catalog_row_text(Text::Month(month)),
                    Some(Kind::Month { year, month }),
                )
            })
            .collect();
        all.children.push(row);
    }
    if summary.undated {
        all.children.push(CatalogRow::new(
            Id::Undated,
            catalog_row_text(Text::Undated),
            Some(Kind::Undated),
        ));
    }
    let mut rows = vec![
        all,
        CatalogRow::new(
            Id::LastImport,
            catalog_row_text(Text::LastImport),
            Some(Kind::LastImport),
        ),
        CatalogRow::new(
            Id::Missing,
            catalog_row_text(Text::Missing(summary.missing)),
            Some(Kind::Missing),
        ),
        CatalogRow::new(
            Id::Unreadable,
            catalog_row_text(Text::Unreadable(summary.unreadable)),
            Some(Kind::Unreadable),
        ),
    ];

    let first_disk = rows.len();
    let mut disks = HashMap::<String, usize>::new();
    let mut disk_sort_keys = HashMap::new();
    let mut folders = HashMap::<String, Vec<String>>::new();
    for (volume, path) in summary.folders {
        folders.entry(volume).or_default().push(path);
    }
    for root in roots {
        let disk_index = *disks.entry(root.volume_key.clone()).or_insert_with(|| {
            let disk_state = root_state(&root.volume_key, "", drives, |_| true);
            let (name, has_label) = disk_name(&root, &disk_state, drives);
            let index = rows.len();
            let mut row = CatalogRow::new(
                Id::Disk(root.volume_key.clone()),
                catalog_row_text(Text::Disk(&name, &disk_state, has_label)),
                None,
            );
            row.not_connected_disk = matches!(disk_state, RootState::NotConnected);
            let letter = if let RootState::Connected(letter) = disk_state {
                row.drive = drives
                    .iter()
                    .find(|drive| drive.letter == letter)
                    .map(|drive| drive.kind);
                Some(letter)
            } else {
                root.last_letter
            };
            disk_sort_keys.insert(
                root.volume_key.clone(),
                (letter.is_none(), letter, name.to_lowercase(), name),
            );
            rows.push(row);
            index
        });
        if let Some(disk) = rows.get_mut(disk_index) {
            let state = root_state(&root.volume_key, &root.path, drives, &exists);
            let (name, _) = disk_name(&root, &state, drives);
            let mut children = FolderChildren::default();
            for path in folders.get(&root.volume_key).into_iter().flatten() {
                if path != &root.path
                    && lies_under(path, &root.path)
                    && let Some(relative) = path.strip_prefix(&root.path)
                {
                    let mut children = &mut children;
                    for part in relative.trim_start_matches('\\').split('\\') {
                        children = children.0.entry(part).or_default();
                    }
                }
            }
            let children = children.into_rows(&root.volume_key, &root.path, &root.path, &state);
            let mut row = folder_row(&root.volume_key, root.path, &state, &name, true);
            row.children = children;
            disk.children.push(row);
        }
    }
    if let Some(disk_rows) = rows.get_mut(first_disk..) {
        disk_rows.sort_by_key(|row| match &row.id {
            Id::Disk(volume_key) => disk_sort_keys
                .get_key_value(volume_key)
                .map(|(volume_key, key)| (key, volume_key)),
            _ => None,
        });
    }
    rows
}

/// Marks the folders under the found catalog folders of connected disks that are `gone` (ADR 0030
/// K-Q177). It looks at the disk once for each folder whose parent is there, so it runs on the
/// catalog's query thread.
pub(crate) fn mark_missing_folders(
    rows: &mut [CatalogRow],
    drives: &[Drive],
    gone: impl Fn(char, &str) -> bool,
) {
    for disk in rows {
        let CatalogRowId::Disk(volume_key) = &disk.id else {
            continue;
        };
        let RootState::Connected(letter) = root_state(volume_key, "", drives, |_| true) else {
            continue;
        };
        for root in disk.children.iter_mut().filter(|row| !row.not_found_root) {
            for folder in &mut root.children {
                folder.mark_missing(letter, false, &gone);
            }
        }
    }
}

/// Whether the folder of a rule is not found (ADR 0030 K-Q207): the catalog's `rows` no longer have
/// it, or show it, or the catalog folder above it, as not found.
pub fn rule_folder_not_found(rows: &[CatalogRow], volume_key: &str, folder: &str) -> bool {
    let disk = rows
        .iter()
        .find(|row| matches!(&row.id, CatalogRowId::Disk(key) if key == volume_key));
    let Some(disk) = disk else {
        return true;
    };
    if folder.is_empty() {
        return false;
    }
    let path = |row: &CatalogRow| match &row.id {
        CatalogRowId::Folder { path, .. } => Some(path.clone()),
        _ => None,
    };
    let mut rows = &disk.children;
    loop {
        let above = rows.iter().find_map(|row| {
            path(row)
                .filter(|path| lies_under(folder, path))
                .zip(Some(row))
        });
        let Some((above, row)) = above else {
            // A folder that only has catalog folders under it has no row of its own.
            return !rows
                .iter()
                .filter_map(path)
                .any(|path| lies_under(&path, folder));
        };
        if row.not_found_root || row.not_found_folder {
            return true;
        }
        if above == folder {
            return false;
        }
        rows = &row.children;
    }
}

pub(crate) fn disk_name(root: &RootRow, state: &RootState, drives: &[Drive]) -> (String, bool) {
    let letter = match state {
        RootState::Connected(letter) | RootState::NotFound(letter) => Some(*letter),
        RootState::NotConnected | RootState::Conflict(_) => None,
    };
    let label = letter
        .and_then(|letter| drives.iter().find(|drive| drive.letter == letter))
        .and_then(|drive| drive.label.as_deref())
        .or(root.label.as_deref());
    (
        catalog_library_disk_name(label, letter.or(root.last_letter), &root.volume_key),
        label.is_some_and(|label| !label.is_empty()),
    )
}

#[derive(Default)]
struct FolderChildren<'a>(BTreeMap<&'a str, FolderChildren<'a>>);

impl FolderChildren<'_> {
    fn into_rows(
        self,
        volume_key: &str,
        root: &str,
        parent: &str,
        state: &RootState,
    ) -> Vec<CatalogRow> {
        let mut rows: Vec<_> = self
            .0
            .into_iter()
            .map(|(name, children)| {
                let path = if parent.is_empty() {
                    name.to_owned()
                } else {
                    format!("{parent}\\{name}")
                };
                let children = children.into_rows(volume_key, root, &path, state);
                let mut row = folder_row(volume_key, path, state, name, false);
                row.catalog_folder = Some(root.to_owned());
                row.children = children;
                (name, row)
            })
            .collect();
        rows.sort_by_cached_key(|(name, _)| (name.to_lowercase(), name.to_string()));
        rows.into_iter().map(|(_, row)| row).collect()
    }
}

fn folder_row(
    volume_key: &str,
    path: String,
    state: &RootState,
    disk_name: &str,
    is_root: bool,
) -> CatalogRow {
    let not_found_root = is_root && matches!(state, RootState::NotFound(_));
    let text = catalog_folder_row_text(&path, disk_name, not_found_root);
    let name = catalog_folder_row_text(&path, disk_name, false);
    let action = match state {
        RootState::NotFound(letter) => CatalogRowAction::Open(folder_on_letter(*letter, &path)),
        RootState::Connected(_) | RootState::NotConnected | RootState::Conflict(_) => {
            CatalogRowAction::Catalog(CatalogKind::Folder {
                volume_key: volume_key.to_owned(),
                folder: path.clone(),
                name: name.clone(),
            })
        }
    };
    CatalogRow {
        id: CatalogRowId::Folder {
            volume_key: volume_key.to_owned(),
            path,
        },
        text,
        name,
        action: Some(action),
        drive: None,
        not_found_root,
        not_found_folder: false,
        catalog_folder: None,
        not_connected_disk: false,
        children: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(volume_key: &str, label: Option<&str>, letter: char, path: &str) -> RootRow {
        RootRow {
            volume_key: volume_key.into(),
            label: label.map(str::to_owned),
            last_letter: Some(letter),
            last_seen: None,
            path: path.into(),
        }
    }

    fn drive(volume_key: &str, letter: char) -> Drive {
        Drive {
            volume_key: Some(volume_key.into()),
            ..Drive::new(letter, DriveKind::Fixed, None)
        }
    }

    #[test]
    fn only_a_disconnected_disks_own_row_is_marked_not_connected() {
        for (drives, not_connected) in [
            (vec![], true),
            (vec![drive("disk", 'E')], false),
            (vec![drive("disk", 'E'), drive("disk", 'F')], false),
        ] {
            let rows = catalog_rows(
                LibrarySummary {
                    folders: Vec::new(),
                    months: Vec::new(),
                    undated: false,
                    missing: 0,
                    unreadable: 0,
                },
                vec![root("disk", None, 'E', "Photos")],
                &drives,
                |_| true,
            );
            let disk = &rows[4];
            assert_eq!(disk.id, CatalogRowId::Disk("disk".into()));
            assert_eq!(disk.not_connected_disk, not_connected);
            assert!(!disk.children[0].not_connected_disk);
            assert!(rows[..4].iter().all(|row| !row.not_connected_disk));
        }
    }

    #[test]
    fn moving_a_disk_keeps_its_rows_open_under_the_new_key() {
        let rows = |key: &str| {
            [
                CatalogRowId::Disk(key.into()),
                CatalogRowId::Folder {
                    volume_key: key.into(),
                    path: "Photos".into(),
                },
                CatalogRowId::Folder {
                    volume_key: key.into(),
                    path: r"Photos\Day".into(),
                },
            ]
        };
        let mut library = LibraryCatalog::default();
        for row in rows("old").into_iter().chain(rows("other")) {
            library.toggle(row);
        }

        library.catalog_volume_moved("old", "new");

        assert!(rows("old").iter().all(|row| !library.is_open(row)));
        assert!(
            rows("new")
                .iter()
                .chain(&rows("other"))
                .all(|row| library.is_open(row))
        );
    }

    fn folder_id(volume_key: &str, path: &str) -> CatalogRowId {
        CatalogRowId::Folder {
            volume_key: volume_key.into(),
            path: path.into(),
        }
    }

    fn assert_disk_order(roots: Vec<RootRow>, drives: &[Drive], expected: &[&str]) {
        use CatalogRowId as Id;

        let summary = LibrarySummary {
            folders: Vec::new(),
            months: Vec::new(),
            undated: false,
            missing: 0,
            unreadable: 0,
        };
        let rows = catalog_rows(summary, roots, drives, |_| false);
        let ids = rows.into_iter().map(|row| row.id).collect::<Vec<_>>();
        let expected = [Id::AllPhotos, Id::LastImport, Id::Missing, Id::Unreadable]
            .into_iter()
            .chain(expected.iter().map(|key| Id::Disk((*key).into())))
            .collect::<Vec<_>>();
        assert_eq!(ids, expected);
    }

    #[test]
    fn disks_follow_letter_order_after_the_catalog_summary_rows() {
        assert_disk_order(
            vec![
                root("a", None, 'F', "Photos"),
                root("b", None, 'E', ""),
                root("c", None, 'D', ""),
            ],
            &[drive("a", 'F'), drive("b", 'E'), drive("c", 'D')],
            &["c", "b", "a"],
        );
    }

    #[test]
    fn disconnected_disk_sorts_by_its_last_letter() {
        assert_disk_order(
            vec![
                root("a", None, 'E', ""),
                root("b", None, 'F', ""),
                root("c", None, 'D', ""),
            ],
            &[drive("b", 'F'), drive("c", 'D')],
            &["c", "a", "b"],
        );
    }

    #[test]
    fn connected_disk_sorts_by_its_current_letter() {
        assert_disk_order(
            vec![root("a", None, 'C', "Photos"), root("b", None, 'D', "")],
            &[drive("a", 'E'), drive("b", 'D')],
            &["b", "a"],
        );
    }

    #[test]
    fn disk_with_conflicting_letters_sorts_by_its_last_letter() {
        assert_disk_order(
            vec![root("a", None, 'E', ""), root("b", None, 'D', "")],
            &[drive("a", 'B'), drive("a", 'C'), drive("b", 'D')],
            &["b", "a"],
        );
    }

    #[test]
    fn disks_without_letters_sort_last_by_name_then_volume_key() {
        let without_letter = |key, name| RootRow {
            last_letter: None,
            ..root(key, Some(name), 'D', "")
        };
        assert_disk_order(
            vec![
                without_letter("a", "Zebra"),
                without_letter("c", "apple"),
                without_letter("b", "apple"),
                root("d", None, 'D', ""),
            ],
            &[],
            &["d", "b", "c", "a"],
        );
    }

    #[test]
    fn disks_with_the_same_letter_sort_by_undecorated_name_then_volume_key() {
        assert_disk_order(
            vec![
                root("a", Some("Zebra"), 'D', ""),
                root("d", Some("apple"), 'D', ""),
                root("c", Some("Apple"), 'D', ""),
                root("b", Some("Apple"), 'D', ""),
            ],
            &[drive("b", 'D')],
            &["b", "c", "d", "a"],
        );
    }

    #[test]
    fn rows_follow_catalog_order_and_keep_expansion_across_answers() {
        let summary = LibrarySummary {
            folders: [
                ("local", r"Photos\Empty parent\Summer"),
                ("local", "Photos unrelated"),
                ("local", "Work"),
                ("remote", "Old"),
            ]
            .map(|(volume, path)| (volume.into(), path.into()))
            .into(),
            months: vec![(2024, 12), (2025, 1), (2025, 12)],
            undated: true,
            missing: 1,
            unreadable: 0,
        };
        let roots = vec![
            root("local", Some("Library"), 'C', "Photos"),
            root("local", Some("Library"), 'C', "Work"),
            root("remote", Some("Archive"), 'Z', ""),
        ];
        let drives = [drive("local", 'E')];
        let rows = catalog_rows(summary.clone(), roots.clone(), &drives, |_| true);
        let mut expansion = LibraryCatalog::default();
        let visible = |expansion: &LibraryCatalog, rows: &[CatalogRow]| {
            expansion
                .visible_rows(rows)
                .into_iter()
                .map(|(depth, row)| (depth, row.text.clone(), row.action.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            visible(&expansion, &rows),
            [
                (
                    0,
                    "All Photos".into(),
                    Some(CatalogRowAction::Catalog(CatalogKind::AllPhotos))
                ),
                (
                    0,
                    "Last Import".into(),
                    Some(CatalogRowAction::Catalog(CatalogKind::LastImport))
                ),
                (
                    0,
                    "Missing (1)".into(),
                    Some(CatalogRowAction::Catalog(CatalogKind::Missing))
                ),
                (
                    0,
                    "Could Not Be Read (0)".into(),
                    Some(CatalogRowAction::Catalog(CatalogKind::Unreadable))
                ),
                (0, "Library (on E:)".into(), None),
                (0, "Archive (not connected)".into(), None),
            ]
        );
        for id in [
            CatalogRowId::AllPhotos,
            CatalogRowId::Year(2025),
            CatalogRowId::Year(2024),
            CatalogRowId::Disk("local".into()),
            CatalogRowId::Disk("remote".into()),
            folder_id("local", "Photos"),
            folder_id("local", r"Photos\Empty parent"),
            folder_id("remote", ""),
        ] {
            expansion.toggle(id);
        }
        let catalog = |kind| Some(CatalogRowAction::Catalog(kind));
        let folder = |volume_key: &str, path: &str, name: &str| {
            catalog(CatalogKind::Folder {
                volume_key: volume_key.into(),
                folder: path.into(),
                name: name.into(),
            })
        };
        let expanded = visible(&expansion, &rows);
        assert_eq!(
            expanded,
            [
                (0, "All Photos".into(), catalog(CatalogKind::AllPhotos)),
                (1, "2025".into(), None),
                (
                    2,
                    "December".into(),
                    catalog(CatalogKind::Month {
                        year: 2025,
                        month: 12
                    })
                ),
                (
                    2,
                    "January".into(),
                    catalog(CatalogKind::Month {
                        year: 2025,
                        month: 1
                    })
                ),
                (1, "2024".into(), None),
                (
                    2,
                    "December".into(),
                    catalog(CatalogKind::Month {
                        year: 2024,
                        month: 12
                    })
                ),
                (1, "No Capture Date".into(), catalog(CatalogKind::Undated)),
                (0, "Last Import".into(), catalog(CatalogKind::LastImport)),
                (0, "Missing (1)".into(), catalog(CatalogKind::Missing)),
                (
                    0,
                    "Could Not Be Read (0)".into(),
                    catalog(CatalogKind::Unreadable)
                ),
                (0, "Library (on E:)".into(), None),
                (1, "Photos".into(), folder("local", "Photos", "Photos")),
                (
                    2,
                    "Empty parent".into(),
                    folder("local", r"Photos\Empty parent", "Empty parent"),
                ),
                (
                    3,
                    "Summer".into(),
                    folder("local", r"Photos\Empty parent\Summer", "Summer"),
                ),
                (1, "Work".into(), folder("local", "Work", "Work")),
                (0, "Archive (not connected)".into(), None),
                (1, "Archive".into(), folder("remote", "", "Archive")),
                (2, "Old".into(), folder("remote", "Old", "Old")),
            ]
        );
        let newer = catalog_rows(
            LibrarySummary {
                undated: false,
                ..summary
            },
            roots,
            &drives,
            |_| true,
        );
        assert_eq!(
            visible(&expansion, &newer),
            expanded
                .into_iter()
                .filter(|(_, _, action)| *action != catalog(CatalogKind::Undated))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn subfolders_are_sorted_without_case() {
        let rows = catalog_rows(
            LibrarySummary {
                folders: ["Banana", "apple", "cherry"]
                    .map(|path| ("disk".into(), path.into()))
                    .into(),
                months: Vec::new(),
                undated: false,
                missing: 0,
                unreadable: 0,
            },
            vec![root("disk", None, 'D', "")],
            &[],
            |_| false,
        );
        let names = rows[4].children[0]
            .children
            .iter()
            .map(|row| row.text.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["apple", "Banana", "cherry"]);
    }

    #[test]
    fn connected_disk_without_a_label_shows_its_letter_and_removable_kind() {
        let drives = [Drive {
            volume_key: Some("disk".into()),
            ..Drive::new('D', DriveKind::Removable, None)
        }];
        let rows = catalog_rows(
            LibrarySummary {
                folders: Vec::new(),
                months: Vec::new(),
                undated: false,
                missing: 0,
                unreadable: 0,
            },
            vec![root("disk", None, 'D', "")],
            &drives,
            |_| true,
        );
        assert_eq!(rows[4].text, "D:");
        assert_eq!(rows[4].drive, Some(DriveKind::Removable));
    }

    #[test]
    fn disk_keeps_its_stored_label_when_connected_or_disconnected() {
        let summary = LibrarySummary {
            folders: Vec::new(),
            months: Vec::new(),
            undated: false,
            missing: 0,
            unreadable: 0,
        };
        let root = root("disk", Some("Label"), 'D', "");
        let connected = catalog_rows(
            summary.clone(),
            vec![root.clone()],
            &[drive("disk", 'D')],
            |_| true,
        );
        assert_eq!(connected[4].text, "Label (on D:)");
        let disconnected = catalog_rows(summary, vec![root], &[], |_| false);
        assert_eq!(disconnected[4].text, "Label (not connected)");
        assert_eq!(disconnected[4].drive, None);
    }

    #[test]
    fn moved_catalog_folders_keep_their_open_rows() {
        let mut library = LibraryCatalog::default();
        let same_prefix = folder_id("disk", "Photos2");
        let other_disk = folder_id("other", "Photos");
        for id in [
            folder_id("disk", "Photos"),
            folder_id("disk", r"Photos\Day"),
            same_prefix.clone(),
            other_disk.clone(),
        ] {
            library.toggle(id);
        }
        library.catalog_folder_moved("disk", "Photos", r"Photos\New");
        assert_eq!(
            library.open,
            HashSet::from([
                folder_id("disk", r"Photos\New"),
                folder_id("disk", r"Photos\New\Day"),
                same_prefix,
                other_disk,
            ])
        );
    }

    #[test]
    fn only_a_not_found_root_row_is_marked_not_found() {
        for state in [
            RootState::Connected('D'),
            RootState::NotFound('D'),
            RootState::NotConnected,
            RootState::Conflict(vec!['D', 'F']),
        ] {
            let root = folder_row("disk", "Photos".into(), &state, "Disk", true);
            assert_eq!(root.not_found_root, state == RootState::NotFound('D'));
            let child = folder_row("disk", r"Photos\Day".into(), &state, "Day", false);
            assert!(!child.not_found_root);
        }
    }

    #[test]
    fn folder_actions_and_names_follow_all_four_root_states() {
        let summary = LibrarySummary {
            folders: vec![("disk".into(), r"Photos\Day".into())],
            months: Vec::new(),
            undated: false,
            missing: 0,
            unreadable: 0,
        };
        let root = root("disk", None, 'D', "Photos");
        for (drives, exists, disk_text, root_text) in [
            (vec![drive("disk", 'D')], true, "D:", "Photos"),
            (vec![drive("disk", 'D')], false, "D:", "Photos (not found)"),
            (vec![], false, "D: (not connected)", "Photos"),
            (
                vec![drive("disk", 'D'), drive("disk", 'F')],
                false,
                "D: (two disks have this disk's number: D:, F:)",
                "Photos",
            ),
        ] {
            let rows = catalog_rows(summary.clone(), vec![root.clone()], &drives, |_| exists);
            let disk = &rows[4];
            assert_eq!(disk.text, disk_text);
            let root = &disk.children[0];
            assert_eq!(root.text, root_text);
            let child = &root.children[0];
            assert_eq!(child.text, "Day");
            for (row, path, title) in [(root, "Photos", "Photos"), (child, r"Photos\Day", "Day")] {
                let expected = if drives.len() == 1 && !exists {
                    CatalogRowAction::Open(folder_on_letter('D', path))
                } else {
                    CatalogRowAction::Catalog(CatalogKind::Folder {
                        volume_key: "disk".into(),
                        folder: path.into(),
                        name: title.into(),
                    })
                };
                assert_eq!(row.action, Some(expected));
            }
        }
    }

    /// The rule's folder is found by the rows alone: `Photos` holds `Sommar` and `Sommar\\Dag`, `Away`
    /// is not found, and `Deep\\A` and `Deep\\B` are catalog folders without one above them.
    #[test]
    fn a_rules_folder_is_not_found_when_the_catalog_lacks_it_or_shows_it_so() {
        let folder = |path: &str| ("disk".to_owned(), path.to_owned());
        let rows = |drives: &[Drive]| {
            let summary = LibrarySummary {
                folders: [
                    r"Photos\Sommar",
                    r"Photos\Sommar\Dag",
                    r"Photos\Gone",
                    r"Photos\Gone\Dag",
                    r"Away\Dag",
                ]
                .map(folder)
                .into(),
                months: Vec::new(),
                undated: false,
                missing: 0,
                unreadable: 0,
            };
            let roots = ["Photos", "Away", r"Deep\A", r"Deep\B"]
                .map(|path| root("disk", None, 'E', path))
                .into();
            let mut rows = catalog_rows(summary, roots, drives, |path| !path.ends_with("Away"));
            mark_missing_folders(&mut rows, drives, |_, path| path == r"Photos\Gone");
            rows
        };
        let connected = rows(&[drive("disk", 'E')]);
        let away = rows(&[]);
        for (path, not_found) in [
            ("", false),
            ("Photos", false),
            (r"Photos\Sommar", false),
            (r"Photos\Sommar\Dag", false),
            // Only catalog folders are under it.
            ("Deep", false),
            // The catalog has none of these.
            ("Birds", true),
            ("Dee", true),
            (r"Photos\Sommar 2", true),
            (r"Photos\Sommar\Dag\Kväll", true),
        ] {
            for rows in [&connected, &away] {
                assert_eq!(
                    rule_folder_not_found(rows, "disk", path),
                    not_found,
                    "{path}"
                );
            }
        }
        // Shown as not found, with what is under it; not while the disk is not connected.
        for path in ["Away", r"Away\Dag", r"Photos\Gone", r"Photos\Gone\Dag"] {
            assert!(rule_folder_not_found(&connected, "disk", path), "{path}");
            assert!(!rule_folder_not_found(&away, "disk", path), "{path}");
        }
        assert!(rule_folder_not_found(&connected, "other", ""));
    }

    #[test]
    fn missing_folders_are_marked_only_under_a_found_catalog_folder_of_a_connected_disk() {
        let summary = LibrarySummary {
            folders: [
                r"Photos\Sommar",
                r"Photos\Sommar\Dag\Kväll",
                r"Photos\Sommar 2",
                r"Gone\Below",
            ]
            .into_iter()
            .map(|path| ("disk".into(), path.into()))
            .collect(),
            months: Vec::new(),
            undated: false,
            missing: 0,
            unreadable: 0,
        };
        let roots = vec![
            root("disk", None, 'D', "Photos"),
            root("disk", None, 'D', "Gone"),
        ];
        for (drives, connected) in [
            (vec![drive("disk", 'D')], true),
            (vec![], false),
            (vec![drive("disk", 'D'), drive("disk", 'F')], false),
        ] {
            let mut rows = catalog_rows(summary.clone(), roots.clone(), &drives, |path| {
                path.ends_with("Photos")
            });
            let asked = std::cell::RefCell::new(Vec::new());
            mark_missing_folders(&mut rows, &drives, |letter, path| {
                assert_eq!(letter, 'D');
                asked.borrow_mut().push(path.to_owned());
                path == r"Photos\Sommar"
            });
            // Nothing is asked under a missing folder, nor under a catalog folder not found.
            let expected: &[&str] = if connected {
                &[r"Photos\Sommar", r"Photos\Sommar 2"]
            } else {
                &[]
            };
            assert_eq!(asked.into_inner(), expected);

            let [photos, gone] = &rows[4].children[..] else {
                panic!("expected both catalog folders");
            };
            let sommar = &photos.children[0];
            let dag = &sommar.children[0];
            let evening = &dag.children[0];
            for (row, name) in [(sommar, "Sommar"), (dag, "Dag"), (evening, "Kväll")] {
                assert_eq!(row.not_found_folder, connected, "{name}");
                assert!(!row.not_found_root);
                assert_eq!(row.name, name);
                let text = if connected {
                    format!("{name} (not found)")
                } else {
                    name.to_owned()
                };
                assert_eq!(row.text, text);
                assert!(matches!(
                    &row.action,
                    Some(CatalogRowAction::Catalog(CatalogKind::Folder { name: tab, .. })) if tab == name
                ));
            }
            assert_eq!(photos.children[1].text, "Sommar 2");
            assert_eq!(gone.name, "Gone");
            assert_eq!(gone.children[0].text, "Below");
            assert!(!gone.children[0].not_found_folder);
        }
    }

    /// Runs `check` with a new folder, its place and a catalog folder there, and deletes it.
    #[cfg(windows)]
    fn with_catalog_folder(name: &str, check: impl FnOnce(&Path, &RootRow)) {
        let folder = std::env::temp_dir().join(format!("rawstride-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        match crate::catalog_volumes::catalog_place(&folder) {
            Ok(place) => check(
                &folder,
                &root(&place.volume_key, None, place.letter, &place.path),
            ),
            Err(error) => {
                eprintln!("Skipped: the temporary folder is on no catalog disk: {error:?}")
            }
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_is_known_missing_only_below_a_found_catalog_folder_that_does_not_hold_it() {
        with_catalog_folder("known-missing", |folder, root| {
            let key = root.volume_key.as_str();
            let at = |path: &str| format!(r"{}\{path}", root.path);
            let known = |roots: &[RootRow], path: &str| known_missing_folder(roots, key, path);
            let roots = [root.clone()];
            std::fs::create_dir_all(folder.join(r"Here\Day")).unwrap();
            std::fs::write(folder.join("File"), b"").unwrap();

            for path in ["Gone", r"Gone\Day", r"Gone\Day\Late", r"Here\Night"] {
                let letter = root.last_letter.unwrap();
                assert_eq!(
                    known(&roots, &at(path)),
                    Some(folder_on_letter(letter, &at(path))),
                    "{path}"
                );
            }
            // There, also in another letter case, the catalog folder itself, one outside it, and
            // one under a file, which gives another error than "not found".
            for path in ["Here", "HERE", r"Here\Day", "File", r"File\Day"] {
                assert_eq!(known(&roots, &at(path)), None, "{path}");
            }
            assert_eq!(known(&roots, &root.path), None);
            assert_eq!(known(&roots, &format!("{} 2", root.path)), None);
            assert_eq!(known(&[], &at("Gone")), None);

            // Another disk, and a catalog folder that is, or lies in, the folder.
            assert_eq!(
                known_missing_folder(&roots, "no such disk", &at("Gone")),
                None
            );
            let other = |path: &str| RootRow {
                path: at(path),
                ..root.clone()
            };
            for inside in ["Gone", r"gone\Day"] {
                assert_eq!(known(&[root.clone(), other(inside)], &at("Gone")), None);
            }
            // The nearest catalog folder is not found itself.
            let nearer = [root.clone(), other("Gone")];
            assert_eq!(known(&nearer, &at(r"Gone\Day")), None);
            // A catalog folder that is not found says nothing about its folders.
            assert_eq!(known(&[other("Gone")], &at(r"Gone\Day")), None);
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_name_that_ends_in_a_dot_is_not_taken_for_its_neighbour() {
        with_catalog_folder("missing-dot", |folder, root| {
            let letter = root.last_letter.unwrap();
            let dotted = format!(r"{}\Summer.", root.path);
            std::fs::create_dir(folder.join("Summer")).unwrap();
            assert!(not_on_disk(letter, &dotted));
            std::fs::create_dir_all(verbatim(letter, &format!(r"{dotted}\Day"))).unwrap();
            assert!(!not_on_disk(letter, &dotted));
            let roots = [root.clone()];
            let known = |path: &str| known_missing_folder(&roots, &root.volume_key, path);
            // `Summer` does not hold `Day`.
            assert_eq!(known(&format!(r"{dotted}\Day")), None);
            assert!(known(&format!(r"{}\Summer\Day", root.path)).is_some());
            std::fs::remove_dir_all(verbatim(letter, &dotted)).unwrap();
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_link_to_a_folder_that_is_gone_is_neither_marked_nor_known_missing() {
        with_catalog_folder("missing-link", |folder, root| {
            let target = folder.join("Target");
            std::fs::create_dir(&target).unwrap();
            let output = std::process::Command::new("cmd.exe")
                .args(["/d", "/c", "mklink", "/j"])
                .arg(folder.join("Link"))
                .arg(&target)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            std::fs::remove_dir(&target).unwrap();
            let link = format!(r"{}\Link", root.path);
            assert!(!not_on_disk(root.last_letter.unwrap(), &link));
            let roots = [root.clone()];
            for path in [link.clone(), format!(r"{link}\Day")] {
                assert_eq!(known_missing_folder(&roots, &root.volume_key, &path), None);
            }
        });
    }
}
