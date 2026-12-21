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
