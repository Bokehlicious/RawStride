//! The texts of renaming and moving a folder (ADR 0035 §2.2, §2.5, §2.8; T636;
//! `docs/tasks/README.md` rule 13): one whole sentence per refusal, each naming the folder by the
//! shell's path, never by the catalog's or Windows' own form of it. The texts for
//! `rawstride_metadata::folder::Refusal` are built on Windows only, as that type is.

use std::path::Path;

use rawstride_catalog::CatalogError;
use rawstride_metadata::folder::NameError;
#[cfg(windows)]
use rawstride_metadata::folder::Refusal;

/// Why the new name typed for `folder` is not allowed (ADR 0035 §2.2): one sentence per
/// `NameError`.
pub fn name_error_text(folder: &Path, error: NameError) -> String {
    let folder = folder.display();
    match error {
        NameError::Empty => format!("Type a new name for {folder}."),
        NameError::Dot => format!("{folder} cannot be renamed to \".\"."),
        NameError::DotDot => format!("{folder} cannot be renamed to \"..\"."),
        NameError::ForbiddenCharacter => format!(
            "The new name for {folder} cannot contain any of these characters: \\ / : * ? \" < > |"
        ),
        NameError::ControlCharacter => {
            format!("The new name for {folder} cannot contain control characters.")
        }
        NameError::Reserved => format!(
            "The new name for {folder} is reserved by Windows (such as CON, PRN, AUX, NUL, COM1 or LPT1)."
        ),
        NameError::TrailingSpace => {
            format!("The new name for {folder} cannot end with a space.")
        }
        NameError::TrailingDot => format!("The new name for {folder} cannot end with a dot."),
    }
}

/// Why `folder` was not renamed or moved (ADR 0035 §2.2, §2.3, §2.5, §2.8): one sentence per
/// `Refusal`; `InvalidName` gives `name_error_text`.
#[cfg(windows)]
pub fn refusal_text(folder: &Path, refusal: &Refusal) -> String {
    let shown = folder.display();
    match refusal {
        Refusal::InvalidName(error) => name_error_text(folder, *error),
        Refusal::Missing => {
            format!("{shown} could not be renamed or moved: the folder no longer exists.")
        }
        Refusal::NotFolder => format!("{shown} could not be renamed or moved: it is not a folder."),
        Refusal::Root => format!("{shown} is the root of a drive and cannot be renamed or moved."),
        Refusal::Link => format!(
            "{shown} is a link (a junction or symbolic link) and cannot be renamed or moved in RawStride; use File Explorer."
        ),
        Refusal::SourceCard => {
            format!("{shown} is on a memory card and cannot be renamed or moved.")
        }
        Refusal::TargetCard => format!("{shown} cannot be moved to a memory card."),
        Refusal::DifferentDrive => {
            format!("{shown} cannot be moved to another drive yet; that comes in a later version.")
        }
        Refusal::Itself => format!("{shown} cannot be moved into itself."),
        Refusal::Inside => format!("{shown} cannot be moved into a folder inside it."),
        Refusal::CurrentParent => format!("{shown} is already in that folder."),
        Refusal::Taken => format!(
            "{shown} could not be renamed or moved: a folder with that name is already there."
        ),
        Refusal::OpenFile => format!(
            "{shown} could not be renamed or moved: a file in it is open in another program."
        ),
        Refusal::OpenFileOrPermissionDenied => format!(
            "{shown} could not be renamed or moved: a file in it is open in another program, or you do not have permission to change it."
        ),
        Refusal::WriteProtected => {
            format!("{shown} could not be renamed or moved: the drive is write-protected.")
        }
        Refusal::DriveGone => {
            format!("{shown} could not be renamed or moved: its drive is no longer connected.")
        }
        Refusal::Other(reason) => format!("{shown} could not be renamed or moved: {reason}"),
    }
}

