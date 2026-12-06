//! Catalog messages for the Tasks list and Settings.

use std::path::Path;

use rawstride_catalog::CatalogError;

use crate::catalog_shell::CatalogState;
use crate::catalog_volumes::{PlaceRefusal, RootState, folder_on_letter};

#[derive(Clone, Copy, Debug)]
pub enum CatalogText {
    UseCatalog,
    Folders,
    NoFolders,
    Remove,
    AddFolder,
    AddFolderTitle,
    Replace,
    StartNew,
    StartNewQuestion,
    StartNewConfirm,
    Cancel,
}

pub fn catalog_text(text: CatalogText) -> &'static str {
    match text {
        CatalogText::UseCatalog => "Use the Catalog",
        CatalogText::Folders => "Catalog Folders",
        CatalogText::NoFolders => "No catalog folders yet.",
        CatalogText::Remove => "Remove",
        CatalogText::AddFolder => "Add Folder…",
        CatalogText::AddFolderTitle => "Add a Catalog Folder",
        CatalogText::Replace => "Replace",
        CatalogText::StartNew => "Start a New Catalog…",
        CatalogText::StartNewQuestion => {
            "The catalog file is damaged. Keep it under a new name and start a new, empty catalog? The catalog folders were kept in the damaged file, so add them again; filling the new catalog reads every image again and can take hours."
        }
        CatalogText::StartNewConfirm => "Start a New Catalog",
        CatalogText::Cancel => "Cancel",
    }
}

pub fn catalog_state_text(state: &CatalogState) -> Option<String> {
    match state {
        CatalogState::Off | CatalogState::Open => None,
        CatalogState::InUse => Some(catalog_error_text(&CatalogError::InUse)),
        CatalogState::NoFolder => Some(catalog_no_folder_text()),
        CatalogState::Failed(error) => Some(catalog_error_text(error)),
    }
}

pub fn catalog_disk_text(disk: &str, state: &RootState) -> String {
    match state {
        RootState::Connected(letter) => format!("{disk} (on {letter}:)"),
        RootState::NotConnected => format!("{disk} (not connected)"),
        RootState::Conflict(letters) => {
            let letters = drive_letters(letters);
            format!("{disk} (two disks have this disk's number: {letters})")
        }
        RootState::NotFound(letter) => format!("{disk} (not found on {letter}:)"),
    }
}

