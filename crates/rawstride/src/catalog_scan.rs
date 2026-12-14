//! Catalog folder listing and change planning (ADR 0030 K3c).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsStr;
use std::fs::{self, DirEntry, Metadata};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rawstride_catalog::{EditorLink, StoredLinks, StoredStamp};
use rawstride_metadata::{sidecar_path, supports_sidecar};

use crate::{
    ExternalProgram,
    catalog_volumes::lies_under,
    editor_files::{
        EditorFiles, FolderNames, FoundName, image_links, pattern_subfolders, read_folder_names,
    },
    is_listed,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub images: Vec<ListedImage>,
    /// Stored folder paths whose contents could not be fully listed.
    pub unreadable_folders: Vec<String>,
    /// Lossy folder paths for reporting names that cannot be stored.
    pub invalid_name_folders: Vec<String>,
    pub unreadable_files: Vec<(String, String)>,
    pub names: BTreeMap<String, FolderNames>,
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
pub fn list_root(
    root_dir: &Path,
    root: &str,
    stop: &AtomicBool,
    names: bool,
) -> io::Result<Listing> {
    list(root_dir, root, stop, true, names)
}

/// List just the given folder with the same image and sidecar rules as a catalog root.
pub fn list_folder(
    dir: &Path,
    folder: &str,
    stop: &AtomicBool,
    names: bool,
) -> io::Result<Listing> {
    list(dir, folder, stop, false, names)
}

fn list(
    dir: &Path,
    folder: &str,
    stop: &AtomicBool,
    recursive: bool,
    names: bool,
) -> io::Result<Listing> {
    let mut listing = Listing {
        images: Vec::new(),
        unreadable_folders: Vec::new(),
        invalid_name_folders: Vec::new(),
        unreadable_files: Vec::new(),
        names: BTreeMap::new(),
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
                names,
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
    names: bool,
) -> io::Result<()> {
    let mut incomplete = None;
    let mut found = Vec::new();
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
            let child = join_stored(folder, &name.to_string_lossy());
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
            if names
                && let Ok(metadata) = entry.metadata()
                && metadata.is_file()
            {
                found.push(FoundName {
                    name: name.to_owned(),
                    modified: metadata.modified().ok(),
                });
            }
            if is_listed(&path) {
                // NTFS directory entries can retain an old stamp after a write through another hard link.
                match stamp_file(&path, folder) {
                    Ok(image) => listing.images.push(image),
                    Err(_) => listing
                        .unreadable_files
                        .push((folder.to_owned(), name.to_owned())),
                }
            }
        }
    }
    if names {
        listing
            .names
            .insert(folder.to_owned(), FolderNames::from_entries(found));
    }
    if let Some(error) = incomplete {
        if pending.is_none() && !names {
            return Err(error);
        }
        listing.unreadable_folders.push(folder.to_owned());
    }
    Ok(())
}

fn join_stored(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}\\{name}")
    }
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

#[derive(Debug, Default)]
#[allow(dead_code)] // Used by the index from T564 (ADR 0030 K8a).
pub struct PatternSubfolders {
    pub names: BTreeMap<String, FolderNames>,
    pub unreadable: Vec<String>,
}

/// Read the extra names a nonrecursive listing needs for editor profiles.
#[allow(dead_code)] // Used by the index from T564 (ADR 0030 K8a).
pub fn read_pattern_subfolders(
    root_dir: &Path,
    dir: &Path,
    folder: &str,
    programs: &[ExternalProgram],
) -> PatternSubfolders {
    let mut result = PatternSubfolders::default();
    if !enters_folder(root_dir, dir) {
        return result;
    }

    for parts in pattern_subfolders(programs) {
        match find_pattern_subfolder(dir, folder, parts) {
            Ok(Some((path, stored))) => match read_folder_names(&path) {
                Ok(names) => {
                    result.names.insert(stored, names);
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(_) => result.unreadable.push(stored),
            },
            Ok(None) => {}
            Err(stored) => result.unreadable.push(stored),
        }
    }
    result.unreadable.sort_unstable();
    result.unreadable.dedup();
    result
}

fn find_pattern_subfolder(
    dir: &Path,
    folder: &str,
    parts: &[String],
) -> Result<Option<(PathBuf, String)>, String> {
    let mut path = dir.to_owned();
    let mut stored = folder.to_owned();
    for part in parts {
        let entries = match fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(stored),
        };
        let key = part.to_lowercase();
        let mut incomplete = false;
        let mut found = None;
        for entry in entries {
            let Ok(entry) = entry else {
                incomplete = true;
                continue;
            };
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name.to_lowercase() != key {
                continue;
            }
            let child = join_stored(&stored, name);
            match entry.metadata() {
                Ok(metadata) if enters_directory(name.as_ref(), &metadata) => {
                    found = Some((entry.path(), child));
                    break;
                }
                Ok(_) => {}
                Err(_) => return Err(child),
            }
        }
        match found {
            Some((dir, folder)) => (path, stored) = (dir, folder),
            None if incomplete => return Err(stored),
            None => return Ok(None),
        }
    }
    Ok(Some((path, stored)))
}

