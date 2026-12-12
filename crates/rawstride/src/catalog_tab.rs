use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use rawstride_catalog::{Hit, Scope, SortBy};
use rawstride_metadata::Rating;

use crate::catalog_volumes::folder_on_letter;
use crate::library::list_names;
use crate::meta_filter::ImageValues;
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
    pub labels: HashMap<PathBuf, String>,
    pub known: HashMap<PathBuf, CatalogFileMetadata>,
}

impl CatalogSearch {
    /// Keeps the rating and turn to use when the tab is loaded again after a write.
    pub fn note_written(&mut self, path: &Path, rating: Rating, turn: Option<u16>) {
        if let Some(known) = self.known.get_mut(path) {
            known.rating = rating;
            known.turn = turn;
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

/// The paths in query order and the values supplied for each path.
#[derive(Debug, Default)]
pub struct CatalogFiles {
    pub paths: Vec<PathBuf>,
    pub values: HashMap<PathBuf, ImageValues>,
    pub known: HashMap<PathBuf, CatalogFileMetadata>,
    pub listed: u64,
    pub found: u64,
    /// Hits whose disk lost its drive letter after the query.
    pub not_connected: u64,
    /// The folder's volume was disconnected, independently of its hit count.
    pub folder_disconnected: bool,
}

pub fn catalog_files(hits: Vec<Hit>, letters: &HashMap<String, char>) -> CatalogFiles {
    let mut files = CatalogFiles::default();
    for hit in hits {
        let Some(&letter) = letters.get(&hit.volume_key) else {
            files.not_connected += 1;
            continue;
        };
        let path = folder_on_letter(letter, &hit.folder).join(&hit.file_name);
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
pub fn folder_labels(paths: &[PathBuf]) -> HashMap<PathBuf, String> {
    let mut seen = HashSet::new();
    let folders: Vec<_> = paths
        .iter()
        .filter_map(|path| path.parent())
        .filter(|&folder| seen.insert(folder))
        .map(Path::to_path_buf)
        .collect();
    let names = list_names(&folders);
    folders.into_iter().zip(names).collect()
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
    fn catalog_files_follow_hit_order_across_volumes_and_skip_a_lost_disk() {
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
            }
        };
        let hits = vec![
            hit("first", "a", "Osprey", 4, "Green", 6, "2024:02:03 04:05:06"),
            hit("lost", "b", "Eagle", 2, "Red", 1, "2023:02:03 04:05:06"),
            hit("second", "", "Hawk", 3, "Blue", 8, "2019:02:03 04:05:06"),
        ];
        let files = catalog_files(
            hits,
            &HashMap::from([("first".into(), 'E'), ("second".into(), 'G')]),
        );
        assert_eq!(files.not_connected, 1);
        assert_eq!(
            files.paths,
            [PathBuf::from(r"E:\a\x.arw"), PathBuf::from(r"G:\x.arw")]
        );
        assert_eq!(files.values.len(), 2);
        assert_eq!(files.known.len(), 2);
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
                "second",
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
            folder_labels(&[first.join("x.arw"), first.join("y.arw")]),
            HashMap::from([(first.clone(), "fåglar".into())])
        );
        assert_eq!(
            folder_labels(&[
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
