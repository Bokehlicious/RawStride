//! Same-volume folder operations (ADR 0035 FO1).

/// A typed name is checked as given, without normalising or trimming it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    Dot,
    DotDot,
    ForbiddenCharacter,
    ControlCharacter,
    Reserved,
    TrailingSpace,
    TrailingDot,
}

/// Check a single new folder name without accessing the filesystem.
pub fn check_name(name: &str) -> Result<(), NameError> {
    use NameError::*;
    match name {
        "" => return Err(Empty),
        "." => return Err(Dot),
        ".." => return Err(DotDot),
        _ => {}
    }
    if name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
        return Err(ForbiddenCharacter);
    }
    if name.chars().any(char::is_control) {
        return Err(ControlCharacter);
    }
    if name.ends_with(' ') {
        return Err(TrailingSpace);
    }
    if name.ends_with('.') {
        return Err(TrailingDot);
    }
    let stem = name
        .split_once('.')
        .map_or(name, |(stem, _)| stem)
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || matches!(
            stem.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
    {
        return Err(Reserved);
    }
    Ok(())
}

#[cfg(windows)]
pub use windows::*;

#[cfg(windows)]
mod windows {
    use super::{NameError, check_name};
    use crate::{fileops, recycle::folder_volume};
    use std::{
        fs, io,
        os::windows::fs::FileTypeExt,
        path::{Path, PathBuf},
    };
    use windows_sys::Win32::Foundation::*;