#[derive(Debug, Default)]
#[allow(dead_code)] // Used by the index from T564 (ADR 0030 K8a).
pub struct ListingLinks {
    pub links: BTreeMap<(String, String), Vec<EditorLink>>,
    pub uncertain: HashSet<(String, String)>,
}

/// Follow ADR 0029 §2.3.1: match each image independently, without regard to case,
/// in program order and excluding self-matches. An incomplete listing can hide
/// a match, so an uncertain image keeps its stored links.
#[allow(dead_code)] // Used by the index from T564 (ADR 0030 K8a).
pub fn listing_links(
    listing: &Listing,
    programs: &[ExternalProgram],
    subfolders: &PatternSubfolders,
) -> ListingLinks {
    let mut counted = ListingLinks::default();
    let mut by_lower_path = HashMap::new();
    for (path, names) in listing.names.iter().chain(&subfolders.names) {
        by_lower_path
            .entry(path.to_lowercase())
            .or_insert((path.as_str(), names));
    }
    let paths: Vec<_> = pattern_subfolders(programs)
        .map(|parts| (parts, parts.join("\\").to_lowercase()))
        .collect();
    let unreadable: Vec<_> = listing
        .unreadable_folders
        .iter()
        .map(|path| path.to_lowercase())
        .collect();
    let unreadable_subfolders: Vec<_> = subfolders
        .unreadable
        .iter()
        .map(|path| path.to_lowercase())
        .collect();

    for images in listing.images.chunk_by(|a, b| a.folder == b.folder) {
        let Some(first) = images.first() else {
            continue;
        };
        let folder = &first.folder;
        let lower_folder = folder.to_lowercase();
        let under_unreadable = |path: &str| unreadable.iter().any(|root| lies_under(path, root));
        if under_unreadable(&lower_folder)
            || paths.iter().any(|(_, relative)| {
                let path = join_stored(&lower_folder, relative);
                under_unreadable(&path)
                    || unreadable_subfolders
                        .iter()
                        .any(|root| lies_under(&path, root))
            })
        {
            counted.uncertain.extend(images.iter().map(listed_key));
            continue;
        }

        let mut files =
            EditorFiles::in_folder(listing.names.get(folder).cloned().unwrap_or_default());
        let mut disk_paths = HashMap::new();
        let depth = if folder.is_empty() {
            0
        } else {
            folder.split('\\').count()
        };
        for (parts, relative) in &paths {
            let key = join_stored(&lower_folder, relative);
            if let Some((path, names)) = by_lower_path.get(&key)
                && let Some(suffix) = path.splitn(depth + 1, '\\').nth(depth)
            {
                files = files.with_subfolder(parts, (*names).clone());
                disk_paths.insert(relative.as_str(), suffix);
            }
        }

        for image in images {
            let mut links = image_links(&image.file_name, programs, &files);
            for link in &mut links {
                for path in [&mut link.edit_file, &mut link.export_file]
                    .into_iter()
                    .flatten()
                {
                    if let Some((subfolder, name)) = path.rsplit_once('\\')
                        && let Some(disk_path) = disk_paths.get(subfolder.to_lowercase().as_str())
                    {
                        *path = join_stored(disk_path, name);
                    }
                }
            }
            if !links.is_empty() {
                counted.links.insert(listed_key(image), links);
            }
        }
    }
    counted
}

