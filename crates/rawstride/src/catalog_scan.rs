//! Catalog folder listing and change planning (ADR 0030 K3c).

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs::{self, DirEntry, Metadata};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use rawstride_catalog::StoredStamp;
use rawstride_metadata::{sidecar_path, supports_sidecar};

use crate::{catalog_volumes::lies_under, is_listed};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub images: Vec<ListedImage>,
    /// Stored folder paths whose contents could not be fully listed.
    pub unreadable_folders: Vec<String>,
    /// Lossy folder paths for reporting names that cannot be stored.
    pub invalid_name_folders: Vec<String>,
    pub unreadable_files: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ListedImage {
    pub folder: String,
    pub file_name: String,
    pub size: i64,
    pub mtime_ns: i64,
    pub sidecar: Option<(i64, i64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub read: Vec<ListedImage>,
    pub missing: Vec<(String, String)>,
    pub found: Vec<(String, String)>,
}

/// List the catalog folder and its descendants without following links.
pub fn list_root(root_dir: &Path, root: &str, stop: &AtomicBool) -> io::Result<Listing> {
    list(root_dir, root, stop, true)
}

/// List just the given folder with the same image and sidecar rules as a catalog root.
pub fn list_folder(dir: &Path, folder: &str, stop: &AtomicBool) -> io::Result<Listing> {
    list(dir, folder, stop, false)
}

fn list(dir: &Path, folder: &str, stop: &AtomicBool, recursive: bool) -> io::Result<Listing> {
    let mut listing = Listing {
        images: Vec::new(),
        unreadable_folders: Vec::new(),
        invalid_name_folders: Vec::new(),
        unreadable_files: Vec::new(),
    };
    let mut pending = vec![(dir.to_path_buf(), folder.to_owned())];
    let mut at_root = true;
    while let Some((path, folder)) = pending.pop() {
        if stop.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        match fs::read_dir(path) {
            Ok(entries) => list_entries(
                entries,
                &folder,
                &mut listing,
                recursive.then_some(&mut pending),
            )?,
            Err(error) if at_root => return Err(error),
            Err(_) => listing.unreadable_folders.push(folder),
        }
        at_root = false;
    }
    listing.images.sort_unstable_by(|left, right| {
        (&left.folder, &left.file_name).cmp(&(&right.folder, &right.file_name))
    });
    Ok(listing)
}

fn list_entries(
    entries: impl IntoIterator<Item = io::Result<DirEntry>>,
    folder: &str,
    listing: &mut Listing,
    mut pending: Option<&mut Vec<(PathBuf, String)>>,
) -> io::Result<()> {
    let mut incomplete = None;
    for entry in entries {
        let (file_type, entry) = match entry.and_then(|entry| Ok((entry.file_type()?, entry))) {
            Ok(entry) => entry,
            Err(error) => {
                incomplete = Some(error);
                continue;
            }
        };
        if file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        if file_type.is_dir() {
            let Some(pending) = pending.as_deref_mut() else {
                continue;
            };
            let child = if folder.is_empty() {
                name.to_string_lossy().into_owned()
            } else {
                format!("{folder}\\{}", name.to_string_lossy())
            };
            if name.to_str().is_none() {
                listing.invalid_name_folders.push(child);
            } else {
                match entry.metadata() {
                    Ok(metadata) if enters_directory(&name, &metadata) => {
                        pending.push((entry.path(), child));
                    }
                    Ok(_) => {}
                    Err(_) => listing.unreadable_folders.push(child),
                }
            }
        } else if file_type.is_file()
            && let Some(name) = name.to_str()
        {
            let path = entry.path();
            if is_listed(&path) {
                match stamp_file(&path, folder) {
                    Ok(image) => listing.images.push(image),
                    Err(_) => listing
                        .unreadable_files
                        .push((folder.to_owned(), name.to_owned())),
                }
            }
        }
    }
    if let Some(error) = incomplete {
        if pending.is_none() {
            return Err(error);
        }
        listing.unreadable_folders.push(folder.to_owned());
    }
    Ok(())
}

fn enters_directory(name: &OsStr, metadata: &Metadata) -> bool {
    metadata.is_dir()
        && !metadata.file_type().is_symlink()
        && name.to_str().is_some_and(|name| {
            !name.eq_ignore_ascii_case("$RECYCLE.BIN")
                && !name.eq_ignore_ascii_case("System Volume Information")
                && !excluded_directory(name, metadata)
        })
}

#[cfg(windows)]
fn excluded_directory(_: &str, metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SYSTEM,
    };

    metadata.file_attributes()
        & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_SYSTEM)
        != 0
}

