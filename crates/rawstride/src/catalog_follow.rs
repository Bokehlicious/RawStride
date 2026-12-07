//! Catalog work implied by RawStride's completed file operations (ADR 0030 K4b).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rawstride_catalog::Change;

use crate::{CatalogPlace, IndexRoot, is_listed, lies_under};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnWrite {
    Written(PathBuf),
    Moved { from: PathBuf, to: PathBuf },
    Removed(PathBuf),
}

/// Files to read, grouped by catalog root, each with its stored parent folder and disk path.
pub type CatalogReadGroups = Vec<(IndexRoot, Vec<(String, PathBuf)>)>;

impl CatalogPlace {
    /// Find the connected catalog root covering this folder.
    pub fn connected_root<'a>(&self, roots: &'a [IndexRoot]) -> Option<&'a IndexRoot> {
        roots
            .iter()
            .find(|root| root.volume_key == self.volume_key && lies_under(&self.path, &root.path))
    }
}

/// Plan removals and reads using places already looked up on disk. A move's two paths
/// are matched independently, so it can also enter or leave the catalog.
pub fn plan_own_writes(
    writes: &[OwnWrite],
    roots: &[IndexRoot],
    places: &HashMap<PathBuf, Option<CatalogPlace>>,
) -> (Vec<Change>, CatalogReadGroups) {
    let locate = |path: &Path| {
        if !is_listed(path) {
            return None;
        }
        let place = places.get(path.parent()?)?.as_ref()?;
        let root = place.connected_root(roots)?;
        Some((place, root))
    };

    let mut removes = Vec::new();
    let mut reads = CatalogReadGroups::new();
    for write in writes {
        let (remove, read) = match write {
            OwnWrite::Written(path) => (None, Some(path)),
            OwnWrite::Moved { from, to } => (Some(from), Some(to)),
            OwnWrite::Removed(path) => (Some(path), None),
        };
        if let Some(path) = remove
            && let Some((place, _)) = locate(path)
            && let Some(name) = path.file_name().and_then(|name| name.to_str())
        {
            removes.push(Change::Remove {
                volume_key: place.volume_key.clone(),
                folder: place.path.clone(),
                file_name: name.to_owned(),
            });
        }
        if let Some(path) = read
            && let Some((place, root)) = locate(path)
        {
            let file = (place.path.clone(), path.clone());
            match reads.iter_mut().find(|(group, _)| group == root) {
                Some((_, files)) => files.push(file),
                None => reads.push((root.clone(), vec![file])),
            }
        }
    }
    (removes, reads)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(path: &str) -> IndexRoot {
        IndexRoot {
            volume_key: "disk".into(),
            label: None,
            letter: 'E',
            path: path.into(),
        }
    }

    fn places() -> HashMap<PathBuf, Option<CatalogPlace>> {
        [
            ("photos", "Photos", "disk"),
            ("trip", r"Photos\Trip", "disk"),
            ("archive", "Archive", "disk"),
            ("outside", "Photos Elsewhere", "disk"),
            ("other-disk", "Photos", "other"),
        ]
        .into_iter()
        .map(|(parent, folder, volume)| {
            (
                parent.into(),
                Some(CatalogPlace {
                    volume_key: volume.into(),
                    label: None,
                    letter: 'E',
                    path: folder.into(),
                }),
            )
        })
        .chain([(PathBuf::from("refused"), None)])
        .collect()
    }

    fn remove(folder: &str, name: &str) -> Change {
        Change::Remove {
            volume_key: "disk".into(),
            folder: folder.into(),
            file_name: name.into(),
        }
    }

    #[test]
    fn only_listed_images_in_connected_catalog_folders_are_read() {
        let writes = [
            "trip/Shot.JPG",
            "photos/Shot.xmp",
            "photos/notes.txt",
            "outside/shot.jpg",
            "other-disk/shot.jpg",
            "refused/shot.jpg",
        ]
        .map(|path| OwnWrite::Written(path.into()));
        assert_eq!(
            plan_own_writes(&writes, &[root("Photos")], &places()),
            (
                vec![],
                vec![(
                    root("Photos"),
                    vec![(r"Photos\Trip".into(), "trip/Shot.JPG".into())]
                )]
            )
        );
    }

    #[test]
    fn moves_remove_and_read_each_path_in_its_own_catalog_folder() {
        for (from, to, removes, read_root, folder) in [
            (
                "photos",
                "trip",
                vec![remove("Photos", "Shot.JPG")],
                Some("Photos"),
                r"Photos\Trip",
            ),
            (
                "photos",
                "archive",
                vec![remove("Photos", "Shot.JPG")],
                Some("Archive"),
                "Archive",
            ),
            (
                "photos",
                "outside",
                vec![remove("Photos", "Shot.JPG")],
                None,
                "",
            ),
            ("outside", "photos", vec![], Some("Photos"), "Photos"),
        ] {
            let to = PathBuf::from(to).join("Shot.JPG");
            let writes = [OwnWrite::Moved {
                from: PathBuf::from(from).join("Shot.JPG"),
                to: to.clone(),
            }];
            let reads = read_root
                .map(|path| (root(path), vec![(folder.into(), to)]))
                .into_iter()
                .collect();
            assert_eq!(
                plan_own_writes(&writes, &[root("Photos"), root("Archive")], &places()),
                (removes, reads)
            );
        }
    }

    #[test]
    fn a_delete_removes_the_exact_stored_image_name() {
        assert_eq!(
            plan_own_writes(
                &[
                    OwnWrite::Removed("photos/Shot.JPG".into()),
                    OwnWrite::Removed("photos/Shot.xmp".into())
                ],
                &[root("Photos")],
                &places()
            ),
            (vec![remove("Photos", "Shot.JPG")], vec![])
        );
    }

    #[test]
    fn files_are_grouped_by_catalog_root() {
        let writes = ["photos/a.jpg", "archive/b.jpg", "trip/c.jpg"]
            .map(|path| OwnWrite::Written(path.into()));
        assert_eq!(
            plan_own_writes(&writes, &[root("Photos"), root("Archive")], &places()),
            (
                vec![],
                vec![
                    (
                        root("Photos"),
                        vec![
                            ("Photos".into(), "photos/a.jpg".into()),
                            (r"Photos\Trip".into(), "trip/c.jpg".into())
                        ]
                    ),
                    (
                        root("Archive"),
                        vec![("Archive".into(), "archive/b.jpg".into())]
                    ),
                ]
            )
        );
    }
}
