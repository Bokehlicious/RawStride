//! Catalog volume identity, folder nesting and reachability (ADR 0030 K2).

use std::path::{Path, PathBuf};

use crate::library::Drive;

/// A volume's file system and serial number, independent of its drive letter.
pub fn volume_key(file_system: &str, serial: u32) -> Option<String> {
    let file_system = file_system.trim();
    if serial == 0 || file_system.is_empty() {
        return None;
    }
    let high = serial >> 16;
    let low = serial & 0xFFFF;
    Some(format!(
        "{}:{high:04X}-{low:04X}",
        file_system.to_ascii_uppercase()
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPlace {
    pub volume_key: String,
    pub label: Option<String>,
    pub letter: char,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceRefusal {
    Network,
    NoKey,
    NoLetter,
    Unreadable(String),
}

/// Find the volume key and the path within that volume for a selected catalog folder.
#[cfg(windows)]
pub fn catalog_place(folder: &Path) -> Result<CatalogPlace, PlaceRefusal> {
    use std::io;

    use windows_sys::Win32::Storage::FileSystem::{
        GetDriveTypeW, GetVolumeInformationW, GetVolumePathNameW,
    };

    use crate::library::DriveKind;

    const VOLUME_TEXT_LENGTH: u32 = 261; // MAX_PATH + 1

    let folder_text = folder
        .to_str()
        .ok_or_else(|| PlaceRefusal::Unreadable("path is not valid UTF-8".into()))?;
    let folder_text = folder_text.replace('/', "\\");
    // This also refuses verbatim paths (\\?\C:\...). The folder dialog does not return them.
    if folder_text.starts_with("\\\\") {
        return Err(PlaceRefusal::Network);
    }
    if !Path::new(&folder_text).is_absolute() || folder_text.contains('\0') {
        return Err(PlaceRefusal::Unreadable("invalid absolute path".into()));
    }

    let folder_w: Vec<u16> = folder_text
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // Allow room for the root's trailing backslash, as in recycle.rs.
    let capacity = folder_w
        .len()
        .saturating_add(2)
        .max(VOLUME_TEXT_LENGTH as usize);
    let capacity_u32 =
        u32::try_from(capacity).map_err(|_| PlaceRefusal::Unreadable("path too long".into()))?;
    let mut root = vec![0u16; capacity];
    // SAFETY: folder_w is NUL-terminated and root is writable for capacity_u32 UTF-16 units.
    let found = unsafe { GetVolumePathNameW(folder_w.as_ptr(), root.as_mut_ptr(), capacity_u32) };
    if found == 0 {
        return Err(PlaceRefusal::Unreadable(
            io::Error::last_os_error().to_string(),
        ));
    }
    let root_text = volume_text(&root);
    let [letter, b':', b'\\'] = root_text.as_bytes() else {
        return Err(PlaceRefusal::NoLetter);
    };
    if !letter.is_ascii_alphabetic() {
        return Err(PlaceRefusal::NoLetter);
    }
    // SAFETY: the three-character root in the buffer is followed by a NUL and lives for the call.
    let drive_type = unsafe { GetDriveTypeW(root.as_ptr()) };
    if DriveKind::from_drive_type(drive_type) == DriveKind::Network {
        return Err(PlaceRefusal::Network);
    }

    let mut label = [0u16; VOLUME_TEXT_LENGTH as usize];
    let mut file_system = [0u16; VOLUME_TEXT_LENGTH as usize];
    let mut serial = 0;
    // SAFETY: root is NUL-terminated, both buffers hold VOLUME_TEXT_LENGTH units, and serial is
    // writable. The unused outputs may be null.
    let read = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            label.as_mut_ptr(),
            VOLUME_TEXT_LENGTH,
            &mut serial,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            file_system.as_mut_ptr(),
            VOLUME_TEXT_LENGTH,
        )
    };
    if read == 0 {
        return Err(PlaceRefusal::Unreadable(
            io::Error::last_os_error().to_string(),
        ));
    }
    let volume_key = volume_key(&volume_text(&file_system), serial).ok_or(PlaceRefusal::NoKey)?;
    let path = relative_path(&root_text, &folder_text)
        .ok_or_else(|| PlaceRefusal::Unreadable("invalid path within the volume".into()))?;
    let metadata = std::fs::metadata(&folder_text)
        .map_err(|error| PlaceRefusal::Unreadable(error.to_string()))?;
    if !metadata.is_dir() {
        return Err(PlaceRefusal::Unreadable("path is not a directory".into()));
    }

    let path = disk_spelling(&root_text, &path)?;
    let label = volume_text(&label);
    Ok(CatalogPlace {
        volume_key,
        label: (!label.is_empty()).then_some(label),
        letter: char::from(*letter),
        path,
    })
}

#[cfg(windows)]
pub(crate) fn disk_spelling(root: &str, path: &str) -> Result<String, PlaceRefusal> {
    use std::io;

    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{FindClose, FindFirstFileW, WIN32_FIND_DATAW};

    if path.contains(['*', '?']) {
        return Err(PlaceRefusal::Unreadable(
            "path holds a wildcard character".into(),
        ));
    }

    let mut spelling = String::new();
    for component in path.split_terminator('\\') {
        if !spelling.is_empty() {
            spelling.push('\\');
        }
        // The root is absolute and ends with a backslash. relative_path removed empty components
        // and rejected dot and parent components, so the verbatim prefix can support long paths.
        let lookup: Vec<u16> = format!(r"\\?\{root}{spelling}{component}")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut data = WIN32_FIND_DATAW::default();
        // SAFETY: lookup is NUL-terminated and data is writable for the duration of the call.
        let handle = unsafe { FindFirstFileW(lookup.as_ptr(), &mut data) };
        if handle == INVALID_HANDLE_VALUE {
            return Err(PlaceRefusal::Unreadable(
                io::Error::last_os_error().to_string(),
            ));
        }
        // SAFETY: handle is a valid search handle returned by FindFirstFileW and is closed once.
        if unsafe { FindClose(handle) } == 0 {
            return Err(PlaceRefusal::Unreadable(
                io::Error::last_os_error().to_string(),
            ));
        }
        spelling.push_str(&volume_text(&data.cFileName));
    }
    Ok(spelling)
}

#[cfg(windows)]
fn volume_text(buffer: &[u16]) -> String {
    String::from_utf16_lossy(buffer.split(|&unit| unit == 0).next().unwrap_or_default())
}

#[cfg(not(windows))]
pub fn catalog_place(_folder: &Path) -> Result<CatalogPlace, PlaceRefusal> {
    Err(PlaceRefusal::Unreadable("not supported".into()))
}

/// Remove the volume root and empty components, preserving each folder name's spelling.
/// Reject paths with dot or parent components.
pub fn relative_path(volume_root: &str, folder: &str) -> Option<String> {
    let folder = folder.replace('/', "\\");
    let (prefix, path) = folder.split_at_checked(volume_root.len())?;
    if !prefix.eq_ignore_ascii_case(volume_root) {
        return None;
    }
    let components: Vec<_> = path
        .split('\\')
        .filter(|component| !component.is_empty())
        .collect();
    if components
        .iter()
        .any(|&component| matches!(component, "." | ".."))
    {
        return None;
    }
    Some(components.join("\\"))
}

/// Whether a stored path equals or descends from a stored root on the same volume.
/// The comparison is exact because stored paths use the disk's spelling (ADR 0030 §5.2).
pub fn lies_under(path: &str, root: &str) -> bool {
    root.is_empty()
        || path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('\\'))
}

/// Rebase a stored path from one folder to another on the same volume.
pub fn moved_path(path: &str, from: &str, to: &str) -> Option<String> {
    let rest = if path == from {
        ""
    } else if from.is_empty() {
        path
    } else {
        path.strip_prefix(from)?.strip_prefix('\\')?
    };
    Some(match (to.is_empty(), rest.is_empty()) {
        (true, _) => rest.to_owned(),
        (_, true) => to.to_owned(),
        _ => format!("{to}\\{rest}"),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nesting {
    Same,
    Inside(String),
    Above(Vec<String>),
    Separate,
}

/// Compare a proposed (volume key, path) with the existing catalog folders.
/// Path comparisons are exact because stored paths use the disk's spelling (ADR 0030 §5.2).
pub fn nesting(existing: &[(String, String)], new: &(String, String)) -> Nesting {
    if existing.contains(new) {
        return Nesting::Same;
    }
    let (new_key, new_path) = new;
    let same_volume = existing.iter().filter(|(key, _)| key == new_key);
    if let Some((_, root)) = same_volume
        .clone()
        .find(|(_, root)| lies_under(new_path, root))
    {
        return Nesting::Inside(root.clone());
    }
    let covered: Vec<_> = same_volume
        .filter(|(_, path)| lies_under(path, new_path))
        .map(|(_, path)| path.clone())
        .collect();
    if covered.is_empty() {
        Nesting::Separate
    } else {
        Nesting::Above(covered)
    }
}

pub fn folder_on_letter(letter: char, path: &str) -> PathBuf {
    let root = PathBuf::from(format!("{letter}:\\"));
    if path.is_empty() {
        root
    } else {
        root.join(path)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootState {
    Connected(char),
    NotConnected,
    Conflict(Vec<char>),
    NotFound(char),
}

/// Resolve the drive letter only when a single connected drive has the catalog's key.
pub fn root_state(
    volume_key: &str,
    path: &str,
    drives: &[Drive],
    exists: impl Fn(&Path) -> bool,
) -> RootState {
    let letters: Vec<_> = drives
        .iter()
        .filter(|drive| drive.volume_key.as_deref() == Some(volume_key))
        .map(|drive| drive.letter)
        .collect();
    match letters.as_slice() {
        [] => RootState::NotConnected,
        [letter] if exists(&folder_on_letter(*letter, path)) => RootState::Connected(*letter),
        [letter] => RootState::NotFound(*letter),
        _ => RootState::Conflict(letters),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::DriveKind;

    #[test]
    fn volume_key_uses_file_system_and_two_serial_words() {
        assert_eq!(
            volume_key("NTFS", 0x1234_ABCD).as_deref(),
            Some("NTFS:1234-ABCD")
        );
        assert_eq!(
            volume_key("exFAT", 0xBEEF).as_deref(),
            Some("EXFAT:0000-BEEF")
        );
        assert_eq!(
            volume_key(" ntfs ", 0x1234_ABCD).as_deref(),
            Some("NTFS:1234-ABCD")
        );
        assert_eq!(volume_key("NTFS", 0), None);
        assert_eq!(volume_key("", 1), None);
        assert_eq!(volume_key(" \t", 1), None);
    }

    #[test]
    fn relative_path_removes_the_root_and_rejects_dot_components() {
        assert_eq!(
            relative_path("E:\\", "E:\\Foto\\2024").as_deref(),
            Some("Foto\\2024")
        );
        assert_eq!(relative_path("E:\\", "e:/Foto/").as_deref(), Some("Foto"));
        assert_eq!(relative_path("E:\\", "E:\\").as_deref(), Some(""));
        assert_eq!(relative_path("E:\\", "F:\\Foto"), None);
        assert_eq!(relative_path("E:\\", "E:\\Foto\\..\\x"), None);
        assert_eq!(relative_path("E:\\", "E:\\Foto\\.\\x"), None);
    }

    #[test]
    fn relative_path_drops_empty_components() {
        assert_eq!(
            relative_path(r"E:\", r"E:\Foto\\2024").as_deref(),
            Some(r"Foto\2024")
        );
        assert_eq!(relative_path(r"E:\", r"E:\\Foto").as_deref(), Some("Foto"));
        assert_eq!(
            relative_path(r"E:\", "e:/Foto//2024/").as_deref(),
            Some(r"Foto\2024")
        );
        assert_eq!(relative_path(r"E:\", r"E:\Foto\\..\x"), None);
    }

    #[test]
    fn descendant_matching_is_case_sensitive_and_respects_component_boundaries() {
        assert!(lies_under("Foto\\2024", "Foto"));
        assert!(lies_under("Foto", "Foto"));
        assert!(!lies_under("Foto2", "Foto"));
        assert!(!lies_under("foto\\2024", "Foto"));
        assert!(lies_under("Foto", ""));
        assert!(lies_under("", ""));
    }

    #[test]
    fn moved_paths_replace_only_the_exact_folder_prefix() {
        for (path, from, to, expected) in [
            ("Photos", "Photos", "New", Some("New")),
            (r"Photos\Day", "Photos", "New", Some(r"New\Day")),
            ("Photos2", "Photos", "New", None),
            (r"Photos\Day", "Photos", "", Some("Day")),
            ("Photos", "Photos", "", Some("")),
            (r"Photos\Day", "", "New", Some(r"New\Photos\Day")),
            ("", "", "New", Some("New")),
            (
                r"Fåglar\Day",
                "Fåglar",
                "Någonstans",
                Some(r"Någonstans\Day"),
            ),
            (r"photos\Day", "Photos", "New", None),
        ] {
            assert_eq!(moved_path(path, from, to).as_deref(), expected, "{path}");
        }
    }

    #[test]
    fn nesting_uses_only_the_same_volume_and_preserves_input_order() {
        let pair = |key: &str, path: &str| (key.to_owned(), path.to_owned());
        let existing = [
            pair("disk", "Foto\\2025"),
            pair("other", "Foto\\2023"),
            pair("disk", "Foto\\2024"),
            pair("disk", "Foto\\2024\\Trip"),
        ];
        assert_eq!(
            nesting(&existing, &pair("disk", "Foto\\2024\\Trip")),
            Nesting::Same
        );
        assert_eq!(
            nesting(&existing, &pair("disk", "Foto\\2024\\Trip\\Day")),
            Nesting::Inside("Foto\\2024".into())
        );
        assert_eq!(
            nesting(&existing, &pair("disk", "Foto")),
            Nesting::Above(vec![
                "Foto\\2025".into(),
                "Foto\\2024".into(),
                "Foto\\2024\\Trip".into()
            ])
        );
        assert_eq!(
            nesting(&existing, &pair("disk", "Foto\\2023")),
            Nesting::Separate
        );
        assert_eq!(
            nesting(&existing, &pair("disk", "Foto2")),
            Nesting::Separate
        );
    }

    #[test]
    fn folder_on_letter_handles_the_root_and_a_subfolder() {
        assert_eq!(folder_on_letter('E', ""), Path::new("E:\\"));
        assert_eq!(
            folder_on_letter('E', "Foto\\2024"),
            Path::new("E:\\").join("Foto\\2024")
        );
    }

    #[test]
    fn root_state_only_checks_the_folder_when_the_key_is_unique() {
        let mut first = Drive::new('F', DriveKind::Fixed, None);
        let mut second = Drive::new('E', DriveKind::Removable, None);
        let no_check = |_: &Path| panic!("should not check for a folder");
        assert_eq!(
            root_state("key", "Foto", std::slice::from_ref(&first), no_check),
            RootState::NotConnected
        );

        first.volume_key = Some("key".into());
        let drives = [first.clone(), second.clone()];
        assert_eq!(
            root_state("key", "Foto", &drives, |path| path
                == folder_on_letter('F', "Foto")),
            RootState::Connected('F')
        );
        assert_eq!(
            root_state("key", "Foto", &drives, |_| false),
            RootState::NotFound('F')
        );

        second.volume_key = Some("key".into());
        assert_eq!(
            root_state("key", "Foto", &[first, second], no_check),
            RootState::Conflict(vec!['F', 'E'])
        );
    }

    #[cfg(windows)]
    #[test]
    fn catalog_place_refuses_network_verbatim_and_invalid_paths() {
        use std::{ffi::OsString, os::windows::ffi::OsStringExt};

        for folder in [r"\\example\share\Foto", r"\\?\C:\Foto"] {
            assert_eq!(catalog_place(Path::new(folder)), Err(PlaceRefusal::Network));
        }
        assert!(matches!(
            catalog_place(Path::new(r"Foto\2024")),
            Err(PlaceRefusal::Unreadable(_))
        ));
        let invalid = OsString::from_wide(&[67, 58, 92, 0xD800]);
        assert!(matches!(
            catalog_place(Path::new(&invalid)),
            Err(PlaceRefusal::Unreadable(_))
        ));
    }

    #[cfg(windows)]
    #[test]
    fn catalog_place_reads_the_system_volume() {
        use crate::library::{read_drives, suppress_no_disk_dialogs};

        let system_root = match std::env::var("SystemRoot") {
            Ok(path) => path,
            Err(std::env::VarError::NotPresent) => {
                eprintln!("Skipped: SystemRoot is unset");
                return;
            }
            Err(error) => panic!("Could not read SystemRoot: {error}"),
        };
        let place = catalog_place(Path::new(&system_root)).expect("system volume");
        let (file_system, serial) = place
            .volume_key
            .split_once(':')
            .expect("file system and serial");
        let (high, low) = serial.split_once('-').expect("serial words");
        let high = u16::from_str_radix(high, 16).expect("high word");
        let low = u16::from_str_radix(low, 16).expect("low word");
        let serial = (u32::from(high) << 16) | u32::from(low);
        assert_eq!(
            volume_key(file_system, serial).as_deref(),
            Some(place.volume_key.as_str())
        );
        assert_eq!(Some(place.letter), system_root.chars().next());
        assert!(place.path.eq_ignore_ascii_case(&system_root[3..]));

        suppress_no_disk_dialogs();
        let drive = read_drives()
            .into_iter()
            .find(|drive| drive.letter == place.letter)
            .expect("system drive in the drive list");
        assert_eq!(drive.volume_key.as_deref(), Some(place.volume_key.as_str()));
        assert_eq!(drive.label, place.label);
    }

    #[cfg(windows)]
    #[test]
    fn catalog_place_uses_the_disks_folder_spelling() {
        use std::{fs, time::SystemTime};

        struct TempDir(PathBuf);

        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "rawstride-catalog-spelling-{}-{timestamp}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        let directory = TempDir(path);
        let real_path = directory.0.join(r"Photos\Åland 2024");
        fs::create_dir_all(&real_path).unwrap();

        let real = catalog_place(&real_path).unwrap();
        let lower = catalog_place(&directory.0.join(r"photos\åLAND 2024")).unwrap();
        let doubled = catalog_place(&directory.0.join(r"PHOTOS\\Åland 2024")).unwrap();
        assert_eq!(real, lower);
        assert_eq!(real, doubled);
        assert!(real.path.ends_with(r"\Photos\Åland 2024"));

        let parent = catalog_place(&directory.0.join("Photos")).unwrap();
        assert_eq!(
            nesting(
                &[(parent.volume_key, parent.path.clone())],
                &(lower.volume_key, lower.path)
            ),
            Nesting::Inside(parent.path)
        );
    }

    #[cfg(windows)]
    #[test]
    fn disk_spelling_refuses_wildcards_and_accepts_the_volume_root() {
        let system_root = match std::env::var("SystemRoot") {
            Ok(path) => path,
            Err(std::env::VarError::NotPresent) => {
                eprintln!("Skipped: SystemRoot is unset");
                return;
            }
            Err(error) => panic!("Could not read SystemRoot: {error}"),
        };
        let root = system_root.get(..3).expect("system drive root");
        assert_eq!(
            disk_spelling(root, "Pho*os"),
            Err(PlaceRefusal::Unreadable(
                "path holds a wildcard character".into()
            ))
        );
        assert_eq!(disk_spelling(root, ""), Ok(String::new()));
    }

    #[cfg(windows)]
    #[test]
    fn catalog_place_refuses_missing_subfolders_and_files_on_a_mounted_drive() {
        use std::{fs, time::SystemTime};

        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "rawstride-catalog-place-{}-{timestamp}",
            std::process::id()
        ));
        fs::create_dir(&directory).unwrap();
        let file = directory.join("file.txt");
        fs::write(&file, b"regular file").unwrap();

        let existing = catalog_place(&directory);
        let missing = catalog_place(&directory.join("missing"));
        let regular_file = catalog_place(&file);

        fs::remove_file(&file).unwrap();
        fs::remove_dir(&directory).unwrap();
        assert!(existing.is_ok(), "{existing:?}");
        assert!(
            matches!(missing, Err(PlaceRefusal::Unreadable(_))),
            "{missing:?}"
        );
        assert!(
            matches!(regular_file, Err(PlaceRefusal::Unreadable(_))),
            "{regular_file:?}"
        );
    }

    #[cfg(windows)]
    #[test]
    fn catalog_place_refuses_a_folder_on_an_unused_letter() {
        use crate::library::{read_drives, suppress_no_disk_dialogs};

        suppress_no_disk_dialogs();
        let drives = read_drives();
        let Some(letter) =
            ('A'..='Z').find(|letter| drives.iter().all(|drive| drive.letter != *letter))
        else {
            eprintln!("Skipped: no free drive letter");
            return;
        };
        let folder = folder_on_letter(letter, "RawStride-missing-folder");
        assert!(matches!(
            catalog_place(&folder),
            Err(PlaceRefusal::Unreadable(_))
        ));
    }
}
