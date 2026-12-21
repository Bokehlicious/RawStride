//! Rows and actions for the catalog section of the library.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use rawstride_catalog::{LibrarySummary, RootRow};

use crate::catalog_tab::CatalogKind;
use crate::catalog_volumes::{RootState, folder_on_letter, lies_under, moved_path, root_state};
use crate::library::{Drive, DriveKind, folder_key};
use crate::library_text::{
    CatalogRowText, catalog_folder_row_text, catalog_library_disk_name, catalog_row_text,
};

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
    pub action: Option<CatalogRowAction>,
    pub drive: Option<DriveKind>,
    pub not_found_root: bool,
    pub not_connected_disk: bool,
    children: Vec<CatalogRow>,
}

impl CatalogRowId {
    /// Drive letters can change between the library query and opening the menu.
    pub fn connected_folder(&self) -> Option<PathBuf> {
        let Self::Folder { volume_key, path } = self else {
            return None;
        };
        let drives = crate::library::read_drives();
        let RootState::Connected(letter) = root_state(volume_key, path, &drives, Path::is_dir)
        else {
            return None;
        };
        let folder = folder_on_letter(letter, path);
        let place = crate::catalog_volumes::catalog_place(&folder).ok()?;
        (place.volume_key == *volume_key).then_some(folder)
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
            text,
            action: kind.map(CatalogRowAction::Catalog),
            drive: None,
            not_found_root: false,
            not_connected_disk: false,
            children: Vec::new(),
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

#[derive(Debug, Default)]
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
            let children = children.into_rows(&root.volume_key, &root.path, &state);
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
    fn into_rows(self, volume_key: &str, parent: &str, state: &RootState) -> Vec<CatalogRow> {
        let mut rows: Vec<_> = self
            .0
            .into_iter()
            .map(|(name, children)| {
                let path = if parent.is_empty() {
                    name.to_owned()
                } else {
                    format!("{parent}\\{name}")
                };
                let children = children.into_rows(volume_key, &path, state);
                let mut row = folder_row(volume_key, path, state, name, false);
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
    let action = match state {
        RootState::NotFound(letter) => CatalogRowAction::Open(folder_on_letter(*letter, &path)),
        RootState::Connected(_) | RootState::NotConnected | RootState::Conflict(_) => {
            CatalogRowAction::Catalog(CatalogKind::Folder {
                volume_key: volume_key.to_owned(),
                folder: path.clone(),
                name: text.clone(),
            })
        }
    };
    CatalogRow {
        id: CatalogRowId::Folder {
            volume_key: volume_key.to_owned(),
            path,
        },
        text,
        action: Some(action),
        drive: None,
        not_found_root,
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
}