/// `folder` is not renamed: a name in its path ends in a dot or a space, or the path is written
/// with `\\?\` (T664).
#[cfg(windows)]
pub fn rename_invalid_path_text(folder: &Path) -> String {
    format!(
        "{} cannot be renamed: Windows could read its path as another folder's. Use File Explorer.",
        folder.display()
    )
}

/// `folder` is not moved, for the same reason as in `rename_invalid_path_text`.
#[cfg(windows)]
pub fn move_invalid_path_text(folder: &Path) -> String {
    format!(
        "{} cannot be moved: Windows could read its path as another folder's. Use File Explorer.",
        folder.display()
    )
}

/// `source` is not moved into `target`, whose path Windows could read as another folder's.
#[cfg(windows)]
pub fn move_target_invalid_path_text(source: &Path, target: &Path) -> String {
    format!(
        "{} could not be moved to {}: {}",
        source.display(),
        target.display(),
        crate::folder_target_invalid_path_text()
    )
}

/// The catalog did not follow `folder`, already renamed or moved (ADR 0035 §2.6, §2.8): one
/// sentence for the catalog's refusals `FolderHeld`, `NestedRoot` and `FolderOutsideRoots`, named
/// by the shell's path. `None` for any other catalog error.
pub fn catalog_not_followed_text(folder: &Path, error: &CatalogError) -> Option<String> {
    match error {
        CatalogError::FolderHeld { .. }
        | CatalogError::NestedRoot { .. }
        | CatalogError::FolderOutsideRoots { .. } => Some(format!(
            "{} was renamed or moved, but the catalog did not follow it; the catalog's check will find its images.",
            folder.display()
        )),
        _ => None,
    }
}

/// `folder` is refused while an import runs (ADR 0035 §2.5, FO-Q8, FO-Q23, FO-Q29).
pub fn import_running_text(folder: &Path) -> String {
    format!(
        "{} cannot be renamed or moved while an import is running: it is, holds or lies inside the import's destination or backup.",
        folder.display()
    )
}

/// `folder` waits for catalog work on its disk (ADR 0035 §2.5, FO-Q9, FO-Q24).
pub fn catalog_wait_text(folder: &Path) -> String {
    format!(
        "{} will be renamed or moved when the catalog has finished checking and reading images on its disk.",
        folder.display()
    )
}

