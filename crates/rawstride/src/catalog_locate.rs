//! Target validation and background image checks for moving a catalog folder.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use rawstride_catalog::{CatalogError, Reader, RootRow, StoredStamp};

use crate::catalog_index::local_stamp;
use crate::catalog_volumes::{CatalogPlace, Nesting, folder_on_letter, moved_path, nesting};

const LOCATE_SAMPLE: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocateTarget {
    Same,
    Move,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocateRefusal {
    OtherDisk,
    Held(String),
}

pub fn locate_target(
    roots: &[RootRow],
    volume_key: &str,
    from: &str,
    place: &CatalogPlace,
) -> Result<LocateTarget, LocateRefusal> {
    if place.volume_key != volume_key {
        return Err(LocateRefusal::OtherDisk);
    }
    if place.path == from {
        return Ok(LocateTarget::Same);
    }
    let existing = roots
        .iter()
        .filter(|root| root.volume_key == volume_key && root.path != from)
        .map(|root| (root.volume_key.clone(), root.path.clone()))
        .collect::<Vec<_>>();
    match nesting(&existing, &(place.volume_key.clone(), place.path.clone())) {
        Nesting::Separate => Ok(LocateTarget::Move),
        Nesting::Same => Err(LocateRefusal::Held(place.path.clone())),
        Nesting::Inside(root) => Err(LocateRefusal::Held(root)),
        Nesting::Above(roots) => Err(LocateRefusal::Held(
            roots
                .into_iter()
                .next()
                .unwrap_or_else(|| place.path.clone()),
        )),
    }
}

#[derive(Debug)]
pub struct LocateCheck {
    pub volume_key: String,
    pub from: String,
    pub place: CatalogPlace,
    pub folder: PathBuf,
    reply: Receiver<Result<bool, CatalogError>>,
}

impl LocateCheck {
    pub fn start(
        catalog: PathBuf,
        volume_key: String,
        from: String,
        place: CatalogPlace,
        folder: PathBuf,
    ) -> io::Result<Self> {
        let (send, reply) = mpsc::channel();
        let key = volume_key.clone();
        let old_path = from.clone();
        let target = place.clone();
        thread::Builder::new()
            .name("catalog-locate".into())
            .spawn(move || {
                let _ = send.send(check_images(catalog, &key, &old_path, &target));
            })?;
        Ok(Self {
            volume_key,
            from,
            place,
            folder,
            reply,
        })
    }

    /// Polls without blocking. After the first `Some`, drop the check instead of polling again.
    pub fn poll(&self) -> Option<Result<bool, CatalogError>> {
        match self.reply.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(CatalogError::Thread(
                "catalog-locate ended without a result".into(),
            ))),
        }
    }
}

fn sample_indexes(len: usize) -> impl Iterator<Item = usize> {
    let count = len.min(LOCATE_SAMPLE);
    (0..count).map(move |i| (i as u128 * len as u128 / count as u128) as usize)
}

pub(crate) fn sample_stamps(stamps: &mut Vec<StoredStamp>) -> impl Iterator<Item = &StoredStamp> {
    if stamps.iter().any(|stamp| !stamp.missing) {
        stamps.retain(|stamp| !stamp.missing);
    }
    sample_indexes(stamps.len()).filter_map(|index| stamps.get(index))
}

pub(crate) fn matches_local_size(stamp: &StoredStamp, letter: char, folder: &str) -> bool {
    let path = folder_on_letter(letter, folder).join(&stamp.file_name);
    local_stamp(&path, folder).is_some_and(|local| local.size == stamp.size)
}

