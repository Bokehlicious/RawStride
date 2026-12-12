//! Target validation and background image checks for moving a catalog volume.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use rawstride_catalog::{CatalogError, Reader, RootRow};

use crate::catalog_locate::{matches_local_size, sample_stamps};
use crate::catalog_volumes::CatalogPlace;
use crate::library_text::{catalog_library_disk_name, drive_text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeMoveRefusal {
    SameDisk,
    Held,
}

pub fn volume_move_target(
    roots: &[RootRow],
    volume_key: &str,
    place: &CatalogPlace,
) -> Result<(), VolumeMoveRefusal> {
    if place.volume_key == volume_key {
        return Err(VolumeMoveRefusal::SameDisk);
    }
    if roots.iter().any(|root| root.volume_key == place.volume_key) {
        return Err(VolumeMoveRefusal::Held);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VolumeFound {
    pub looked_for: usize,
    pub found: usize,
}

#[derive(Debug)]
pub struct VolumeCheck {
    pub volume_key: String,
    pub place: CatalogPlace,
    reply: Receiver<Result<VolumeFound, CatalogError>>,
}

impl VolumeCheck {
    pub fn start(catalog: PathBuf, volume_key: String, place: CatalogPlace) -> io::Result<Self> {
        let (send, reply) = mpsc::channel();
        let key = volume_key.clone();
        let letter = place.letter;
        thread::Builder::new()
            .name("catalog-volume".into())
            .spawn(move || {
                let _ = send.send(check_images(catalog, &key, letter));
            })?;
        Ok(Self {
            volume_key,
            place,
            reply,
        })
    }

    /// Polls without blocking. After the first `Some`, drop the check instead of polling again.
    pub fn poll(&self) -> Option<Result<VolumeFound, CatalogError>> {
        match self.reply.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(CatalogError::Thread(
                "catalog-volume ended without a result".into(),
            ))),
        }
    }
}

fn check_images(
    catalog: PathBuf,
    volume_key: &str,
    letter: char,
) -> Result<VolumeFound, CatalogError> {
    // Drop the reader before looking for files on disk.
    let mut stamps = Reader::open(&catalog)?.stamps(volume_key, "")?;
    let mut counts = VolumeFound {
        looked_for: 0,
        found: 0,
    };
    for stamp in sample_stamps(&mut stamps) {
        counts.looked_for += 1;
        if matches_local_size(stamp, letter, &stamp.folder) {
            counts.found += 1;
        }
    }
    Ok(counts)
}

pub fn old_volume_name(root: &RootRow) -> String {
    catalog_library_disk_name(root.label.as_deref(), root.last_letter, &root.volume_key)
}

pub fn new_volume_name(place: &CatalogPlace) -> String {
    catalog_library_disk_name(
        place.label.as_deref(),
        Some(place.letter),
        &place.volume_key,
    )
}

pub fn new_volume_text(place: &CatalogPlace) -> String {
    drive_text(place.letter, place.label.as_deref(), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "old";

    fn root(volume_key: &str, path: &str) -> RootRow {
        RootRow {
            volume_key: volume_key.into(),
            path: path.into(),
            label: None,
            last_letter: None,
            last_seen: None,
        }
    }

    fn place(volume_key: &str, path: &str) -> CatalogPlace {
        CatalogPlace {
            volume_key: volume_key.into(),
            path: path.into(),
            label: None,
            letter: 'F',
        }
    }

    #[test]
    fn volume_targets_are_checked_by_disk_key_regardless_of_picked_path() {
        let roots = [
            root(OLD, "Photos"),
            root("held", "Other"),
            root("same-folder", "Photos"),
        ];
        for path in ["", r"Photos\Day"] {
            for (disk, result) in [
                ("free", Ok(())),
                (OLD, Err(VolumeMoveRefusal::SameDisk)),
                ("held", Err(VolumeMoveRefusal::Held)),
                ("same-folder", Err(VolumeMoveRefusal::Held)),
            ] {
                assert_eq!(volume_move_target(&roots, OLD, &place(disk, path)), result);
            }
        }
    }

    #[test]
    fn volume_names_use_labels_then_letters_then_keys() {
        let mut old = root(OLD, "Photos");
        assert_eq!(old_volume_name(&old), OLD);
        old.last_letter = Some('E');
        assert_eq!(old_volume_name(&old), "E:");
        old.label = Some(String::new());
        assert_eq!(old_volume_name(&old), "E:");
        old.label = Some("Archive".into());
        assert_eq!(old_volume_name(&old), "Archive");

        let mut new = place("new", "");
        assert_eq!(new_volume_name(&new), "F:");
        assert_eq!(new_volume_text(&new), "F:");
        new.label = Some("Photos".into());
        assert_eq!(new_volume_name(&new), "Photos");
        assert_eq!(new_volume_text(&new), "Photos (F:)");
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
                    "rawstride-catalog-volume-{}-{id}",
                    std::process::id()
                ));
                fs::create_dir(&path).unwrap();
                Self(path)
            }

            fn folder(&self, name: &str) -> CatalogPlace {
                let folder = self.0.join(name);
                fs::create_dir(&folder).unwrap();
                catalog_place(&folder).unwrap()
            }

            fn catalog(&self, roots: &[(&str, &CatalogPlace)], images: Vec<Change>) -> PathBuf {
                let path = self.0.join("catalog.sqlite");
                let writer = Writer::start(&path).unwrap();
                let changes = roots
                    .iter()
                    .map(|&(disk, folder)| Change::AddRoot {
                        volume_key: disk.into(),
                        label: None,
                        letter: None,
                        path: folder.path.clone(),
                    })
                    .chain(images)
                    .collect();
                writer.write(changes).unwrap().recv().unwrap().unwrap();
                writer.close().unwrap();
                path
            }

            fn write_image(&self, folder: &str, name: &str, bytes: &[u8]) {
                fs::write(self.0.join(folder).join(name), bytes).unwrap();
            }
        }

        impl Drop for TestDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        fn image(disk: &str, folder: &CatalogPlace, name: &str) -> Change {
            Change::Upsert(ImageRecord {
                volume_key: disk.into(),
                folder: folder.path.clone(),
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

        fn missing(folder: &CatalogPlace, name: &str) -> Change {
            Change::SetMissing {
                volume_key: OLD.into(),
                folder: folder.path.clone(),
                file_name: name.into(),
                missing: true,
            }
        }

        fn check(
            catalog: &std::path::Path,
            picked: &CatalogPlace,
        ) -> Result<VolumeFound, CatalogError> {
            let check = VolumeCheck::start(catalog.to_owned(), OLD.into(), picked.clone()).unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(result) = check.poll() {
                    return result;
                }
                assert!(Instant::now() < deadline, "volume check did not answer");
                thread::sleep(Duration::from_millis(5));
            }
        }

        #[test]
        fn counts_all_some_and_no_images_across_roots_on_the_old_disk_only() {
            let dir = TestDir::new();
            let first = dir.folder("First");
            let second = dir.folder("Second");
            let picked = dir.folder("Picked");
            let catalog = dir.catalog(
                &[(OLD, &first), (OLD, &second), ("other", &picked)],
                vec![
                    image(OLD, &first, "one.jpg"),
                    image(OLD, &second, "two.jpg"),
                    image("other", &picked, "three.jpg"),
                ],
            );
            dir.write_image("Picked", "three.jpg", b"size");
            assert_eq!(
                check(&catalog, &picked).unwrap(),
                VolumeFound {
                    looked_for: 2,
                    found: 0
                }
            );
            dir.write_image("Second", "two.jpg", b"size");
            assert_eq!(
                check(&catalog, &picked).unwrap(),
                VolumeFound {
                    looked_for: 2,
                    found: 1
                }
            );
            dir.write_image("First", "one.jpg", b"size");
            assert_eq!(
                check(&catalog, &picked).unwrap(),
                VolumeFound {
                    looked_for: 2,
                    found: 2
                }
            );
        }

        #[test]
        fn checks_size_and_ignores_modified_time() {
            let dir = TestDir::new();
            let folder = dir.folder("Photos");
            let catalog = dir.catalog(&[(OLD, &folder)], vec![image(OLD, &folder, "a.jpg")]);
            dir.write_image("Photos", "a.jpg", b"wrong size");
            assert_eq!(
                check(&catalog, &folder).unwrap(),
                VolumeFound {
                    looked_for: 1,
                    found: 0
                }
            );
            dir.write_image("Photos", "a.jpg", b"size");
            let local =
                crate::catalog_index::local_stamp(&dir.0.join(r"Photos\a.jpg"), &folder.path)
                    .unwrap();
            assert_ne!(local.mtime_ns, 200);
            assert_eq!(
                check(&catalog, &folder).unwrap(),
                VolumeFound {
                    looked_for: 1,
                    found: 1
                }
            );
        }

        #[test]
        fn samples_missing_images_only_when_every_image_is_missing() {
            let dir = TestDir::new();
            let folder = dir.folder("Photos");
            let catalog = dir.catalog(
                &[(OLD, &folder)],
                vec![
                    image(OLD, &folder, "a.jpg"),
                    image(OLD, &folder, "b.jpg"),
                    missing(&folder, "a.jpg"),
                ],
            );
            dir.write_image("Photos", "a.jpg", b"size");
            assert_eq!(
                check(&catalog, &folder).unwrap(),
                VolumeFound {
                    looked_for: 1,
                    found: 0
                }
            );

            let writer = Writer::start(&catalog).unwrap();
            writer
                .write(vec![missing(&folder, "b.jpg")])
                .unwrap()
                .recv()
                .unwrap()
                .unwrap();
            writer.close().unwrap();
            assert_eq!(
                check(&catalog, &folder).unwrap(),
                VolumeFound {
                    looked_for: 2,
                    found: 1
                }
            );
        }

        #[test]
        fn checks_at_most_two_hundred_images() {
            let dir = TestDir::new();
            let folder = dir.folder("Photos");
            let catalog = dir.catalog(
                &[(OLD, &folder)],
                (0..250)
                    .map(|id| image(OLD, &folder, &format!("{id:03}.jpg")))
                    .collect(),
            );
            dir.write_image("Photos", "248.jpg", b"size");
            assert_eq!(
                check(&catalog, &folder).unwrap(),
                VolumeFound {
                    looked_for: 200,
                    found: 1
                }
            );
        }

        #[test]
        fn returns_zero_for_an_empty_disk_and_an_error_for_an_unopenable_catalog() {
            let dir = TestDir::new();
            let folder = dir.folder("Photos");
            let catalog = dir.catalog(&[(OLD, &folder)], Vec::new());
            assert_eq!(
                check(&catalog, &folder).unwrap(),
                VolumeFound {
                    looked_for: 0,
                    found: 0
                }
            );
            assert!(check(&dir.0.join("absent.sqlite"), &folder).is_err());
        }

        #[test]
        fn reports_a_thread_error_if_the_worker_ends_without_answering() {
            let (send, reply) = mpsc::channel();
            let check = VolumeCheck {
                volume_key: OLD.into(),
                place: place("new", ""),
                reply,
            };
            assert!(check.poll().is_none());
            thread::spawn(move || drop(send)).join().unwrap();
            assert!(matches!(check.poll(), Some(Err(CatalogError::Thread(_)))));
        }
    }
}