#[cfg(not(windows))]
fn excluded_directory(name: &str, _: &Metadata) -> bool {
    name.starts_with('.')
}

/// Check each descendant from the catalog folder down, without following a skipped folder.
pub fn enters_folder(root_dir: &Path, folder: &Path) -> bool {
    let Ok(relative) = folder.strip_prefix(root_dir) else {
        return false;
    };
    let mut path = root_dir.to_owned();
    relative.components().all(|component| {
        let Component::Normal(name) = component else {
            return false;
        };
        path.push(name);
        fs::symlink_metadata(&path).is_ok_and(|metadata| enters_directory(name, &metadata))
    })
}

fn stamp(metadata: &Metadata) -> io::Result<(i64, i64)> {
    let size = i64::try_from(metadata.len()).unwrap_or(i64::MAX);
    let nanos = match metadata.modified()?.duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_nanos() as i128,
        Err(error) => -(error.duration().as_nanos() as i128),
    };
    let mtime_ns = nanos.clamp(i64::MIN.into(), i64::MAX.into()) as i64;
    Ok((size, mtime_ns))
}

/// Get the image's file stamp and, where supported, its adjacent sidecar's stamp.
pub fn stamp_file(path: &Path, folder: &str) -> io::Result<ListedImage> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(io::ErrorKind::InvalidData)?;
    let (size, mtime_ns) = stamp(&fs::metadata(path)?)?;
    let sidecar = if supports_sidecar(path) {
        match fs::metadata(sidecar_path(path)) {
            Ok(metadata) if metadata.is_file() => Some(stamp(&metadata)?),
            Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        }
    } else {
        None
    };
    Ok(ListedImage {
        folder: folder.to_owned(),
        file_name: file_name.to_owned(),
        size,
        mtime_ns,
        sidecar,
    })
}

fn changed(image: &ListedImage, old: &StoredStamp, fat: bool) -> bool {
    let tolerance = if fat { 2_000_000_000 } else { 0 };
    image.size != old.size
        || image.mtime_ns.abs_diff(old.mtime_ns) > tolerance
        || match (image.sidecar, old.sidecar_size, old.sidecar_mtime_ns) {
            (None, None, None) => false,
            (Some((size, mtime)), Some(old_size), Some(old_mtime)) => {
                size != old_size || mtime.abs_diff(old_mtime) > tolerance
            }
            _ => true,
        }
}

/// Compare a listing with the catalog stamps for that root.
pub fn plan(listing: &Listing, stored: &[StoredStamp], fat: bool, full: bool) -> Plan {
    let mut plan = Plan {
        read: Vec::new(),
        missing: Vec::new(),
        found: Vec::new(),
    };
    let mut absent: HashMap<_, _> = stored
        .iter()
        .map(|old| ((old.folder.as_str(), old.file_name.as_str()), old))
        .collect();
    for image in &listing.images {
        let old = absent.remove(&(image.folder.as_str(), image.file_name.as_str()));
        if full || old.is_none_or(|old| changed(image, old, fat)) {
            plan.read.push(image.clone());
        } else if old.is_some_and(|old| old.missing) {
            plan.found
                .push((image.folder.clone(), image.file_name.clone()));
        }
    }
    let unreadable_files: HashSet<_> = listing
        .unreadable_files
        .iter()
        .map(|(folder, name)| (folder.as_str(), name.as_str()))
        .collect();
    for ((folder, name), old) in absent {
        if !old.missing
            && !unreadable_files.contains(&(folder, name))
            && !listing
                .unreadable_folders
                .iter()
                .any(|root| lies_under(folder, root))
        {
            plan.missing.push((folder.to_owned(), name.to_owned()));
        }
    }
    plan.missing.sort_unstable();
    plan.found.sort_unstable();
    plan
}