fn listed_key(image: &ListedImage) -> (String, String) {
    (image.folder.clone(), image.file_name.clone())
}

/// Return changes for listed images with a complete view of their matches.
#[allow(dead_code)] // Used by the index from T564 (ADR 0030 K8a).
pub fn link_changes(
    counted: &ListingLinks,
    listing: &Listing,
    stored: &[StoredLinks],
) -> Vec<(String, String, Vec<EditorLink>)> {
    let previous: HashMap<_, _> = stored
        .iter()
        .map(|row| {
            (
                (row.folder.as_str(), row.file_name.as_str()),
                row.links.as_slice(),
            )
        })
        .collect();
    listing
        .images
        .iter()
        .filter_map(|image| {
            let key = listed_key(image);
            if counted.uncertain.contains(&key) {
                return None;
            }
            let links = counted.links.get(&key).map_or(&[][..], Vec::as_slice);
            let old = previous
                .get(&(key.0.as_str(), key.1.as_str()))
                .copied()
                .unwrap_or_default();
            (links != old).then(|| (key.0, key.1, links.to_vec()))
        })
        .collect()
}

/// Find linked exports whose metadata can be read from this listing.
#[allow(dead_code)] // Used by the index from T564 (ADR 0030 K8a).
pub fn export_targets(counted: &ListingLinks, listing: &Listing) -> HashSet<(String, String)> {
    let listed: HashSet<_> = listing
        .images
        .iter()
        .map(|image| (image.folder.as_str(), image.file_name.as_str()))
        .collect();
    let mut targets = HashSet::new();
    for ((folder, _), links) in &counted.links {
        for export in links.iter().filter_map(|link| link.export_file.as_deref()) {
            let (folder, name) = match export.rsplit_once('\\') {
                Some((subfolder, name)) => (join_stored(folder, subfolder), name),
                None => (folder.clone(), export),
            };
            if listed.contains(&(folder.as_str(), name)) {
                targets.insert((folder, name.to_owned()));
            }
        }
    }
    targets
}

fn stamp(metadata: &Metadata) -> io::Result<(i64, i64)> {
    let size = i64::try_from(metadata.len()).unwrap_or(i64::MAX);
    Ok((size, time_ns(metadata.modified()?)))
}