    /// A rename stays in the current parent. A move keeps the folder's name.
    #[derive(Debug, Clone, Copy)]
    pub enum Change<'a> {
        Rename(&'a str),
        MoveTo(&'a Path),
    }

    /// Resolved paths for the caller and undo.
    #[derive(Debug, PartialEq, Eq)]
    pub struct FolderChange {
        pub old: PathBuf,
        pub new: PathBuf,
        renamed: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Refusal {
        InvalidName(NameError),
        Missing,
        NotFolder,
        Root,
        Link,
        SourceCard,
        TargetCard,
        DifferentDrive,
        Itself,
        Inside,
        CurrentParent,
        Taken,
        OpenFile,
        /// Windows reports access denied also for a held file in a subfolder.
        OpenFileOrPermissionDenied,
        WriteProtected,
        DriveGone,
        Other(String),
    }

    impl From<io::Error> for Refusal {
        fn from(error: io::Error) -> Self {
            match error
                .raw_os_error()
                .and_then(|code| u32::try_from(code).ok())
            {
                Some(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => Self::Missing,
                Some(
                    ERROR_INVALID_DRIVE
                    | ERROR_NOT_READY
                    | ERROR_DEVICE_NOT_CONNECTED
                    | ERROR_BAD_NETPATH
                    | ERROR_BAD_NET_NAME
                    | ERROR_NETNAME_DELETED,
                ) => Self::DriveGone,
                Some(ERROR_NOT_SAME_DEVICE) => Self::DifferentDrive,
                Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => Self::OpenFile,
                Some(ERROR_ACCESS_DENIED) => Self::OpenFileOrPermissionDenied,
                Some(ERROR_WRITE_PROTECT) => Self::WriteProtected,
                Some(ERROR_ALREADY_EXISTS | ERROR_FILE_EXISTS) => Self::Taken,
                Some(ERROR_DIRECTORY) => Self::NotFolder,
                _ => Self::Other(error.to_string()),
            }
        }
    }

    fn same(a: &Path, b: &Path) -> bool {
        a == b
            || a.to_str()
                .zip(b.to_str())
                .is_some_and(|(a, b)| a.to_lowercase() == b.to_lowercase())
    }

    fn check_volumes(
        (source, card): (PathBuf, bool),
        (target, target_card): (PathBuf, bool),
    ) -> Result<(), Refusal> {
        if card {
            return Err(Refusal::SourceCard);
        }
        if target_card {
            return Err(Refusal::TargetCard);
        }
        if !same(&source, &target) {
            return Err(Refusal::DifferentDrive);
        }
        Ok(())
    }

    /// A folder that passed [`check_source`].
    pub(crate) struct Source {
        /// The resolved path.
        pub(crate) path: PathBuf,
        /// The volume's root and whether it is a card. The caller refuses a card.
        pub(crate) volume: (PathBuf, bool),
    }

    /// The checks of the folder itself, the same for a rename, a move and a delete: there, a
    /// folder, not a link and not a drive's root.
    pub(crate) fn check_source(
        source: &Path,
        volume_of: impl Fn(&Path) -> io::Result<(PathBuf, bool)>,
    ) -> Result<Source, Refusal> {
        // Inspect the final component before canonicalize can follow a junction.
        let source = std::path::absolute(source)?;
        let metadata = fs::symlink_metadata(&source)?;
        // Only name surrogates (junctions and directory symlinks) redirect the
        // name. A cloud placeholder can be a reparse point without being a link.
        if metadata.file_type().is_symlink_dir() {
            return Err(Refusal::Link);
        }
        if !metadata.is_dir() {
            return Err(Refusal::NotFolder);
        }
        let path = source.canonicalize()?;
        if path.parent().is_none() {
            return Err(Refusal::Root);
        }
        let volume = volume_of(&path)?;
        if same(&path, &volume.0) {
            return Err(Refusal::Root);
        }
        Ok(Source { path, volume })
    }

    /// Preview the operation without changing the filesystem.
    pub fn check(source: &Path, change: Change<'_>) -> Result<FolderChange, Refusal> {
        check_with(source, change, folder_volume)
    }

    fn check_with(
        source: &Path,
        change: Change<'_>,
        volume_of: impl Fn(&Path) -> io::Result<(PathBuf, bool)>,
    ) -> Result<FolderChange, Refusal> {
        if let Change::Rename(name) = change {
            check_name(name).map_err(Refusal::InvalidName)?;
        }
        let Source { path: old, volume } = check_source(source, &volume_of)?;
        let parent = old.parent().ok_or(Refusal::Root)?;
        let (destination, name) = match change {
            Change::Rename(name) => (parent.to_owned(), std::ffi::OsStr::new(name)),
            Change::MoveTo(folder) => {
                let folder = folder.canonicalize()?;
                if !folder.metadata()?.is_dir() {
                    return Err(Refusal::NotFolder);
                }
                if same(&folder, &old) {
                    return Err(Refusal::Itself);
                }
                if folder.ancestors().skip(1).any(|p| same(p, &old)) {
                    return Err(Refusal::Inside);
                }
                if same(&folder, parent) {
                    return Err(Refusal::CurrentParent);
                }
                (folder, old.file_name().ok_or(Refusal::Root)?)
            }
        };
        check_volumes(volume, volume_of(&destination)?)?;
        let new = destination.join(name);
        let renamed = matches!(change, Change::Rename(_));
        for entry in fs::read_dir(&destination)? {
            let entry = entry?.file_name();
            if same(Path::new(&entry), Path::new(name))
                && !(renamed && old.file_name() == Some(&entry) && entry != name)
            {
                return Err(Refusal::Taken);
            }
        }
        Ok(FolderChange { old, new, renamed })
    }

    /// Recheck immediately before the single non-replacing MoveFileExW call.
    pub fn apply(source: &Path, change: Change<'_>) -> Result<FolderChange, Refusal> {
        let result = check(source, change)?;
        fileops::move_new(&result.old, &result.new).map_err(|error| match error {
            crate::Error::Io(e) => Refusal::from(e),
            other => Refusal::Other(other.to_string()),
        })?;
        Ok(result)
    }

    impl FolderChange {
        /// Apply the inverse operation with all checks repeated.
        pub fn undo(&self) -> Result<Self, Refusal> {
            let inverse = if self.renamed {
                let name = self
                    .old
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or_else(|| {
                        Refusal::Other(io::Error::from(io::ErrorKind::InvalidData).to_string())
                    })?;
                Change::Rename(name)
            } else {
                Change::MoveTo(self.old.parent().ok_or(Refusal::Root)?)
            };
            apply(&self.new, inverse)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use Change::*;
        use Refusal::*;
        use std::os::windows::{
            ffi::OsStrExt,
            fs::{MetadataExt, OpenOptionsExt},
        };
        use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, SetFileAttributesW};

        struct Tree(PathBuf);
        impl Tree {
            fn new() -> Self {
                static NEXT: std::sync::atomic::AtomicUsize =
                    std::sync::atomic::AtomicUsize::new(0);
                let path = std::env::temp_dir().join(format!(
                    "rawstride-folder-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                ));
                fs::create_dir(&path).unwrap();
                let tree = Self(path);
                let source = tree.source();
                fs::create_dir_all(source.join("sub")).unwrap();
                for file in FILES {
                    fs::write(source.join(file), file).unwrap();
                }
                let hidden: Vec<_> = source
                    .join("hidden.bin")
                    .as_os_str()
                    .encode_wide()
                    .chain([0])
                    .collect();
                // SAFETY: hidden is a live NUL-terminated UTF-16 path.
                assert_ne!(
                    unsafe { SetFileAttributesW(hidden.as_ptr(), FILE_ATTRIBUTE_HIDDEN) },
                    0
                );
                tree
            }
            fn source(&self) -> PathBuf {
                self.0.join("summer")
            }
            fn folder(&self, name: &str) -> PathBuf {
                let path = self.0.join(name);
                fs::create_dir(&path).unwrap();
                path
            }
        }
        impl Drop for Tree {
            fn drop(&mut self) {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
        const FILES: [&str; 3] = ["sub/image.arw", "sub/image.xmp", "hidden.bin"];
        fn intact(path: &Path) {
            for file in FILES {
                assert_eq!(fs::read(path.join(file)).unwrap(), file.as_bytes());
            }
            assert_ne!(
                path.join("hidden.bin")
                    .metadata()
                    .unwrap()
                    .file_attributes()
                    & FILE_ATTRIBUTE_HIDDEN,
                0
            );
        }

        #[test]
        fn rename_move_and_undo_preserve_every_file() {
            let tree = Tree::new();
            let source = tree.source();
            let dest = tree.folder("archive");
            for (change, new) in [
                (Rename("Café"), tree.0.join("Café")),
                (MoveTo(&dest), dest.join("summer")),
            ] {
                let old = source.canonicalize().unwrap();
                let result = apply(&source, change).unwrap();
                assert_eq!(result.old, old);
                assert_eq!(result.new, new.canonicalize().unwrap());
                assert!(!source.try_exists().unwrap());
                intact(&new);
                let back = result.undo().unwrap();
                assert_eq!((back.old, back.new), (result.new, result.old));
                assert!(!new.try_exists().unwrap());
                intact(&source);
            }
        }

        #[test]
        fn case_only_rename_and_undo_change_the_directory_entry() {
            let tree = Tree::new();
            let spelling = || {
                fs::read_dir(&tree.0)
                    .unwrap()
                    .next()
                    .unwrap()
                    .unwrap()
                    .file_name()
            };
            let result = apply(&tree.source(), Rename("Summer")).unwrap();
            assert_eq!(spelling(), "Summer");
            intact(&result.new);
            result.undo().unwrap();
            assert_eq!(spelling(), "summer");
            intact(&tree.source());
        }

        #[test]
        fn occupied_names_block_rename_move_and_undo() {
            let tree = Tree::new();
            let source = tree.source();
            let file = tree.0.join("TAKEN");
            fs::write(&file, b"keep").unwrap();
            assert_eq!(apply(&source, Rename("taken")), Err(Taken));
            assert_eq!(fs::read(file).unwrap(), b"keep");
            let dest = tree.folder("Archive");
            assert_eq!(apply(&source, Rename("archive")), Err(Taken));
            let other = tree.folder("Archive/SUMMER");
            assert_eq!(apply(&source, MoveTo(&dest)), Err(Taken));
            assert!(other.is_dir());
            intact(&source);
            let result = apply(&source, Rename("new")).unwrap();
            let replacement = tree.folder("SUMMER").join("keep");
            fs::write(&replacement, b"other").unwrap();
            assert_eq!(result.undo(), Err(Taken));
            assert_eq!(fs::read(replacement).unwrap(), b"other");
            intact(&result.new);
        }

        #[test]
        fn invalid_sources_and_destinations_leave_the_tree_in_place() {
            let tree = Tree::new();
            let source = tree.source();
            let file = source.join("hidden.bin");
            let missing = tree.0.join("absent");
            let root = tree.0.ancestors().last().unwrap();
            for (path, reason) in [(root, Root), (&file, NotFolder), (&missing, Missing)] {
                assert_eq!(check(path, Rename("new")), Err(reason));
            }
            for (target, reason) in [
                (&missing, Missing),
                (&file, NotFolder),
                (&source, Itself),
                (&source.join("sub"), Inside),
                (&tree.0, CurrentParent),
            ] {
                assert_eq!(apply(&source, MoveTo(target)), Err(reason));
            }
            assert_eq!(
                apply(&source, Rename("con")),
                Err(InvalidName(NameError::Reserved))
            );
            assert!(!tree.0.join("new").exists());
            intact(&source);
        }

        #[test]
        fn a_junction_is_refused_as_source_and_resolved_as_destination() {
            let tree = Tree::new();
            let link = tree.0.join("junction");
            let source = tree.source();
            assert!(
                std::process::Command::new("cmd")
                    .args(["/D", "/C", "mklink", "/J"])
                    .arg(&link)
                    .arg(&source)
                    .output()
                    .unwrap()
                    .status
                    .success()
            );
            assert_eq!(apply(&link, Rename("new")), Err(Link));
            let archive = tree.folder("archive");
            assert_eq!(apply(&link, MoveTo(&archive)), Err(Link));
            assert!(!archive.join("junction").try_exists().unwrap());
            assert_eq!(apply(&source, MoveTo(&link)), Err(Itself));
            assert_eq!(apply(&source, MoveTo(&link.join("sub"))), Err(Inside));
            assert_eq!(
                apply(&link.join("sub"), MoveTo(&source)),
                Err(CurrentParent)
            );
            intact(&link);
            intact(&source);
            assert!(!tree.0.join("new").exists());
        }

        #[test]
        fn cards_and_other_volumes_are_refused_but_one_share_is_allowed() {
            use crate::recycle::is_card;
            let fixed = (PathBuf::from("C:\\"), is_card(3, false));
            let removable = (PathBuf::from("D:\\"), is_card(2, false));
            let dcim = (PathBuf::from("E:\\"), is_card(3, true));
            let share = (PathBuf::from(r"\\server\photos\"), is_card(4, true));
            let tree = Tree::new();
            let source = tree.source().canonicalize().unwrap();
            let dest = tree.folder("archive").canonicalize().unwrap();
            for (from, to, reason) in [
                (removable, fixed.clone(), SourceCard),
                (fixed.clone(), dcim, TargetCard),
                (fixed, ("D:\\".into(), false), DifferentDrive),
            ] {
                let result = check_with(&source, MoveTo(&dest), |path| {
                    if path == source {
                        Ok(from.clone())
                    } else {
                        assert_eq!(path, dest);
                        Ok(to.clone())
                    }
                });
                assert_eq!(result, Err(reason));
                intact(&source);
                assert!(!dest.join("summer").try_exists().unwrap());
            }
            assert_eq!(
                check_volumes(share.clone(), (r"\\SERVER\Photos\".into(), false)),
                Ok(())
            );
            assert_eq!(
                check_volumes(share, (r"\\server\other\".into(), false)),
                Err(DifferentDrive)
            );
        }

        #[test]
        fn windows_causes_remain_distinct() {
            for (code, reason) in [
                (2, Missing),
                (3, Missing),
                (5, OpenFileOrPermissionDenied),
                (19, WriteProtected),
                (15, DriveGone),
                (17, DifferentDrive),
                (32, OpenFile),
                (183, Taken),
            ] {
                assert_eq!(Refusal::from(io::Error::from_raw_os_error(code)), reason);
            }
            let error = io::Error::from_raw_os_error(123);
            let text = error.to_string();
            assert_eq!(Refusal::from(error), Other(text));
        }

        #[test]
        fn open_file_in_a_subfolder_blocks_the_single_move() {
            let tree = Tree::new();
            let moved = apply(&tree.source(), Rename("new")).unwrap();
            let source = moved.new.clone();
            let _held = fs::OpenOptions::new()
                .read(true)
                .share_mode(3)
                .open(source.join("sub/image.arw"))
                .unwrap();
            let error = fileops::move_new(&source, &moved.old).unwrap_err();
            assert!(
                matches!(&error, crate::Error::Io(e) if e.raw_os_error() == Some(5)),
                "{error:?}"
            );
            assert_eq!(moved.undo(), Err(OpenFileOrPermissionDenied));
            assert!(!moved.old.try_exists().unwrap());
            intact(&source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_names_are_distinguished() {
        use NameError::*;
        for (name, reason) in [
            ("", Empty),
            (".", Dot),
            ("..", DotDot),
            ("a ", TrailingSpace),
            ("a.", TrailingDot),
        ] {
            assert_eq!(check_name(name), Err(reason));
        }
        for c in "\\/:*?\"<>|".chars() {
            assert_eq!(check_name(&format!("a{c}b")), Err(ForbiddenCharacter));
        }
        for c in ['\0', '\n', '\t', '\u{1f}', '\u{7f}'] {
            assert_eq!(check_name(&format!("a{c}b")), Err(ControlCharacter));
        }
        for stem in ["CON", "PRN", "AUX", "NUL"]
            .map(String::from)
            .into_iter()
            .chain((1..=9).flat_map(|i| [format!("COM{i}"), format!("LPT{i}")]))
        {
            assert_eq!(check_name(&stem), Err(Reserved));
            assert_eq!(
                check_name(&format!("{}.txt", stem.to_lowercase())),
                Err(Reserved)
            );
        }
    }
    #[test]
    fn valid_names_are_accepted() {
        for name in [
            "Summer 2026",
            "con-trip",
            "a.b",
            "Café",
            "Vår",
            "COM0",
            "LPT10",
        ] {
            assert_eq!(check_name(name), Ok(()));
        }
    }
}