fn check_images(
    catalog: PathBuf,
    volume_key: &str,
    from: &str,
    place: &CatalogPlace,
) -> Result<bool, CatalogError> {
    // Drop the reader before looking for files on disk.
    let mut stamps = Reader::open(&catalog)?.stamps(volume_key, from)?;
    if stamps.is_empty() {
        return Ok(true);
    }
    Ok(sample_stamps(&mut stamps).any(|stamp| {
        moved_path(&stamp.folder, from, &place.path)
            .is_some_and(|folder| matches_local_size(stamp, place.letter, &folder))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VOLUME: &str = "disk";
    const FROM: &str = r"Photos\Old";

    fn place(volume_key: &str, path: &str) -> CatalogPlace {
        CatalogPlace {
            volume_key: volume_key.into(),
            label: None,
            letter: 'E',
            path: path.into(),
        }
    }

    #[test]
    fn locate_refuses_only_other_disks_and_overlap_with_other_roots() {
        let roots = [
            (VOLUME, FROM),
            (VOLUME, r"Archive\First"),
            (VOLUME, r"Archive\Second"),
            ("other", "Free"),
        ]
        .map(|(volume_key, path)| RootRow {
            volume_key: volume_key.into(),
            label: None,
            last_letter: None,
            last_seen: None,
            path: path.into(),
        });

        assert_eq!(
            locate_target(&roots, VOLUME, FROM, &place("other", FROM)),
            Err(LocateRefusal::OtherDisk)
        );
        assert_eq!(
            locate_target(&roots, VOLUME, FROM, &place(VOLUME, FROM)),
            Ok(LocateTarget::Same)
        );
        for path in ["Unused", "Free", r"Photos\Old\Day", "Photos"] {
            assert_eq!(
                locate_target(&roots, VOLUME, FROM, &place(VOLUME, path)),
                Ok(LocateTarget::Move)
            );
        }
        for path in [r"Archive\First", r"Archive\First\Day", "Archive"] {
            assert_eq!(
                locate_target(&roots, VOLUME, FROM, &place(VOLUME, path)),
                Err(LocateRefusal::Held(r"Archive\First".into()))
            );
        }
    }

    #[test]
    fn sample_is_bounded_and_spans_the_catalog_rows() {
        assert_eq!(sample_indexes(0).count(), 0);
        assert!(sample_indexes(200).eq(0..200));
        let indexes: Vec<_> = sample_indexes(503).collect();
        assert_eq!(indexes.len(), 200);
        assert!(indexes.into_iter().eq((0..200).map(|i| i * 503 / 200)));
    }

    #[test]
    fn disconnected_check_reports_a_thread_error() {
        let (send, reply) = mpsc::channel();
        let check = LocateCheck {
            volume_key: VOLUME.into(),
            from: FROM.into(),
            place: place(VOLUME, "New"),
            folder: PathBuf::from(r"E:\New"),
            reply,
        };
        assert!(check.poll().is_none());
        drop(send);
        assert!(matches!(check.poll(), Some(Err(CatalogError::Thread(_)))));
    }

    #[cfg(windows)]
    mod on_disk {
        use super::*;
        use crate::catalog_volumes::catalog_place;
        use rawstride_catalog::{Change, ImageRecord, Writer};
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::{Duration, Instant};

        struct TestDir(PathBuf);

        impl TestDir {
            fn new() -> Self {
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                let id = NEXT.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "rawstride-catalog-locate-{}-{id}",
                    std::process::id()
                ));
                fs::create_dir(&path).unwrap();
                Self(path)
            }

            fn catalog(&self, images: &[(&str, &str, bool)]) -> PathBuf {
                let path = self.0.join("catalog.sqlite");
                let writer = Writer::start(&path).unwrap();
                let mut changes = vec![Change::AddRoot {
                    volume_key: VOLUME.into(),
                    label: None,
                    letter: None,
                    path: FROM.into(),
                }];
                for &(folder, name, missing) in images {
                    changes.push(image(folder, name));
                    if missing {
                        changes.push(Change::SetMissing {
                            volume_key: VOLUME.into(),
                            folder: folder.into(),
                            file_name: name.into(),
                            missing,
                        });
                    }
                }
                writer.write(changes).unwrap().recv().unwrap().unwrap();
                writer.close().unwrap();
                path
            }

            fn folder(&self) -> PathBuf {
                let folder = self.0.join("picked");
                fs::create_dir(&folder).unwrap();
                folder
            }
        }

        impl Drop for TestDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        fn image(folder: &str, name: &str) -> Change {
            Change::Upsert(ImageRecord {
                volume_key: VOLUME.into(),
                folder: folder.into(),
                file_name: name.into(),
                size: 4,
                mtime_ns: 200,
                sidecar_size: None,
                sidecar_mtime_ns: None,
                unreadable: false,
                file_type: None,
                stars: None,
                label: None,
                capture_time: None,
                xmp_capture_time: None,
                orientation: None,
                camera: None,
                lens: None,
                focal_length: None,
                aperture: None,
                exposure_time: None,
                iso: None,
                title: None,
                headline: None,
                description: None,
                copyright_notice: None,
                city: None,
                country: None,
                location: None,
                latitude: None,
                longitude: None,
                keywords: Vec::new(),
                person_shown: Vec::new(),
                creators: Vec::new(),
                other_languages: Vec::new(),
            })
        }

        fn check(
            catalog: &std::path::Path,
            folder: &std::path::Path,
        ) -> Result<bool, CatalogError> {
            let place = catalog_place(folder).unwrap();
            let check = LocateCheck::start(
                catalog.to_owned(),
                VOLUME.into(),
                FROM.into(),
                place,
                folder.to_owned(),
            )
            .unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(result) = check.poll() {
                    return result;
                }
                assert!(Instant::now() < deadline, "locate check did not answer");
                thread::sleep(Duration::from_millis(5));
            }
        }

        #[test]
        fn a_matching_file_must_have_the_stored_name_and_size() {
            let dir = TestDir::new();
            let catalog = dir.catalog(&[(FROM, "one.jpg", false)]);
            let folder = dir.folder();
            let image = folder.join("one.jpg");

            assert!(!check(&catalog, &folder).unwrap());
            fs::create_dir(&image).unwrap();
            assert!(!check(&catalog, &folder).unwrap());
            fs::remove_dir(&image).unwrap();
            let other_case = folder.join("One.jpg");
            fs::write(&other_case, b"size").unwrap();
            assert!(!check(&catalog, &folder).unwrap());
            fs::remove_file(other_case).unwrap();
            fs::write(&image, b"wrong size").unwrap();
            assert!(!check(&catalog, &folder).unwrap());
            fs::write(&image, b"size").unwrap();
            assert!(check(&catalog, &folder).unwrap());
        }

        #[test]
        fn a_matching_image_can_be_in_a_subfolder() {
            let dir = TestDir::new();
            let catalog = dir.catalog(&[
                (FROM, "one.jpg", false),
                (r"Photos\Old\Day", "two.jpg", false),
            ]);
            let folder = dir.folder();
            fs::write(folder.join("one.jpg"), b"wrong size").unwrap();
            fs::create_dir(folder.join("Day")).unwrap();
            fs::write(folder.join(r"Day\two.jpg"), b"wrong size").unwrap();
            assert!(!check(&catalog, &folder).unwrap());
            fs::write(folder.join(r"Day\two.jpg"), b"size").unwrap();
            assert!(check(&catalog, &folder).unwrap());
        }

        #[test]
        fn missing_rows_are_sampled_only_when_all_rows_are_missing() {
            let folder_dir = TestDir::new();
            let folder = folder_dir.folder();
            fs::write(folder.join("missing.jpg"), b"size").unwrap();

            let mixed = TestDir::new();
            let catalog = mixed.catalog(&[(FROM, "missing.jpg", true), (FROM, "one.jpg", false)]);
            assert!(!check(&catalog, &folder).unwrap());

            let all_missing = TestDir::new();
            let catalog = all_missing.catalog(&[(FROM, "missing.jpg", true)]);
            assert!(check(&catalog, &folder).unwrap());
        }

        #[test]
        fn an_empty_catalog_folder_can_move_but_an_unreadable_catalog_is_an_error() {
            let dir = TestDir::new();
            let folder = dir.folder();
            assert!(check(&dir.catalog(&[]), &folder).unwrap());
            assert!(check(&dir.0.join("absent.sqlite"), &folder).is_err());
        }
    }
}