/// Whether the volume's file system uses the FAT timestamp tolerance.
pub fn is_fat(volume_key: &str) -> bool {
    volume_key.split_once(':').is_some_and(|(file_system, _)| {
        file_system.eq_ignore_ascii_case("FAT") || file_system.eq_ignore_ascii_case("FAT32")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs::File,
        time::{Duration, SystemTime},
    };

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "rawstride-catalog-scan-{}-{timestamp}",
                std::process::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn write(&self, name: &str, data: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, data).unwrap();
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn lists_only_images_in_catalog_path_order() {
        let dir = TempDir::new();
        let hidden = dir.0.join(if cfg!(windows) {
            "$RECYCLE.BIN"
        } else {
            ".hidden"
        });
        fs::create_dir(&hidden).unwrap();
        fs::write(hidden.join("e.jpg"), b"").unwrap();
        #[cfg(windows)]
        assert!(
            std::process::Command::new("attrib")
                .args(["+h", "+s"])
                .arg(hidden)
                .status()
                .unwrap()
                .success()
        );
        fs::create_dir(dir.0.join("2024")).unwrap();
        for name in [
            "a.ARW",
            "a.xmp",
            "b.jpg",
            "c.dng",
            "c.xmp",
            "notes.txt",
            "b.pwtmp-1a2b.jpg",
            "b.pwbak-1a2b.jpg",
            "2024/d.NEF",
        ] {
            dir.write(name, b"");
        }
        for (root, child) in [("Photos", r"Photos\2024"), ("", "2024")] {
            let listing = list_root(&dir.0, root, &AtomicBool::new(false)).unwrap();
            let images: Vec<_> = listing
                .images
                .iter()
                .map(|image| {
                    (
                        image.folder.as_str(),
                        image.file_name.as_str(),
                        image.sidecar.is_some(),
                    )
                })
                .collect();
            assert_eq!(
                images,
                [
                    (root, "a.ARW", true),
                    (root, "b.jpg", false),
                    (root, "c.dng", false),
                    (child, "d.NEF", false),
                ]
            );
            assert!(listing.unreadable_folders.is_empty());
            assert!(listing.unreadable_files.is_empty());
        }
    }

    #[cfg(any(windows, unix))]
    #[test]
    fn skips_a_link_back_to_the_root() {
        let dir = TempDir::new();
        let image = dir.write("a.jpg", b"");
        let link = dir.0.join("loop");
        #[cfg(windows)]
        {
            let output = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(&dir.0)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stdout)
            );
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&dir.0, &link).unwrap();
            std::os::unix::fs::symlink(&image, dir.0.join("link.jpg")).unwrap();
        }
        let listing = list_root(&dir.0, "", &AtomicBool::new(false)).unwrap();
        assert_eq!(listing.images, [stamp_file(&image, "").unwrap()]);
        assert!(listing.unreadable_folders.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn enters_only_folders_the_listing_can_descend_into() {
        let dir = TempDir::new();
        let plain = dir.0.join("plain");
        let hidden = dir.0.join("hidden");
        let nested = hidden.join("child");
        let junction = plain.join("junction");
        fs::create_dir(&plain).unwrap();
        fs::create_dir_all(&nested).unwrap();
        assert!(
            std::process::Command::new("attrib")
                .arg("+h")
                .arg(&hidden)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&junction)
                .arg(&hidden)
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(enters_folder(&dir.0, &plain));
        assert!(!enters_folder(&dir.0, &hidden));
        assert!(!enters_folder(&dir.0, &nested));
        assert!(!enters_folder(&dir.0, &junction));
        assert!(!enters_folder(&plain, &hidden));
    }

    #[test]
    fn stamps_sidecars_only_for_supported_images() {
        let dir = TempDir::new();
        let raw = dir.write("a.ARW", b"raw");
        let jpeg = dir.write("a.jpg", b"jpeg");
        let modified = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        File::options()
            .write(true)
            .open(&raw)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        let mut expected = ListedImage {
            folder: "Photos".into(),
            file_name: "a.ARW".into(),
            size: 3,
            mtime_ns: 1_700_000_000_000_000_000,
            sidecar: None,
        };
        assert_eq!(stamp_file(&raw, "Photos").unwrap(), expected);
        let sidecar = dir.write("a.xmp", b"sidecar");
        File::options()
            .write(true)
            .open(&sidecar)
            .unwrap()
            .set_modified(modified + Duration::from_secs(2))
            .unwrap();
        expected.sidecar = Some((7, 1_700_000_002_000_000_000));
        assert_eq!(stamp_file(&raw, "Photos").unwrap(), expected);
        assert_eq!(stamp_file(&jpeg, "Photos").unwrap().sidecar, None);
        fs::remove_file(&sidecar).unwrap();
        fs::create_dir(sidecar).unwrap();
        assert_eq!(
            stamp_file(&raw, "Photos").unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn lists_one_folder_with_sidecars_and_without_descendants() {
        let dir = TempDir::new();
        dir.write("a.arw", b"raw");
        dir.write("a.xmp", b"sidecar");
        dir.write("notes.txt", b"notes");
        let child = dir.0.join("Child");
        fs::create_dir(&child).unwrap();
        fs::write(child.join("b.jpg"), b"image").unwrap();

        let stop = AtomicBool::new(false);
        let folder = list_folder(&dir.0, "Photos", &stop).unwrap();
        assert_eq!(folder.images.len(), 1);
        assert_eq!(folder.images[0].file_name, "a.arw");
        assert_eq!(
            folder.images[0].sidecar,
            Some(stamp(&fs::metadata(dir.0.join("a.xmp")).unwrap()).unwrap())
        );
        assert!(folder.unreadable_folders.is_empty());
        assert!(folder.invalid_name_folders.is_empty());
        assert!(folder.unreadable_files.is_empty());

        let root = list_root(&dir.0, "Photos", &stop).unwrap();
        assert_eq!(root.images.len(), 2);
        assert_eq!(folder.images, root.images[..1]);
        assert_eq!(root.images[1].folder, r"Photos\Child");
        assert_eq!(root.images[1].file_name, "b.jpg");
    }

    #[test]
    fn stops_before_listing_the_root() {
        let dir = TempDir::new();
        let result = list_root(&dir.0, "", &AtomicBool::new(true));
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
    }

    fn image(name: &str) -> ListedImage {
        ListedImage {
            folder: "Photos".into(),
            file_name: name.into(),
            size: 10,
            mtime_ns: 100,
            sidecar: Some((20, 200)),
        }
    }

    fn stored(image: &ListedImage) -> StoredStamp {
        StoredStamp {
            folder: image.folder.clone(),
            file_name: image.file_name.clone(),
            size: image.size,
            mtime_ns: image.mtime_ns,
            sidecar_size: image.sidecar.map(|(size, _)| size),
            sidecar_mtime_ns: image.sidecar.map(|(_, mtime)| mtime),
            missing: false,
            unreadable: false,
        }
    }

    fn listing(images: Vec<ListedImage>) -> Listing {
        Listing {
            images,
            unreadable_folders: Vec::new(),
            invalid_name_folders: Vec::new(),
            unreadable_files: Vec::new(),
        }
    }

    fn key(name: &str) -> (String, String) {
        ("Photos".into(), name.into())
    }

    #[test]
    fn plans_new_changed_missing_and_returning_images() {
        type Case = (&'static str, fn(&mut StoredStamp), bool);
        let cases: [Case; 12] = [
            ("found", |old| old.missing = true, false),
            (
                "found-changed",
                |old| {
                    old.missing = true;
                    old.size = 0;
                },
                true,
            ),
            ("mtime", |old| old.mtime_ns -= 1, true),
            (
                "sidecar-appeared",
                |old| {
                    old.sidecar_size = None;
                    old.sidecar_mtime_ns = None;
                },
                true,
            ),
            ("sidecar-gone", |_| {}, true),
            ("sidecar-mtime", |old| old.sidecar_mtime_ns = Some(0), true),
            ("sidecar-partial", |old| old.sidecar_mtime_ns = None, true),
            ("sidecar-size", |old| old.sidecar_size = Some(0), true),
            ("size", |old| old.size = 0, true),
            ("unchanged", |_| {}, false),
            ("unreadable", |old| old.unreadable = true, false),
            (
                "unreadable-changed",
                |old| {
                    old.unreadable = true;
                    old.size = 0;
                },
                true,
            ),
        ];
        let mut previous = Vec::new();
        let mut images = vec![image("00-new")];
        let mut expected_reads = images.clone();
        for (name, change_old, read) in cases {
            let mut listed = image(name);
            let mut old = stored(&listed);
            change_old(&mut old);
            if name == "sidecar-gone" {
                listed.sidecar = None;
            }
            if read {
                expected_reads.push(listed.clone());
            }
            images.push(listed);
            previous.push(old);
        }
        for name in ["z-gone", "a-gone", "still-missing"] {
            let mut old = stored(&image(name));
            old.missing = name == "still-missing";
            previous.push(old);
        }
        let listing = listing(images);
        assert_eq!(plan(&listing, &[], false, false).read, listing.images);
        let incremental = plan(&listing, &previous, false, false);
        assert_eq!(incremental.read, expected_reads);
        assert_eq!(incremental.missing, [key("a-gone"), key("z-gone")]);
        assert_eq!(incremental.found, [key("found")]);
        let full = plan(&listing, &previous, false, true);
        assert_eq!(full.read, listing.images);
        assert_eq!(full.missing, incremental.missing);
        assert!(full.found.is_empty());
    }

    #[test]
    fn plans_reads_for_the_partial_sidecar_stamps_from_schema_five() {
        let jpeg = ListedImage {
            sidecar: None,
            ..image("embedded.jpg")
        };
        let listing = listing(vec![jpeg, image("sidecar.raw")]);
        let previous: Vec<_> = listing
            .images
            .iter()
            .map(|image| StoredStamp {
                sidecar_size: Some(0),
                sidecar_mtime_ns: None,
                ..stored(image)
            })
            .collect();

        assert_eq!(plan(&listing, &previous, false, false).read, listing.images);
    }

    #[test]
    fn allows_two_seconds_for_fat_image_and_sidecar_mtimes() {
        let listing = listing(vec![image("a")]);
        for (fat, difference, should_read) in [
            (true, 2_000_000_000, false),
            (true, -3_000_000_000, true),
            (false, 1, true),
        ] {
            let base = stored(&listing.images[0]);
            let image_time = StoredStamp {
                mtime_ns: 100 + difference,
                ..base.clone()
            };
            let sidecar_time = StoredStamp {
                sidecar_mtime_ns: Some(200 + difference),
                ..base
            };
            for old in [image_time, sidecar_time] {
                assert_eq!(
                    plan(&listing, &[old], fat, false).read,
                    if should_read {
                        listing.images.clone()
                    } else {
                        Vec::new()
                    },
                );
            }
        }
    }

    #[test]
    fn keeps_entries_when_a_folder_read_is_interrupted_by_an_error() {
        let dir = TempDir::new();
        dir.write("a.jpg", b"");
        dir.write("b.jpg", b"");
        let mut entries = fs::read_dir(&dir.0).unwrap();
        let first = entries.next().unwrap();
        let expected = stamp_file(&first.as_ref().unwrap().path(), "Photos").unwrap();
        let entries = [first, Err(io::ErrorKind::PermissionDenied.into())]
            .into_iter()
            .chain(entries);
        let mut listing = listing(Vec::new());
        list_entries(entries, "Photos", &mut listing, Some(&mut Vec::new())).unwrap();
        assert!(listing.images.contains(&expected));
        assert_eq!(listing.unreadable_folders, ["Photos"]);
    }

    #[test]
    fn leaves_unreadable_subtrees_and_individual_files_unmarked() {
        let mut listing = listing(Vec::new());
        listing.unreadable_folders.push(r"Photos\Lost".into());
        listing.unreadable_files.push(key("unreadable"));
        let mut rows = vec![stored(&image("gone")), stored(&image("unreadable"))];
        for folder in [
            r"Photos\Lost",
            r"Photos\Lost\Child",
            r"Photos\Lost-and-found",
        ] {
            rows.push(StoredStamp {
                folder: folder.into(),
                ..stored(&image("gone"))
            });
        }
        assert_eq!(
            plan(&listing, &rows, false, false).missing,
            [
                key("gone"),
                (r"Photos\Lost-and-found".into(), "gone".into()),
            ]
        );
    }

    #[cfg(any(windows, unix))]
    #[test]
    fn a_lossy_folder_name_does_not_hide_a_missing_image_in_a_real_folder() {
        use std::ffi::OsString;

        #[cfg(windows)]
        let invalid = {
            use std::os::windows::ffi::OsStringExt;
            OsString::from_wide(&[b'B'.into(), b'a'.into(), b'd'.into(), 0xD800])
        };
        #[cfg(unix)]
        let invalid = {
            use std::os::unix::ffi::OsStringExt;
            OsString::from_vec(b"Bad\xff".to_vec())
        };
        let valid = "Bad\u{fffd}";
        assert!(invalid.to_str().is_none());
        assert_eq!(invalid.to_string_lossy(), valid);

        let dir = TempDir::new();
        let invalid_path = dir.0.join(invalid);
        let valid_path = dir.0.join(valid);
        fs::create_dir(&invalid_path).unwrap();
        fs::create_dir(&valid_path).unwrap();
        fs::write(invalid_path.join("skipped.jpg"), b"").unwrap();
        let present = valid_path.join("present.jpg");
        fs::write(&present, b"").unwrap();

        let folder = format!("Photos\\{valid}");
        let listing = list_root(&dir.0, "Photos", &AtomicBool::new(false)).unwrap();
        assert_eq!(listing.images, [stamp_file(&present, &folder).unwrap()]);
        assert!(listing.unreadable_folders.is_empty());
        assert_eq!(listing.invalid_name_folders, std::slice::from_ref(&folder));

        let old = StoredStamp {
            folder: folder.clone(),
            ..stored(&image("gone.jpg"))
        };
        assert_eq!(
            plan(&listing, &[old], false, false).missing,
            [(folder, "gone.jpg".into())]
        );
    }

    #[test]
    fn recognises_fat_and_fat32_volume_keys() {
        assert!(is_fat("FAT32:1234-ABCD"));
        assert!(is_fat("fat:1234-ABCD"));
        assert!(!is_fat("exFAT:1234-ABCD"));
        assert!(!is_fat("NTFS:1234-ABCD"));
    }
}
