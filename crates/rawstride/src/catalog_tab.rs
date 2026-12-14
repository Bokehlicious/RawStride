use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use rawstride_catalog::{Hit, Scope, SortBy};
use rawstride_core::dates::{SECONDS_PER_DAY, day_number};
use rawstride_metadata::Rating;

use crate::catalog_volumes::{folder_on_letter, moved_path};
use crate::library::list_names;
use crate::meta_filter::{Condition, Field, ImageValues, Row};
use crate::sort::SortKey;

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
    pub error: Option<String>,
    /// Hit counts from the last successful query.
    pub listed: u64,
    pub found: u64,
    pub not_connected: u64,
    pub missing_hits: u64,
    pub folder_disconnected: bool,
    /// Missing images noticed while showing this tab's current query answer.
    pub missing: HashSet<PathBuf>,
    pub offline: HashSet<PathBuf>,
    pub not_unique: HashSet<String>,
    pub disk_names: HashMap<String, String>,
    pub labels: HashMap<PathBuf, String>,
    pub known: HashMap<PathBuf, CatalogFileMetadata>,
    /// The next query answer should match the current image by its updated identity.
    pub moved: bool,
}

impl CatalogSearch {
    pub fn catalog_folder_moved(&mut self, volume: &str, from: &str, to: &str) {
        if let CatalogKind::Folder {
            volume_key,
            folder,
            name,
        } = &mut self.kind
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
            self.moved = true;
        }
        for file in self.known.values_mut() {
            if file.volume_key == volume
                && let Some(moved) = moved_path(&file.folder, from, to)
                && moved != file.folder
            {
                file.folder = moved;
                self.moved = true;
            }
        }
    }

    pub fn catalog_volume_moved(&mut self, from: &str, to: &str, name: &str) {
        if from == to {
            return;
        }
        if let CatalogKind::Folder {
            volume_key,
            folder,
            name: folder_name,
        } = &mut self.kind
            && volume_key == from
        {
            to.clone_into(volume_key);
            if folder.is_empty() {
                name.clone_into(folder_name);
            }
            self.moved = true;
        }
        for file in self
            .known
            .values_mut()
            .filter(|file| file.volume_key == from)
        {
            to.clone_into(&mut file.volume_key);
            self.moved = true;
        }
        if self.disk_names.remove(from).is_some() {
            self.disk_names.insert(to.to_owned(), name.to_owned());
        }
        self.not_unique.remove(from);
    }

    pub fn is_offline(&self, path: &Path) -> bool {
        self.offline.contains(path)
    }

    pub fn offline_kind(&self, path: &Path) -> Option<OfflineKind> {
        self.is_offline(path).then(|| {
            if self
                .known
                .get(path)
                .is_some_and(|file| self.not_unique.contains(&file.volume_key))
            {
                OfflineKind::NotUnique
            } else {
                OfflineKind::NotConnected
            }
        })
    }

    /// Keeps the rating and turn to use when the tab is loaded again after a write.
    pub fn note_written(&mut self, path: &Path, rating: Rating, turn: Option<u16>) {
        if let Some(known) = self.known.get_mut(path) {
            known.rating = rating;
            known.turn = turn;
        }
    }

    /// Keeps the rating confirmed by the write for this hit.
    pub fn note_rating(&mut self, path: &Path, rating: Rating) {
        if let Some(known) = self.known.get_mut(path) {
            known.rating = rating;
        }
    }

    /// Keeps the turn confirmed by the write for this hit.
    pub fn note_turn(&mut self, path: &Path, turn: u16) {
        if let Some(known) = self.known.get_mut(path) {
            known.turn = Some(turn);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CatalogFileMetadata {
    pub volume_key: String,
    pub folder: String,
    pub file_name: String,
    pub rating: Rating,
    pub turn: Option<u16>,
    pub xmp_capture_time: Option<String>,
}

impl CatalogFileMetadata {
    pub fn same_image(&self, other: &Self) -> bool {
        self.volume_key == other.volume_key
            && self.folder == other.folder
            && self.file_name == other.file_name
    }
}

/// The paths in query order and the values supplied for each path.
#[derive(Debug, Default)]
pub struct CatalogFiles {
    pub paths: Vec<PathBuf>,
    pub values: HashMap<PathBuf, ImageValues>,
    pub known: HashMap<PathBuf, CatalogFileMetadata>,
    pub listed: u64,
    pub found: u64,
    pub offline: HashSet<PathBuf>,
    pub not_unique: HashSet<String>,
    pub disk_names: HashMap<String, String>,
    /// The folder's volume was disconnected, independently of its hit count.
    pub folder_disconnected: bool,
}

pub fn offline_image_path(volume_key: &str, folder: &str, file_name: &str) -> PathBuf {
    let mut path = String::from(r"\\?\RawStrideOffline\");
    for byte in volume_key.bytes() {
        let _ = write!(path, "{byte:02x}");
    }
    if !folder.is_empty() {
        path.push('\\');
        path.push_str(folder);
    }
    path.push('\\');
    path.push_str(file_name);
    PathBuf::from(path)
}

pub fn catalog_files(hits: Vec<Hit>, letters: &HashMap<String, char>) -> CatalogFiles {
    let mut files = CatalogFiles::default();
    for hit in hits {
        let path = match letters.get(&hit.volume_key) {
            Some(&letter) if hit.connected => {
                folder_on_letter(letter, &hit.folder).join(&hit.file_name)
            }
            _ => {
                let path = offline_image_path(&hit.volume_key, &hit.folder, &hit.file_name);
                files.offline.insert(path.clone());
                path
            }
        };
        files.values.insert(path.clone(), hit.values);
        files.known.insert(
            path.clone(),
            CatalogFileMetadata {
                volume_key: hit.volume_key,
                folder: hit.folder,
                file_name: hit.file_name,
                rating: Rating {
                    stars: hit.stars,
                    label: hit.label,
                },
                turn: hit.orientation,
                xmp_capture_time: hit.xmp_capture_time,
            },
        );
        files.paths.push(path);
    }
    files
}

/// Names the distinct parent folders using the same disambiguation as the Recent list.
/// For offline images, the labels come from the catalog's relative folders.
pub fn folder_labels(
    paths: &[PathBuf],
    offline_folders: &HashMap<PathBuf, String>,
) -> HashMap<PathBuf, String> {
    let mut seen = HashSet::new();
    let folders: Vec<_> = paths
        .iter()
        .filter(|path| !offline_folders.contains_key(*path))
        .filter_map(|path| path.parent())
        .filter(|&folder| seen.insert(folder))
        .map(Path::to_path_buf)
        .collect();
    let names = list_names(&folders);
    let mut labels: HashMap<_, _> = folders.into_iter().zip(names).collect();

    let mut seen = HashSet::new();
    let folders: Vec<PathBuf> = offline_folders
        .values()
        .filter(|folder| !folder.is_empty() && seen.insert(*folder))
        .map(PathBuf::from)
        .collect();
    let names = list_names(&folders);
    let names: HashMap<_, _> = folders.into_iter().zip(names).collect();
    labels.extend(offline_folders.iter().filter_map(|(path, folder)| {
        let label = names.get(Path::new(folder))?;
        Some((path.parent()?.to_path_buf(), label.clone()))
    }));
    labels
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
            let mut search = CatalogSearch {
                kind: before.clone(),
                ..CatalogSearch::default()
            };
            search.catalog_volume_moved("old", "old", "Ignored");
            assert_eq!(search.kind, before);
            assert!(!search.moved);
            search.catalog_volume_moved("old", "new", "New Disk");
            assert_eq!(search.kind, after);
            assert_eq!(search.moved, before != after);
            assert!(search.disk_names.is_empty());
        }
    }

    #[test]
    fn moving_a_volume_changes_known_keys_and_disk_names_in_all_photos() {
        let offline = offline_image_path("old", "Photos", "a.jpg");
        let other = offline_image_path("other", "Photos", "a.jpg");
        let known = |key: &str| CatalogFileMetadata {
            volume_key: key.into(),
            folder: "Photos".into(),
            file_name: "a.jpg".into(),
            ..CatalogFileMetadata::default()
        };
        let mut search = CatalogSearch {
            kind: CatalogKind::AllPhotos,
            folder_disconnected: true,
            offline: HashSet::from([offline.clone(), other.clone()]),
            not_unique: HashSet::from(["old".into(), "other".into()]),
            disk_names: HashMap::from([
                ("old".into(), "Old Disk".into()),
                ("other".into(), "Other Disk".into()),
            ]),
            known: HashMap::from([
                (offline.clone(), known("old")),
                (other.clone(), known("other")),
            ]),
            ..CatalogSearch::default()
        };

        let before = search.clone();
        search.catalog_volume_moved("old", "old", "Ignored");
        assert_eq!(search, before);

        search.catalog_volume_moved("old", "new", "New Disk");
        assert_eq!(
            search,
            CatalogSearch {
                known: HashMap::from([(offline, known("new")), (other, known("other"))]),
                disk_names: HashMap::from([
                    ("new".into(), "New Disk".into()),
                    ("other".into(), "Other Disk".into()),
                ]),
                not_unique: HashSet::from(["other".into()]),
                moved: true,
                ..before
            }
        );
    }

    #[test]
    fn moving_a_volume_retires_its_conflict_key_even_without_a_disk_name() {
        let mut search = CatalogSearch {
            not_unique: HashSet::from(["old".into(), "other".into()]),
            disk_names: HashMap::from([("new".into(), "Existing Name".into())]),
            ..CatalogSearch::default()
        };
        search.catalog_volume_moved("old", "new", "New Disk");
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
            catalog_files(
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
            );
            let tab = tabs.active_mut().unwrap();
            tab.current = 1;
            let old_path = tab.files[tab.current].clone();
            assert_eq!(
                tab.catalog.as_ref().unwrap().is_offline(&old_path),
                !connected
            );
            tab.catalog
                .as_mut()
                .unwrap()
                .catalog_volume_moved("old", "new", "New Disk");

            tabs.set_catalog_files(0, order, files("new", 'F', true), (0, 0));

            let tab = tabs.active().unwrap();
            assert_eq!(tab.current, 1);
            assert_eq!(tab.files[tab.current], Path::new(r"F:\Photos\b.jpg"));
            let search = tab.catalog.as_ref().unwrap();
            assert!(!search.moved);
            assert!(!search.folder_disconnected);
            assert!(search.offline.is_empty());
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
            let mut search = CatalogSearch {
                kind: kind(folder, "Kept"),
                ..CatalogSearch::default()
            };
            search.catalog_folder_moved("one", "Old", to);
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
        let mut search = CatalogSearch {
            known: cases
                .into_iter()
                .map(|(name, disk, folder, _)| {
                    (
                        PathBuf::from(name),
                        CatalogFileMetadata {
                            volume_key: disk.into(),
                            folder: folder.into(),
                            file_name: name.into(),
                            ..CatalogFileMetadata::default()
                        },
                    )
                })
                .collect(),
            ..CatalogSearch::default()
        };
        search.catalog_folder_moved("one", "Old", "New");
        assert!(search.moved);
        assert_eq!(search.kind, CatalogKind::Search);
        assert_eq!(search.known.len(), cases.len());
        for (name, disk, _, expected_folder) in cases {
            let file = &search.known[Path::new(name)];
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
    fn catalog_files_follow_hit_order_and_keep_offline_hits_with_their_values() {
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
        let files = catalog_files(
            hits,
            &HashMap::from([("first".into(), 'E'), ("offline".into(), 'G')]),
        );
        let offline = offline_image_path("offline", "b", "x.arw");
        let lost = offline_image_path("lost", "", "x.arw");
        assert_eq!(
            files.paths,
            [PathBuf::from(r"E:\a\x.arw"), offline.clone(), lost.clone()]
        );
        assert_eq!(files.offline, HashSet::from([offline, lost]));
        assert_eq!(files.values.len(), 3);
        assert_eq!(files.known.len(), 3);
        for (path, disk, folder, title, stars, label, turn, time) in [
            (
                &files.paths[0],
                "first",
                "a",
                "Osprey",
                4,
                "Green",
                6,
                "2024:02:03 04:05:06",
            ),
            (
                &files.paths[1],
                "offline",
                "b",
                "Eagle",
                2,
                "Red",
                1,
                "2023:02:03 04:05:06",
            ),
            (
                &files.paths[2],
                "lost",
                "",
                "Hawk",
                3,
                "Blue",
                8,
                "2019:02:03 04:05:06",
            ),
        ] {
            assert_eq!(
                files.values[path].value(Field::Title),
                Some(&Value::Text(title.into()))
            );
            assert_eq!(
                files.known[path],
                CatalogFileMetadata {
                    volume_key: disk.into(),
                    folder: folder.into(),
                    file_name: "x.arw".into(),
                    rating: Rating {
                        stars: Some(stars),
                        label: Some(label.into())
                    },
                    turn: Some(turn),
                    xmp_capture_time: Some(time.into()),
                }
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn folder_labels_disambiguate_only_distinct_folders_with_the_same_name() {
        let first = PathBuf::from(r"E:\2024\fåglar");
        let second = PathBuf::from(r"G:\2019\fåglar");
        assert_eq!(
            folder_labels(&[first.join("x.arw"), first.join("y.arw")], &HashMap::new()),
            HashMap::from([(first.clone(), "fåglar".into())])
        );
        assert_eq!(
            folder_labels(
                &[
                    first.join("x.arw"),
                    second.join("x.arw"),
                    first.join("y.arw"),
                ],
                &HashMap::new(),
            ),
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
        let mut offline_folders = HashMap::from([
            (archive.clone(), r"Archive\2019".into()),
            (top.clone(), String::new()),
        ]);
        let labels = folder_labels(&[archive.clone(), top.clone()], &offline_folders);
        assert_eq!(
            labels,
            HashMap::from([(archive.parent().unwrap().into(), "2019".into())])
        );
        offline_folders.insert(backup.clone(), r"Backup\2019".into());
        offline_folders.insert(archive_on_another_disk.clone(), r"Archive\2019".into());
        assert_eq!(
            folder_labels(
                &[
                    archive.clone(),
                    backup.clone(),
                    archive_on_another_disk.clone(),
                    top,
                    connected.clone()
                ],
                &offline_folders,
            ),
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
        let original = CatalogFileMetadata {
            xmp_capture_time: Some("2024:02:03 04:05:06".into()),
            ..CatalogFileMetadata::default()
        };
        let mut search = CatalogSearch {
            known: HashMap::from([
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
            search.known,
            HashMap::from([
                (
                    first,
                    CatalogFileMetadata {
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
        let original = CatalogFileMetadata {
            turn: Some(6),
            xmp_capture_time: Some("2024:02:03 04:05:06".into()),
            ..CatalogFileMetadata::default()
        };
        let mut search = CatalogSearch {
            known: HashMap::from([(path.clone(), original.clone())]),
            ..CatalogSearch::default()
        };
        let rating = Rating {
            stars: Some(4),
            label: Some("Green".into()),
        };
        search.note_rating(&path, rating.clone());
        let mut expected = CatalogFileMetadata { rating, ..original };
        assert_eq!(search.known[&path], expected);

        search.note_turn(&path, 3);
        expected.turn = Some(3);
        let absent = Path::new("absent.arw");
        search.note_rating(absent, Rating::default());
        search.note_turn(absent, 8);
        assert_eq!(search.known, HashMap::from([(path, expected)]));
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