pub(crate) fn time_ns(time: SystemTime) -> i64 {
    let nanos = match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_nanos() as i128,
        Err(error) => -(error.duration().as_nanos() as i128),
    };
    nanos.clamp(i64::MIN.into(), i64::MAX.into()) as i64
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
pub fn plan(
    listing: &Listing,
    stored: &[StoredStamp],
    fat: bool,
    full: bool,
    reread: &HashSet<(String, String)>,
) -> Plan {
    let mut plan = Plan {
        read: Vec::new(),
        missing: Vec::new(),
        found: Vec::new(),
    };
    let mut absent: HashMap<_, _> = stored
        .iter()
        .map(|old| ((old.folder.as_str(), old.file_name.as_str()), old))
        .collect();
    let reread: HashSet<_> = reread
        .iter()
        .map(|(folder, name)| (folder.as_str(), name.as_str()))
        .collect();
    for image in &listing.images {
        let key = (image.folder.as_str(), image.file_name.as_str());
        let old = absent.remove(&key);
        if full || reread.contains(&key) || old.is_none_or(|old| changed(image, old, fat)) {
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
    use crate::{EditorProfile, NamePattern, dxo_photolab_profile};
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
            let listing = list_root(&dir.0, root, &AtomicBool::new(false), false).unwrap();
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
        let listing = list_root(&dir.0, "", &AtomicBool::new(false), false).unwrap();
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
        let folder = list_folder(&dir.0, "Photos", &stop, false).unwrap();
        assert_eq!(folder.images.len(), 1);
        assert_eq!(folder.images[0].file_name, "a.arw");
        assert_eq!(
            folder.images[0].sidecar,
            Some(stamp(&fs::metadata(dir.0.join("a.xmp")).unwrap()).unwrap())
        );
        assert!(folder.unreadable_folders.is_empty());
        assert!(folder.invalid_name_folders.is_empty());
        assert!(folder.unreadable_files.is_empty());

        let root = list_root(&dir.0, "Photos", &stop, false).unwrap();
        assert_eq!(root.images.len(), 2);
        assert_eq!(folder.images, root.images[..1]);
        assert_eq!(root.images[1].folder, r"Photos\Child");
        assert_eq!(root.images[1].file_name, "b.jpg");
    }

    #[test]
    fn stops_before_listing_the_root() {
        let dir = TempDir::new();
        let result = list_root(&dir.0, "", &AtomicBool::new(true), false);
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
            names: BTreeMap::new(),
        }
    }

    fn key(name: &str) -> (String, String) {
        ("Photos".into(), name.into())
    }

    fn write_at(dir: &TempDir, name: &str, seconds: u64) -> SystemTime {
        let modified = UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds);
        File::options()
            .write(true)
            .open(dir.write(name, b""))
            .unwrap()
            .set_modified(modified)
            .unwrap();
        modified
    }

    fn hidden_folder(dir: &Path) -> &'static str {
        let name = if cfg!(windows) { "Hidden" } else { ".hidden" };
        fs::create_dir(dir.join(name)).unwrap();
        #[cfg(windows)]
        assert!(
            std::process::Command::new("attrib")
                .arg("+h")
                .arg(dir.join(name))
                .status()
                .unwrap()
                .success()
        );
        name
    }

    fn program(name: &str, edit: Option<&str>, export: Option<&str>) -> ExternalProgram {
        ExternalProgram {
            name: name.into(),
            path: PathBuf::new(),
            profile: EditorProfile {
                edit_file: edit.map(|text| NamePattern::parse(text).unwrap()),
                export: export.map(|text| NamePattern::parse(text).unwrap()),
            },
        }
    }

    #[test]
    fn optionally_collects_names_and_mtimes_from_the_listing() {
        let dir = TempDir::new();
        fs::create_dir(dir.0.join("DxO")).unwrap();
        fs::create_dir(dir.0.join("Empty")).unwrap();
        let hidden = hidden_folder(&dir.0);
        dir.write(&format!("{hidden}/hidden.jpg"), b"");
        let files = ["a.ARW", "a.ARW.dop", "a.xmp", "notes.txt"];
        let times: Vec<_> = files
            .iter()
            .enumerate()
            .map(|(index, name)| write_at(&dir, name, 2 * index as u64))
            .collect();
        let export_time = write_at(&dir, "DxO/a_DxO.jpg", 10);
        let stop = AtomicBool::new(false);
        for folder in ["Photos", ""] {
            let with = list_root(&dir.0, folder, &stop, true).unwrap();
            let without = list_root(&dir.0, folder, &stop, false).unwrap();
            assert!(without.names.is_empty());
            assert_eq!(with.images, without.images);
            assert_eq!(with.names.len(), 3);
            let names = &with.names[folder];
            assert_eq!(names.len(), files.len());
            for (file, modified) in files.into_iter().zip(&times) {
                assert_eq!(
                    names.find(file),
                    Some(&FoundName {
                        name: file.into(),
                        modified: Some(*modified)
                    })
                );
            }
            let child = if folder.is_empty() {
                "DxO"
            } else {
                r"Photos\DxO"
            };
            assert_eq!(with.names[child].len(), 1);
            assert_eq!(
                with.names[child].find("a_DxO.jpg").unwrap().modified,
                Some(export_time)
            );
            let empty = if folder.is_empty() {
                "Empty"
            } else {
                r"Photos\Empty"
            };
            assert!(with.names[empty].is_empty());
            let flat = list_folder(&dir.0, folder, &stop, true).unwrap();
            assert_eq!(
                flat.names,
                BTreeMap::from([(folder.to_owned(), names.clone())])
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn listings_stamp_current_image_metadata_after_a_write_through_a_hard_link() {
        let dir = TempDir::new();
        let listed = dir.0.join("Listed");
        let elsewhere = dir.0.join("Elsewhere");
        fs::create_dir(&listed).unwrap();
        fs::create_dir(&elsewhere).unwrap();
        write_at(&dir, "Listed/a.jpg", 0);
        let image = listed.join("a.jpg");
        let alias = elsewhere.join("alias.jpg");
        fs::hard_link(&image, &alias).unwrap();
        let modified = UNIX_EPOCH + Duration::from_secs(1_700_000_004);
        let new_bytes = b"new image contents";
        fs::write(&alias, new_bytes).unwrap();
        File::options()
            .write(true)
            .open(&alias)
            .unwrap()
            .set_modified(modified)
            .unwrap();

        // List with names first, before anything opens the image through its listed path.
        let stop = AtomicBool::new(false);
        let with_names = list_root(&listed, "Listed", &stop, true).unwrap();
        let without_names = list_root(&listed, "Listed", &stop, false).unwrap();
        let expected = stamp_file(&image, "Listed").unwrap();
        assert_eq!(expected.size, new_bytes.len() as i64);
        assert_eq!(expected.mtime_ns, time_ns(modified));
        let expected = [expected];
        assert_eq!(with_names.images, expected);
        assert_eq!(without_names.images, expected);
    }

    #[test]
    fn pattern_subfolders_use_disk_spelling_and_skip_missing_and_hidden_folders() {
        let root = TempDir::new();
        fs::create_dir_all(root.0.join("Photos/Exports/Nested")).unwrap();
        let dir = root.0.join("Photos");
        let hidden = hidden_folder(&dir);
        root.write(&format!("Photos/{hidden}/a.jpg"), b"");
        root.write("Photos/Exports/a.jpg", b"");
        root.write("Photos/Exports/Nested/a.jpg", b"");
        let programs = [
            program("Export", None, Some(r"exports\{base}.jpg")),
            program("Nested", None, Some(r"exports\NESTED\{base}.jpg")),
            program("Missing", None, Some(r"missing\{base}.jpg")),
            program("Hidden", None, Some(&format!(r"{hidden}\{{base}}.jpg"))),
        ];
        let found = read_pattern_subfolders(&root.0, &dir, "Photos", &programs);
        assert!(found.unreadable.is_empty());
        assert_eq!(
            found.names.keys().map(String::as_str).collect::<Vec<_>>(),
            [r"Photos\Exports", r"Photos\Exports\Nested"]
        );
        assert!(
            found
                .names
                .values()
                .all(|names| names.find("a.jpg").is_some())
        );
    }

    #[test]
    fn counts_links_with_disk_paths_and_marks_incomplete_listings_uncertain() {
        let dir = TempDir::new();
        fs::create_dir(dir.0.join("Exports")).unwrap();
        fs::create_dir_all(dir.0.join("Edits/Nested")).unwrap();
        dir.write("IMG_1.ARW", b"");
        dir.write("IMG_1.JPG", b"");
        for (name, seconds) in [
            ("IMG_1.arw.DOP", 2),
            ("IMG_1_DxO.jpg", 4),
            ("Exports/IMG_1.JPG", 6),
            ("Edits/Nested/Img_1.ARW.ed", 8),
        ] {
            write_at(&dir, name, seconds);
        }
        let programs = [
            ExternalProgram {
                name: "DxO PhotoLab".into(),
                path: PathBuf::new(),
                profile: dxo_photolab_profile(),
            },
            program("No profile", None, None),
            program(
                "Exports",
                Some(r"EDITS\nested\{file}.ed"),
                Some(r"exports\{base}.jpg"),
            ),
            program("Self", None, Some("{base}.arw")),
        ];
        // The self rule is an adjacent match for IMG_1.JPG, but never for IMG_1.ARW.
        let ns = |seconds: i64| Some((1_700_000_000 + seconds) * 1_000_000_000);
        let raw_links = vec![
            EditorLink {
                position: 0,
                program: "DxO PhotoLab".into(),
                edit_file: Some("IMG_1.arw.DOP".into()),
                edit_mtime_ns: ns(2),
                export_file: Some("IMG_1_DxO.jpg".into()),
                export_mtime_ns: ns(4),
            },
            EditorLink {
                position: 2,
                program: "Exports".into(),
                edit_file: Some(r"Edits\Nested\Img_1.ARW.ed".into()),
                edit_mtime_ns: ns(8),
                export_file: Some(r"Exports\IMG_1.JPG".into()),
                export_mtime_ns: ns(6),
            },
        ];
        let stop = AtomicBool::new(false);
        let empty = PatternSubfolders::default();
        for folder in ["Photos", ""] {
            let listing = list_root(&dir.0, folder, &stop, true).unwrap();
            let counted = listing_links(&listing, &programs, &empty);
            assert!(counted.uncertain.is_empty());
            assert_eq!(
                counted.links[&(folder.into(), "IMG_1.ARW".into())],
                raw_links
            );
            let jpeg = &counted.links[&(folder.into(), "IMG_1.JPG".into())];
            assert_eq!(jpeg[0].export_file, raw_links[0].export_file);
            assert!(jpeg[0].edit_file.is_none());
            assert_eq!(jpeg[1].export_file, raw_links[1].export_file);
            assert!(jpeg[1].edit_file.is_none());
            assert_eq!(jpeg[2].export_file.as_deref(), Some("IMG_1.ARW"));
        }

        let mut flat = list_folder(&dir.0, "Photos", &stop, true).unwrap();
        let mut subfolders = read_pattern_subfolders(&dir.0, &dir.0, "Photos", &programs);
        assert_eq!(
            listing_links(&flat, &programs, &subfolders).links[&key("IMG_1.ARW")],
            raw_links
        );
        let expected = flat.images.iter().map(listed_key).collect();
        subfolders.unreadable.push(r"PHOTOS\EXPORTS".into());
        assert_eq!(
            listing_links(&flat, &programs, &subfolders).uncertain,
            expected
        );
        flat.unreadable_folders.push(r"Photos\Edits".into());
        assert_eq!(listing_links(&flat, &programs, &empty).uncertain, expected);
        flat.unreadable_folders = vec!["Photos".into()];
        assert_eq!(listing_links(&flat, &programs, &empty).uncertain, expected);
    }

    #[test]
    fn link_changes_include_only_differences_in_certain_listed_images() {
        let edit = EditorLink {
            position: 0,
            program: "Editor".into(),
            edit_file: Some("edit.dop".into()),
            edit_mtime_ns: Some(1),
            export_file: None,
            export_mtime_ns: None,
        };
        let mut changed_edit = edit.clone();
        changed_edit.edit_mtime_ns = Some(2);
        let mut with_export = edit.clone();
        with_export.export_file = Some("export.jpg".into());
        with_export.export_mtime_ns = Some(3);
        let listing = listing(
            [
                "same",
                "time",
                "new",
                "lost",
                "remove",
                "uncertain",
                "empty",
            ]
            .into_iter()
            .map(image)
            .collect(),
        );
        let stored: Vec<_> = [
            ("same", &edit),
            ("time", &edit),
            ("new", &edit),
            ("lost", &with_export),
            ("remove", &edit),
            ("uncertain", &edit),
            ("absent", &edit),
        ]
        .into_iter()
        .map(|(name, link)| {
            let (folder, file_name) = key(name);
            StoredLinks {
                folder,
                file_name,
                links: vec![link.clone()],
            }
        })
        .collect();
        let counted = ListingLinks {
            links: BTreeMap::from([
                (key("same"), vec![edit.clone()]),
                (key("time"), vec![changed_edit.clone()]),
                (key("new"), vec![with_export.clone()]),
                (key("lost"), vec![edit.clone()]),
            ]),
            uncertain: HashSet::from([key("uncertain")]),
        };
        let expected = [
            ("time", vec![changed_edit]),
            ("new", vec![with_export]),
            ("lost", vec![edit]),
            ("remove", vec![]),
        ]
        .map(|(name, links)| {
            let (folder, name) = key(name);
            (folder, name, links)
        });
        assert_eq!(link_changes(&counted, &listing, &stored), expected);
    }

    #[test]
    fn export_targets_include_only_exports_in_the_image_listing() {
        let dir = TempDir::new();
        fs::create_dir(dir.0.join("Exports")).unwrap();
        for name in ["a.ARW", "a_out.jpg", "a_out.png", "Exports/a.JPG"] {
            dir.write(name, b"");
        }
        let programs = [
            program("Here", None, Some("{base}_out.jpg")),
            program("Subfolder", None, Some(r"exports\{base}.jpg")),
            program("PNG", None, Some("{base}_out.png")),
        ];
        let stop = AtomicBool::new(false);
        let root = list_root(&dir.0, "Photos", &stop, true).unwrap();
        let counted = listing_links(&root, &programs, &PatternSubfolders::default());
        assert_eq!(
            counted.links[&key("a.ARW")][2].export_file.as_deref(),
            Some("a_out.png")
        );
        assert_eq!(
            export_targets(&counted, &root),
            HashSet::from([key("a_out.jpg"), (r"Photos\Exports".into(), "a.JPG".into())])
        );
        let flat = list_folder(&dir.0, "Photos", &stop, true).unwrap();
        let subfolders = read_pattern_subfolders(&dir.0, &dir.0, "Photos", &programs);
        let counted = listing_links(&flat, &programs, &subfolders);
        assert_eq!(
            counted.links[&key("a.ARW")][1].export_file.as_deref(),
            Some(r"Exports\a.JPG")
        );
        assert_eq!(
            export_targets(&counted, &flat),
            HashSet::from([key("a_out.jpg")])
        );
    }

    #[test]
    fn rereads_unchanged_and_missing_images_requested_for_metadata() {
        let listing = listing(vec![image("missing"), image("other"), image("unchanged")]);
        let mut previous: Vec<_> = listing.images.iter().map(stored).collect();
        previous[0].missing = true;
        let ordinary = plan(&listing, &previous, false, false, &HashSet::new());
        assert!(ordinary.read.is_empty());
        assert_eq!(ordinary.found, [key("missing")]);
        let reread = plan(
            &listing,
            &previous,
            false,
            false,
            &HashSet::from([key("unchanged"), key("missing")]),
        );
        assert_eq!(reread.read, [image("missing"), image("unchanged")]);
        assert!(reread.found.is_empty());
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
        assert_eq!(
            plan(&listing, &[], false, false, &HashSet::new()).read,
            listing.images
        );
        let incremental = plan(&listing, &previous, false, false, &HashSet::new());
        assert_eq!(incremental.read, expected_reads);
        assert_eq!(incremental.missing, [key("a-gone"), key("z-gone")]);
        assert_eq!(incremental.found, [key("found")]);
        let full = plan(&listing, &previous, false, true, &HashSet::new());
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

        assert_eq!(
            plan(&listing, &previous, false, false, &HashSet::new()).read,
            listing.images
        );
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
                    plan(&listing, &[old], fat, false, &HashSet::new()).read,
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
        list_entries(
            entries,
            "Photos",
            &mut listing,
            Some(&mut Vec::new()),
            false,
        )
        .unwrap();
        assert!(listing.images.contains(&expected));
        assert_eq!(listing.unreadable_folders, ["Photos"]);
    }

    #[test]
    fn keeps_names_after_an_entry_error_in_a_nonrecursive_listing_when_requested() {
        let dir = TempDir::new();
        dir.write("a.jpg", b"");
        dir.write("a.jpg.dop", b"");
        for names in [true, false] {
            let entries = fs::read_dir(&dir.0)
                .unwrap()
                .chain([Err(io::ErrorKind::PermissionDenied.into())]);
            let mut listing = listing(Vec::new());
            let result = list_entries(entries, "Photos", &mut listing, None, names);
            if names {
                result.unwrap();
                assert_eq!(listing.unreadable_folders, ["Photos"]);
                let names = &listing.names["Photos"];
                assert_eq!(names.len(), 2);
                assert!(names.find("a.jpg").is_some());
                assert!(names.find("a.jpg.dop").is_some());
            } else {
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
                assert!(listing.unreadable_folders.is_empty());
                assert!(listing.names.is_empty());
            }
        }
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
            plan(&listing, &rows, false, false, &HashSet::new()).missing,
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
        let listing = list_root(&dir.0, "Photos", &AtomicBool::new(false), false).unwrap();
        assert_eq!(listing.images, [stamp_file(&present, &folder).unwrap()]);
        assert!(listing.unreadable_folders.is_empty());
        assert_eq!(listing.invalid_name_folders, std::slice::from_ref(&folder));

        let old = StoredStamp {
            folder: folder.clone(),
            ..stored(&image("gone.jpg"))
        };
        assert_eq!(
            plan(&listing, &[old], false, false, &HashSet::new()).missing,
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