/// Labels, progress and errors of the shell's folder command (ADR 0035 FO4a).
#[derive(Clone, Copy, Debug)]
pub enum FolderText<'a> {
    Title,
    #[cfg(windows)]
    TargetRefused(&'a Path, &'a Path, &'a Refusal),
    Name,
    Rename,
    Cancel,
    NoFolder,
    Missing,
    ImagesMoving,
    Deleting,
    Busy,
    Writing,
    Reject,
    Pick,
    Delete,
    Undo,
    Import,
    Renaming(&'a Path),
    Moving(&'a Path),
    Renamed(&'a Path, &'a Path),
    Moved(&'a Path, &'a Path),
    /// Ctrl+Z on a folder step (ADR 0035 §2.7, FO-Q33, T639): the folder's current path and the
    /// path it is put back to.
    RenamingBack(&'a Path, &'a Path),
    MovingBack(&'a Path, &'a Path),
    RenamedBack(&'a Path, &'a Path),
    MovedBack(&'a Path, &'a Path),
    /// Ctrl+Z on a folder step refused while catalog work runs on its disk (FO-Q31, T639).
    UndoCatalog(&'a Path),
    Reading(&'a Path),
    Watching(&'a Path),
    StartedInside(&'a Path),
    Unknown(&'a Path, &'a Path),
    Reopen(&'a Path),
    Save(&'a str),
}

pub fn folder_text(text: FolderText<'_>) -> String {
    use FolderText::*;
    match text {
        Title => "Rename Folder".into(),
        #[cfg(windows)]
        TargetRefused(source, target, reason) => format!(
            "{} could not be moved to {}: {}",
            source.display(),
            target.display(),
            crate::folder_target_reason(reason)
        ),
        Name => "New name".into(),
        Rename => "Rename".into(),
        Cancel => "Cancel".into(),
        NoFolder => "Open a folder tab first.".into(),
        Missing => "The folder was not found.".into(),
        ImagesMoving => "Wait for the image move or its undo to finish.".into(),
        Deleting => "Wait for the deletion to finish.".into(),
        Busy => "A folder rename or move is already waiting or in progress.".into(),
        Writing => "Cannot write to images in a folder being renamed or moved.".into(),
        Reject => "Cannot reject images while a folder is being renamed or moved.".into(),
        Pick => "Cannot move images to Picked while a folder is being renamed or moved.".into(),
        Delete => "Cannot delete images while a folder is being renamed or moved.".into(),
        Undo => "Cannot undo a move while a folder is being renamed or moved.".into(),
        Import => "Cannot import while the destination, the backup folder or a folder inside or above either one is being renamed or moved.".into(),
        Renaming(path) => format!("Renaming {}…", path.display()),
        Moving(path) => format!("Moving {}…", path.display()),
        Renamed(old, new) => format!("Renamed {} to {}.", old.display(), new.display()),
        Moved(old, new) => format!("Moved {} to {}.", old.display(), new.display()),
        RenamingBack(from, to) => format!("Renaming {} back to {}…", from.display(), to.display()),
        MovingBack(from, to) => format!("Moving {} back to {}…", from.display(), to.display()),
        RenamedBack(from, to) => format!("Renamed {} back to {}.", from.display(), to.display()),
        MovedBack(from, to) => format!("Moved {} back to {}.", from.display(), to.display()),
        UndoCatalog(path) => format!("{} can be renamed or moved back when the catalog has finished checking and reading images on its disk.", path.display()),
        Reading(path) => format!("{} could not be renamed or moved because RawStride is probably still reading a file in it.", path.display()),
        Watching(path) => format!("RawStride could not stop watching {} in time to rename or move it.", path.display()),
        StartedInside(path) => format!("{} cannot be renamed or moved because RawStride started in that folder or a folder inside it.", path.display()),
        Unknown(old, new) => format!("Metadata writing stopped and RawStride could not confirm the state of {} and {}.", old.display(), new.display()),
        Reopen(path) => format!("RawStride could not reopen {} after the folder was renamed or moved.", path.display()),
        Save(reason) => format!("RawStride could not save the updated folder paths: {reason}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = r"D:\Photos\Summer";

    fn folder() -> &'static Path {
        Path::new(FOLDER)
    }

    #[test]
    fn every_name_error_gives_a_sentence_that_names_the_folder() {
        let errors = [
            NameError::Empty,
            NameError::Dot,
            NameError::DotDot,
            NameError::ForbiddenCharacter,
            NameError::ControlCharacter,
            NameError::Reserved,
            NameError::TrailingSpace,
            NameError::TrailingDot,
        ];
        let mut texts = Vec::new();
        for error in errors {
            let text = name_error_text(folder(), error);
            assert!(text.contains(FOLDER), "{error:?}: {text}");
            assert!(!texts.contains(&text), "{error:?} repeats a text: {text}");
            texts.push(text);
        }
        assert_eq!(
            name_error_text(folder(), NameError::TrailingSpace),
            r"The new name for D:\Photos\Summer cannot end with a space."
        );
    }

    #[cfg(windows)]
    #[test]
    fn every_refusal_gives_a_sentence_that_names_the_folder() {
        let refusals = [
            Refusal::InvalidName(NameError::Reserved),
            Refusal::Missing,
            Refusal::NotFolder,
            Refusal::Root,
            Refusal::Link,
            Refusal::SourceCard,
            Refusal::TargetCard,
            Refusal::DifferentDrive,
            Refusal::Itself,
            Refusal::Inside,
            Refusal::CurrentParent,
            Refusal::Taken,
            Refusal::OpenFile,
            Refusal::OpenFileOrPermissionDenied,
            Refusal::WriteProtected,
            Refusal::DriveGone,
            Refusal::Other("The device is not ready.".into()),
        ];
        let mut texts = Vec::new();
        for refusal in &refusals {
            let text = refusal_text(folder(), refusal);
            assert!(text.contains(FOLDER), "{refusal:?}: {text}");
            assert!(!texts.contains(&text), "{refusal:?} repeats a text: {text}");
            texts.push(text);
        }
        assert_eq!(
            refusal_text(folder(), &Refusal::InvalidName(NameError::Reserved)),
            name_error_text(folder(), NameError::Reserved)
        );
        let both = refusal_text(folder(), &Refusal::OpenFileOrPermissionDenied);
        assert!(both.contains("open in another program") && both.contains("permission"));
        assert_eq!(
            refusal_text(folder(), &Refusal::Other("The device is not ready.".into())),
            r"D:\Photos\Summer could not be renamed or moved: The device is not ready."
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_path_windows_could_read_as_another_folders_is_refused_in_words() {
        let source = Path::new(r"D:\Photos\Summer.");
        assert_eq!(
            rename_invalid_path_text(source),
            r"D:\Photos\Summer. cannot be renamed: Windows could read its path as another folder's. Use File Explorer."
        );
        assert_eq!(
            move_invalid_path_text(source),
            r"D:\Photos\Summer. cannot be moved: Windows could read its path as another folder's. Use File Explorer."
        );
        assert_eq!(
            move_target_invalid_path_text(folder(), Path::new(r"D:\Archive.")),
            r"D:\Photos\Summer could not be moved to D:\Archive.: Windows could read this folder's path as another folder's."
        );
    }

    #[test]
    fn the_catalog_refusals_name_the_shells_folder_and_others_give_none() {
        let catalog_path = r"Photos\Summer".to_owned();
        for error in [
            CatalogError::FolderHeld {
                path: catalog_path.clone(),
            },
            CatalogError::NestedRoot {
                path: catalog_path.clone(),
            },
            CatalogError::FolderOutsideRoots {
                path: catalog_path.clone(),
            },
        ] {
            let text = catalog_not_followed_text(folder(), &error).unwrap();
            assert!(text.contains(FOLDER), "{error:?}: {text}");
            assert!(text.contains("check will find its images"), "{text}");
        }
        assert_eq!(
            catalog_not_followed_text(folder(), &CatalogError::Closed),
            None
        );
    }

    #[test]
    fn the_undo_texts_say_it_is_an_undo_and_name_both_paths() {
        let back = Path::new(r"D:\Photos\Holiday");
        assert_eq!(
            folder_text(FolderText::RenamedBack(back, folder())),
            r"Renamed D:\Photos\Holiday back to D:\Photos\Summer."
        );
        assert_eq!(
            folder_text(FolderText::MovedBack(back, folder())),
            r"Moved D:\Photos\Holiday back to D:\Photos\Summer."
        );
        assert_eq!(
            folder_text(FolderText::RenamingBack(back, folder())),
            r"Renaming D:\Photos\Holiday back to D:\Photos\Summer…"
        );
        assert_eq!(
            folder_text(FolderText::MovingBack(back, folder())),
            r"Moving D:\Photos\Holiday back to D:\Photos\Summer…"
        );
        assert_eq!(
            folder_text(FolderText::UndoCatalog(back)),
            r"D:\Photos\Holiday can be renamed or moved back when the catalog has finished checking and reading images on its disk."
        );
    }

    #[test]
    fn the_import_refusal_and_the_catalog_wait_name_the_folder() {
        assert_eq!(
            import_running_text(folder()),
            r"D:\Photos\Summer cannot be renamed or moved while an import is running: it is, holds or lies inside the import's destination or backup."
        );
        assert_eq!(
            catalog_wait_text(folder()),
            r"D:\Photos\Summer will be renamed or moved when the catalog has finished checking and reading images on its disk."
        );
    }
}