fn drive_letters(letters: &[char]) -> String {
    letters
        .iter()
        .map(|letter| format!("{letter}:"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn catalog_folder_text(state: &RootState, path: &str) -> String {
    match state {
        RootState::Connected(letter) => folder_on_letter(*letter, path).display().to_string(),
        _ => format!(r"\{path}"),
    }
}

pub fn catalog_file_text(path: &Path, size: Option<u64>) -> String {
    let path = path.display();
    match size {
        Some(bytes) => {
            let mb = bytes as f64 / 1_048_576.0;
            format!("Catalog file: {path}, {mb:.1} MB")
        }
        None => format!("Catalog file: {path} (not made yet)"),
    }
}

pub fn catalog_place_refusal_text(folder: &Path, refusal: &PlaceRefusal) -> String {
    let folder = folder.display();
    match refusal {
        PlaceRefusal::Network => format!(
            "{folder} is on a network drive. A catalog folder must be on a disk of this computer."
        ),
        PlaceRefusal::NoKey => format!(
            "{folder} is on a disk without a serial number, so RawStride cannot recognise it again."
        ),
        PlaceRefusal::NoLetter => format!(
            "{folder} is on a disk without a drive letter. Give the disk a letter in Windows' Disk Management first."
        ),
        PlaceRefusal::Unreadable(detail) => {
            let detail = detail.trim_end_matches('.');
            format!("{folder} could not be read: {detail}.")
        }
    }
}

pub fn catalog_conflict_text(folder: &Path, letters: &[char]) -> String {
    let folder = folder.display();
    let letters = drive_letters(letters);
    format!(
        "{folder} is on a disk that has the same number as another connected disk ({letters}). Disconnect one of them first."
    )
}

pub fn catalog_inside_text(folder: &Path, root: &Path) -> String {
    let folder = folder.display();
    let root = root.display();
    format!("{folder} lies inside the catalog folder {root} already.")
}

pub fn catalog_replace_text(folder: &Path, children: &[String], letter: char) -> String {
    let folder = folder.display();
    match children {
        [path] => {
            let path = folder_on_letter(letter, path);
            let path = path.display();
            format!("{folder} holds the catalog folder {path}. Replace it with {folder}?")
        }
        _ => {
            let count = children.len();
            format!("{folder} holds {count} catalog folders. Replace them with {folder}?")
        }
    }
}

pub fn catalog_start_new_result_text(result: Result<&Path, &CatalogError>) -> String {
    match result {
        Ok(path) => {
            let file = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            format!("The old catalog was kept as {file}.")
        }
        Err(error) => {
            let detail = error.to_string();
            let detail = detail.trim_end_matches('.');
            format!("The old catalog file could not be renamed: {detail}.")
        }
    }
}

pub fn catalog_error_text(error: &CatalogError) -> String {
    match error {
        CatalogError::NewerSchema { .. } => {
            "The catalog was made by a newer version of RawStride. Use that version; this one leaves the catalog untouched.".into()
        }
        CatalogError::Damaged(message) => {
            let message = message.trim_end_matches('.');
            format!("The catalog file is damaged and cannot be used: {message}.")
        }
        CatalogError::NotACatalog => {
            "The catalog file is not a RawStride catalog and cannot be used.".into()
        }
        CatalogError::MigrationFailed { message, .. } => {
            let message = message.trim_end_matches('.');
            format!("The catalog could not be updated to this version of RawStride: {message}.")
        }
        CatalogError::OlderSchema { .. } => {
            "The catalog was made by an older version of RawStride and is updated when the catalog is turned on.".into()
        }
        CatalogError::InUse => "The catalog is in use by another RawStride window.".into(),
        error => {
            let detail = error.to_string();
            let detail = detail.trim_end_matches('.');
            format!("The catalog could not be opened: {detail}.")
        }
    }
}

pub fn catalog_write_error_text(error: &CatalogError) -> String {
    let detail = error.to_string();
    let detail = detail.trim_end_matches('.');
    format!("The catalog could not be updated: {detail}.")
}

pub fn catalog_no_folder_text() -> String {
    "The catalog cannot be used: the program's data folder was not found.".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_folder_paths_show_the_drive_or_start_at_the_volume_root() {
        let path = r"Photos\2024";
        let connected = catalog_folder_text(&RootState::Connected('E'), path);
        assert_eq!(connected, folder_on_letter('E', path).display().to_string());
        #[cfg(windows)]
        assert_eq!(connected, r"E:\Photos\2024");
        assert_eq!(
            catalog_folder_text(&RootState::NotConnected, path),
            r"\Photos\2024"
        );
        assert_eq!(catalog_folder_text(&RootState::NotConnected, ""), r"\");
    }

    #[test]
    fn catalog_page_names_the_controls_disks_states_and_file() {
        for (text, expected) in [
            (CatalogText::UseCatalog, "Use the Catalog"),
            (CatalogText::Folders, "Catalog Folders"),
            (CatalogText::NoFolders, "No catalog folders yet."),
            (CatalogText::Remove, "Remove"),
            (CatalogText::AddFolder, "Add Folder…"),
            (CatalogText::AddFolderTitle, "Add a Catalog Folder"),
            (CatalogText::Replace, "Replace"),
            (CatalogText::StartNew, "Start a New Catalog…"),
            (CatalogText::StartNewConfirm, "Start a New Catalog"),
            (CatalogText::Cancel, "Cancel"),
        ] {
            assert!(catalog_text(text).contains(expected));
        }
        for (state, expected) in [
            (RootState::Connected('E'), "Photo disk (on E:)"),
            (RootState::NotConnected, "Photo disk (not connected)"),
            (
                RootState::Conflict(vec!['E', 'F']),
                "Photo disk (two disks have this disk's number: E:, F:)",
            ),
            (RootState::NotFound('G'), "Photo disk (not found on G:)"),
        ] {
            assert!(catalog_disk_text("Photo disk", &state).contains(expected));
        }
        for (state, expected) in [
            (
                CatalogState::InUse,
                "The catalog is in use by another RawStride window.",
            ),
            (
                CatalogState::NoFolder,
                "The catalog cannot be used: the program's data folder was not found.",
            ),
            (
                CatalogState::Failed(CatalogError::Damaged("Invalid database.".into())),
                "The catalog file is damaged and cannot be used: Invalid database.",
            ),
        ] {
            assert!(catalog_state_text(&state).unwrap().contains(expected));
        }
        assert_eq!(catalog_state_text(&CatalogState::Off), None);
        assert_eq!(catalog_state_text(&CatalogState::Open), None);

        let path = Path::new(r"E:\Data\catalog.sqlite");
        assert!(
            catalog_file_text(path, Some(1_572_864))
                .contains(r"Catalog file: E:\Data\catalog.sqlite, 1.5 MB")
        );
        assert!(
            catalog_file_text(path, None)
                .contains(r"Catalog file: E:\Data\catalog.sqlite (not made yet)")
        );
    }

    #[test]
    fn adding_a_catalog_folder_explains_every_refusal_and_replacement_count() {
        let folder = Path::new(r"E:\Photos");
        for (refusal, expected) in [
            (
                PlaceRefusal::Network,
                r"E:\Photos is on a network drive. A catalog folder must be on a disk of this computer.",
            ),
            (
                PlaceRefusal::NoKey,
                r"E:\Photos is on a disk without a serial number, so RawStride cannot recognise it again.",
            ),
            (
                PlaceRefusal::NoLetter,
                r"E:\Photos is on a disk without a drive letter. Give the disk a letter in Windows' Disk Management first.",
            ),
            (
                PlaceRefusal::Unreadable("Access denied.".into()),
                r"E:\Photos could not be read: Access denied.",
            ),
        ] {
            assert!(catalog_place_refusal_text(folder, &refusal).contains(expected));
        }
        assert!(
            catalog_conflict_text(folder, &['E', 'F']).contains(
                r"E:\Photos is on a disk that has the same number as another connected disk (E:, F:). Disconnect one of them first."
            )
        );
        assert!(
            catalog_inside_text(folder, Path::new(r"E:\"))
                .contains(r"E:\Photos lies inside the catalog folder E:\ already.")
        );
        let child = r"Photos\Trip";
        let full_child = folder_on_letter('E', child);
        assert!(
            catalog_replace_text(folder, &[child.into()], 'E').contains(&format!(
                r"E:\Photos holds the catalog folder {}. Replace it with E:\Photos?",
                full_child.display()
            ))
        );
        assert!(
            catalog_replace_text(folder, &[child.into(), "Two".into(), "Three".into()], 'E')
                .contains(r"E:\Photos holds 3 catalog folders. Replace them with E:\Photos?")
        );
    }

    #[test]
    fn catalog_recovery_explains_the_question_and_both_results() {
        assert!(catalog_text(CatalogText::StartNewQuestion).contains(
            "The catalog file is damaged. Keep it under a new name and start a new, empty catalog? The catalog folders were kept in the damaged file, so add them again; filling the new catalog reads every image again and can take hours."
        ));
        let backup = Path::new("Data").join("catalog-damaged-2026-12-06.sqlite");
        assert!(
            catalog_start_new_result_text(Ok(&backup))
                .contains("The old catalog was kept as catalog-damaged-2026-12-06.sqlite.")
        );
        let error = CatalogError::Sqlite("Disk I/O error.".into());
        assert!(catalog_start_new_result_text(Err(&error)).contains(
            "The old catalog file could not be renamed: SQLite reported an error: Disk I/O error."
        ));
    }
}
