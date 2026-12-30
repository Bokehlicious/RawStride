//! Catalog messages for the Tasks list and Settings.

use std::path::{Path, PathBuf};

use rawstride_catalog::{CatalogError, RootCounts};

use crate::catalog_index::{IndexNotice, IndexProgress, IndexRoot};
use crate::catalog_locate::LocateRefusal;

use crate::catalog_shell::CatalogState;
use crate::catalog_tab::{CatalogKind, OfflineKind};
use crate::catalog_volume_move::{VolumeFound, VolumeMoveRefusal};
use crate::catalog_volumes::{PlaceRefusal, RootState, folder_on_letter};

#[derive(Clone, Copy, Debug)]
pub enum CatalogText {
    UseCatalog,
    Folders,
    NoFolders,
    Remove,
    AddFolder,
    AddFolderTitle,
    LocateFolder,
    LocateFolderTitle,
    MoveVolume,
    MoveVolumeTitle,
    MoveVolumeConfirm,
    Replace,
    StartNew,
    StartNewQuestion,
    StartNewConfirm,
    Cancel,
    ReadAgainQuestion,
    ReadAgain,
    Pause,
    Resume,
}

pub fn catalog_text(text: CatalogText) -> &'static str {
    match text {
        CatalogText::UseCatalog => "Use the Catalog",
        CatalogText::Folders => "Catalog Folders",
        CatalogText::NoFolders => "No catalog folders yet.",
        CatalogText::Remove => "Remove",
        CatalogText::AddFolder => "Add Folder…",
        CatalogText::AddFolderTitle => "Add a Catalog Folder",
        CatalogText::LocateFolder => "Locate Folder…",
        CatalogText::LocateFolderTitle => "Locate a Catalog Folder",
        CatalogText::MoveVolume => "This Volume Moved to…",
        CatalogText::MoveVolumeTitle => "Choose the New Disk",
        CatalogText::MoveVolumeConfirm => "Use This Disk",
        CatalogText::Replace => "Replace",
        CatalogText::StartNew => "Start a New Catalog…",
        CatalogText::StartNewQuestion => {
            "The catalog file is damaged. Keep it under a new name and start a new, empty catalog? The catalog folders were kept in the damaged file, so add them again; filling the new catalog reads every image again and can take hours."
        }
        CatalogText::StartNewConfirm => "Start a New Catalog",
        CatalogText::Cancel => "Cancel",
        CatalogText::ReadAgainQuestion => {
            "Read every image of the catalog folders again? For a large archive this takes hours. RawStride can be used meanwhile, and the reading can be paused in the Tasks list."
        }
        CatalogText::ReadAgain => "Read Again",
        CatalogText::Pause => "Pause",
        CatalogText::Resume => "Resume",
    }
}

pub fn catalog_being_updated_text() -> &'static str {
    "The catalog is being updated."
}

impl CatalogText {
    pub fn outside_catalog_folder(file_name: &str) -> String {
        format!("{file_name} is not in a catalog folder.")
    }

    pub fn image_not_in_catalog(file_name: &str) -> String {
        format!("{file_name} is not in the catalog yet.")
    }

    /// The question of Remove from Catalog… on a folder that is gone from its disk (ADR 0030
    /// K-Q177). The folder's full path stands on a line of its own under it.
    pub fn remove_folder_question(name: &str, count: usize) -> String {
        if count == 1 {
            format!(
                "Remove the folder {name} from the catalog? 1 image in it or its subfolders goes with it. Nothing on the disk changes. This cannot be undone."
            )
        } else {
            format!(
                "Remove the folder {name} from the catalog? {count} images in it and its subfolders go with it. Nothing on the disk changes. This cannot be undone."
            )
        }
    }

    pub fn folder_not_known_gone(name: &str) -> String {
        format!(
            "The folder {name} could not be confirmed as gone from its disk. Nothing was removed from the catalog."
        )
    }
}

pub fn locate_refusal_text(folder: &Path, refusal: &LocateRefusal, letter: char) -> String {
    let folder = folder.display();
    match refusal {
        LocateRefusal::OtherDisk => {
            format!("{folder} is on another disk. Pick a folder on the same disk.")
        }
        LocateRefusal::Held(root) => {
            let root = folder_on_letter(letter, root);
            let root = root.display();
            format!("{folder} cannot be used: the catalog already holds {root}.")
        }
    }
}

pub fn locate_link_text(folder: &Path) -> String {
    let folder = folder.display();
    format!(
        "{folder} is reached through a link, which the catalog does not follow. Pick the folder itself."
    )
}

pub fn locate_checking_text(folder: &Path) -> String {
    let folder = folder.display();
    format!("Looking for the catalog's images in {folder}…")
}

pub fn locate_none_found_text(folder: &Path) -> String {
    let folder = folder.display();
    format!("None of the catalog's images were found in {folder}. Nothing was changed.")
}

pub fn locate_done_text(from: &Path, to: &Path) -> String {
    let from = from.display();
    let to = to.display();
    format!("The catalog folder {from} is now {to}. Its images are being checked.")
}

pub fn volume_move_refusal_text(new: &str, refusal: VolumeMoveRefusal) -> String {
    match refusal {
        VolumeMoveRefusal::SameDisk => {
            format!("{new} is the same disk as before. Nothing was changed.")
        }
        VolumeMoveRefusal::Held => {
            format!(
                "{new} already has catalog folders. Remove them in Settings, on the page Catalog, and try again."
            )
        }
    }
}

pub fn volume_checking_text(new: &str) -> String {
    format!("Looking for the catalog's images on {new}…")
}

pub fn volume_none_found_text(old: &str, new: &str) -> String {
    format!(
        "None of the catalog's images from the old disk {old} were found on the new disk {new}. Nothing was changed."
    )
}

pub fn volume_question_text(old: &str, new: &str, found: VolumeFound) -> String {
    let VolumeFound { looked_for, found } = found;
    if looked_for == 0 {
        format!(
            "The catalog has no images from the old disk {old}. Use the new disk {new} for its catalog folders? No files are moved or changed."
        )
    } else {
        format!(
            "RawStride looked for {looked_for} of the catalog's images from the old disk {old} on the new disk {new} and found {found}. Use the new disk for all the catalog folders of the old one? Images that are not in their folders there are marked Missing; a catalog folder that is not there is shown as not found. No files are moved or changed."
        )
    }
}

pub fn volume_done_text(old: &str, new: &str) -> String {
    format!(
        "The catalog now uses the new disk {new} in place of the old disk {old}. Its images are being checked."
    )
}

pub fn catalog_progress_text(progress: &IndexProgress) -> String {
    let IndexProgress {
        done,
        total,
        disks,
        paused,
        thumbnails,
    } = progress;
    if *thumbnails {
        return if *paused {
            format!("Making the catalog's thumbnails: paused at {done} of {total} images.")
        } else {
            format!("Making the catalog's thumbnails: {done} of {total} images.")
        };
    }
    match (paused, total, disks.is_empty()) {
        (true, 0, _) => "Updating the catalog: paused.".into(),
        (true, _, _) => format!("Updating the catalog: paused at {done} of {total} images."),
        (false, 0, _) => "Updating the catalog: listing the catalog folders.".into(),
        (false, _, true) => format!("Updating the catalog: {done} of {total} images."),
        (false, _, false) => {
            let disks = disks.join(" and ");
            format!("Updating the catalog: {done} of {total} images, reading {disks}.")
        }
    }
}

pub fn catalog_opening_text() -> &'static str {
    "Opening the catalog…"
}

pub fn catalog_opening_hover() -> &'static str {
    "The catalog is being opened."
}

pub fn catalog_status_text(progress: &IndexProgress) -> String {
    let IndexProgress {
        done,
        total,
        paused,
        thumbnails,
        ..
    } = progress;
    if *thumbnails {
        return if *paused {
            "Thumbnails: paused".into()
        } else {
            format!("Thumbnails: {done} of {total}")
        };
    }
    match (paused, total) {
        (true, _) => "Catalog: paused".into(),
        (false, 0) => "Catalog: listing".into(),
        (false, _) => format!("Catalog: {done} of {total}"),
    }
}

fn index_root_path(root: &IndexRoot) -> PathBuf {
    folder_on_letter(root.letter, &root.path)
}

pub fn catalog_root_not_found_text(root: &IndexRoot) -> String {
    let path = index_root_path(root);
    let path = path.display();
    format!("The catalog folder {path} was not found and was skipped.")
}

pub fn catalog_unreadable_folders_text(root: &IndexRoot, folders: &[String]) -> String {
    const LIMIT: usize = 20;
    let n = folders.len();
    let root = index_root_path(root);
    let root = root.display();
    let (listed, rest) = folders.split_at(n.min(LIMIT));
    let folders = listed.join(", ");
    let folders = folders.trim_end_matches('.');
    let more = rest.len();
    match (n, more) {
        (1, _) => {
            format!("RawStride could not read 1 folder in {root}; it was skipped: {folders}.")
        }
        (_, 0) => {
            format!("RawStride could not read {n} folders in {root}; they were skipped: {folders}.")
        }
        _ => format!(
            "RawStride could not read {n} folders in {root}; they were skipped: {folders}, and {more} more."
        ),
    }
}

pub fn catalog_disk_gone_text(root: &IndexRoot) -> String {
    let disk = root
        .label
        .clone()
        .unwrap_or_else(|| format!("{}:", root.letter));
    format!(
        "The disk {disk} was removed while the catalog was being updated. Its images are updated the next time it is connected and the catalog is updated."
    )
}

pub fn catalog_listing_failed_text(root: &IndexRoot, error: &str) -> String {
    let path = index_root_path(root);
    let path = path.display();
    let error = error.trim_end_matches('.');
    format!("The catalog folder {path} could not be read: {error}.")
}

pub fn catalog_reads_failed_text(root: &IndexRoot, error: &str) -> String {
    let path = index_root_path(root);
    let path = path.display();
    let error = error.trim_end_matches('.');
    format!(
        "The images in {path} could not be read for the catalog: {error}. They are read the next time the catalog is updated."
    )
}

pub fn catalog_unreadable_text(paths: &[PathBuf]) -> Vec<String> {
    const LIMIT: usize = 100;
    let n = paths.len();
    let summary = match n {
        1 => "1 image could not be read and is found in the catalog by its file name only.".into(),
        _ => format!(
            "{n} images could not be read and are found in the catalog by their file name only."
        ),
    };
    let mut lines = vec![summary];
    lines.extend(
        paths
            .iter()
            .take(LIMIT)
            .map(|path| path.display().to_string()),
    );
    match n.saturating_sub(LIMIT) {
        0 => {}
        1 => lines.push("and 1 more image".into()),
        more => lines.push(format!("and {more} more images")),
    }
    lines
}

pub fn catalog_index_notice_text(notice: IndexNotice) -> Vec<String> {
    let text = match notice {
        IndexNotice::RootNotFound { root } => catalog_root_not_found_text(&root),
        IndexNotice::UnreadableFolders { root, folders } => {
            catalog_unreadable_folders_text(&root, &folders)
        }
        IndexNotice::DiskGone { root } => catalog_disk_gone_text(&root),
        IndexNotice::ListingFailed { root, error } => catalog_listing_failed_text(&root, &error),
        IndexNotice::ReadsFailed { root, error } => catalog_reads_failed_text(&root, &error),
        IndexNotice::Unreadable { paths } => return catalog_unreadable_text(&paths),
        IndexNotice::WriteFailed(error) => catalog_write_error_text(&error),
        IndexNotice::ThumbnailsFailed { error } => catalog_thumbnails_failed_text(&error),
        IndexNotice::Finished => return Vec::new(),
    };
    vec![text]
}

pub fn catalog_counts_text(counts: &RootCounts) -> String {
    let RootCounts {
        images,
        missing,
        unreadable,
        ..
    } = counts;
    match (images, missing, unreadable) {
        (1, 0, 0) => "1 image".into(),
        (1, _, 0) => format!("1 image, {missing} missing"),
        (1, 0, _) => format!("1 image, {unreadable} could not be read"),
        (1, _, _) => format!("1 image, {missing} missing, {unreadable} could not be read"),
        (_, 0, 0) => format!("{images} images"),
        (_, _, 0) => format!("{images} images, {missing} missing"),
        (_, 0, _) => format!("{images} images, {unreadable} could not be read"),
        (_, _, _) => format!("{images} images, {missing} missing, {unreadable} could not be read"),
    }
}

pub fn catalog_state_text(state: &CatalogState) -> Option<String> {
    match state {
        CatalogState::Off | CatalogState::Opening | CatalogState::Open => None,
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

pub fn catalog_profiles_changed_text() -> String {
    "The editor profiles have changed. Choose Update Catalog in the Catalog menu to find the edit files and exports again.".into()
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

pub fn catalog_thumbnails_text(size: Option<u64>) -> String {
    match size {
        Some(bytes) => {
            let mb = bytes as f64 / 1_048_576.0;
            format!("Thumbnails: {mb:.1} MB")
        }
        None => "Thumbnails: none yet".into(),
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

pub fn catalog_thumbnails_failed_text(error: &CatalogError) -> String {
    let detail = match error {
        CatalogError::Thumbnails(detail) => detail.clone(),
        error => error.to_string(),
    };
    let detail = detail.trim_end_matches('.');
    format!(
        "The catalog's thumbnails could not be saved: {detail}. The catalog itself is not affected."
    )
}

pub fn month_name_text(month: u8) -> &'static str {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    MONTHS
        .get(usize::from(month).wrapping_sub(1))
        .copied()
        .unwrap_or_default()
}

pub fn catalog_tab_title_text(kind: &CatalogKind, search: &str) -> String {
    let search = search.trim();
    let title = match kind {
        CatalogKind::Search => "Catalog".to_owned(),
        CatalogKind::AllPhotos => "All Photos".to_owned(),
        CatalogKind::Month { year, month } => {
            let month = month_name_text(*month);
            format!("{month} {year}")
        }
        CatalogKind::Undated => "No Capture Date".to_owned(),
        CatalogKind::Folder { name, .. }
        | CatalogKind::Collection { name, .. }
        | CatalogKind::Group { name, .. } => name.clone(),
        CatalogKind::LastImport => "Last Import".to_owned(),
        CatalogKind::Missing => "Missing".to_owned(),
        CatalogKind::Unreadable => "Could Not Be Read".to_owned(),
    };
    if search.is_empty() {
        title
    } else {
        format!("{title}: {search}")
    }
}

pub fn catalog_folder_not_connected_text(name: &str) -> String {
    format!("{name} is on a disk that is not connected.")
}

pub fn catalog_no_folder_text() -> String {
    "The catalog cannot be used: the program's data folder was not found.".into()
}

pub fn catalog_search_hint_text() -> &'static str {
    "Type in the search box, or open Filter…, to search the catalog."
}

pub fn catalog_search_no_hits_text() -> &'static str {
    "No images in the catalog match the search."
}

/// A collection's tab without a search or a filter whose search has found nothing.
pub fn collection_no_match_text() -> &'static str {
    "No image in the catalog matches the collection's rules."
}

/// A group's tab without a search or a filter whose search has found nothing (ADR 0030 K-Q225):
/// the group holds `opened` collections that can be opened and `left_out` that cannot.
pub fn group_no_match_text(opened: usize, left_out: usize) -> &'static str {
    match (opened, left_out) {
        (0, 0) => "There are no collections in this group.",
        (0, _) => {
            "No collection in this group can be opened. A newer version of RawStride may have made them."
        }
        _ => "No image in the catalog matches the rules of any collection in this group.",
    }
}

/// Part of the status line of a group's tab (ADR 0030 K-Q225).
pub fn group_left_out_text(count: usize) -> String {
    if count == 1 {
        format!("{count} collection left out: it cannot be opened")
    } else {
        format!("{count} collections left out: they cannot be opened")
    }
}

pub fn catalog_searching_text() -> &'static str {
    "Searching the catalog…"
}

pub fn catalog_search_not_connected_text(count: u64) -> String {
    if count == 1 {
        format!("{count} image not shown: its disk is not connected")
    } else {
        format!("{count} images not shown: their disk is not connected")
    }
}

pub fn catalog_offline_listed_text(count: usize) -> String {
    if count == 1 {
        format!("{count} image on a disk not connected")
    } else {
        format!("{count} images on disks not connected")
    }
}

pub fn missing_cell_text() -> &'static str {
    "Missing"
}

pub fn offline_cell_text() -> &'static str {
    "Offline"
}

pub fn offline_folder_text(disk: &str, folder: &str) -> String {
    if folder.is_empty() {
        return disk.to_owned();
    }
    format!("{disk}: {folder}")
}

pub fn offline_image_text(kind: OfflineKind) -> &'static str {
    match kind {
        OfflineKind::NotConnected => "This image's disk is not connected.",
        OfflineKind::NotUnique => "This image's disk is not unique.",
    }
}

pub fn offline_no_thumbnail_text() -> &'static str {
    "No thumbnail."
}

pub fn missing_image_text(file_name: &str) -> String {
    format!("{file_name} was not found. It is marked Missing.")
}

pub fn missing_refused_text(file_name: &str) -> String {
    format!("{file_name} is marked Missing: its file was not found.")
}

pub fn missing_skipped_text(count: usize) -> String {
    if count == 1 {
        format!("{count} image skipped: its file was not found.")
    } else {
        format!("{count} images skipped: their files were not found.")
    }
}

/// A command worked on the connected images and left out `count` offline ones (ADR 0030 K-Q90).
pub fn offline_skipped_text(count: usize) -> String {
    if count == 1 {
        format!("{count} image skipped: its disk is not connected.")
    } else {
        format!("{count} images skipped: their disk is not connected.")
    }
}

/// A command had only offline images (ADR 0030 K-Q108).
pub fn volume_not_connected_text() -> &'static str {
    "Volume not connected."
}

pub fn catalog_missing_hits_text(count: u64) -> String {
    if count == 1 {
        format!("{count} image not shown: its file is missing")
    } else {
        format!("{count} images not shown: their file is missing")
    }
}

pub fn remove_missing_question_text(count: usize) -> String {
    let images = if count == 1 { "image" } else { "images" };
    format!(
        "Remove {count} missing {images} from the catalog? Nothing on the disk changes. This cannot be undone."
    )
}

pub fn removed_from_catalog_text(count: usize) -> String {
    match count {
        0 => "No images were removed from the catalog.".to_owned(),
        1 => "1 image removed from the catalog.".to_owned(),
        _ => format!("{count} images removed from the catalog."),
    }
}

pub fn catalog_search_updating_text() -> &'static str {
    "The catalog is being updated; the search may not find every image."
}

pub fn catalog_search_off_text() -> &'static str {
    "The catalog is turned off."
}

pub fn catalog_search_error_text(error: &CatalogError) -> String {
    format!("The search could not be run: {error}")
}

pub fn catalog_search_failed_text(error: &CatalogError) -> String {
    format!("The catalog search failed: {error}")
}

pub fn catalog_reading_marked_text(done: usize, total: usize) -> String {
    format!("Reading the ratings of the marked images: {done} of {total}.")
}

pub fn catalog_command_dropped_text() -> &'static str {
    "The search changed before the command could run. Try again."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_marked_command_texts_report_progress_and_a_changed_search() {
        assert_eq!(
            catalog_reading_marked_text(5000, 120000),
            "Reading the ratings of the marked images: 5000 of 120000."
        );
        assert_eq!(
            catalog_command_dropped_text(),
            "The search changed before the command could run. Try again."
        );
    }

    #[test]
    fn the_catalog_explains_how_to_update_links_after_profiles_change() {
        assert_eq!(
            catalog_profiles_changed_text(),
            "The editor profiles have changed. Choose Update Catalog in the Catalog menu to find the edit files and exports again.",
        );
    }

    #[test]
    fn volume_move_messages() {
        assert_eq!(
            catalog_text(CatalogText::MoveVolume),
            "This Volume Moved to…"
        );
        assert_eq!(
            catalog_text(CatalogText::MoveVolumeTitle),
            "Choose the New Disk"
        );
        assert_eq!(
            catalog_text(CatalogText::MoveVolumeConfirm),
            "Use This Disk"
        );
        assert_eq!(
            volume_move_refusal_text("Photos (F:)", VolumeMoveRefusal::SameDisk),
            "Photos (F:) is the same disk as before. Nothing was changed."
        );
        assert_eq!(
            volume_move_refusal_text("Photos (F:)", VolumeMoveRefusal::Held),
            "Photos (F:) already has catalog folders. Remove them in Settings, on the page Catalog, and try again."
        );
        assert_eq!(
            volume_checking_text("Photos (F:)"),
            "Looking for the catalog's images on Photos (F:)…"
        );
        assert_eq!(
            volume_none_found_text("E:", "E:"),
            "None of the catalog's images from the old disk E: were found on the new disk E:. Nothing was changed."
        );
        assert_eq!(
            volume_question_text(
                "Archive",
                "Photos (F:)",
                VolumeFound {
                    looked_for: 6,
                    found: 4
                }
            ),
            "RawStride looked for 6 of the catalog's images from the old disk Archive on the new disk Photos (F:) and found 4. Use the new disk for all the catalog folders of the old one? Images that are not in their folders there are marked Missing; a catalog folder that is not there is shown as not found. No files are moved or changed."
        );
        assert_eq!(
            volume_question_text(
                "E:",
                "E:",
                VolumeFound {
                    looked_for: 1,
                    found: 1
                }
            ),
            "RawStride looked for 1 of the catalog's images from the old disk E: on the new disk E: and found 1. Use the new disk for all the catalog folders of the old one? Images that are not in their folders there are marked Missing; a catalog folder that is not there is shown as not found. No files are moved or changed."
        );
        assert_eq!(
            volume_question_text(
                "E:",
                "E:",
                VolumeFound {
                    looked_for: 0,
                    found: 0
                }
            ),
            "The catalog has no images from the old disk E:. Use the new disk E: for its catalog folders? No files are moved or changed."
        );
        assert_eq!(
            volume_done_text("E:", "E:"),
            "The catalog now uses the new disk E: in place of the old disk E:. Its images are being checked."
        );
    }

    #[test]
    fn locate_folder_messages() {
        let folder = Path::new(r"E:\New");
        assert_eq!(
            catalog_being_updated_text(),
            "The catalog is being updated."
        );
        assert_eq!(
            locate_refusal_text(folder, &LocateRefusal::OtherDisk, 'E'),
            r"E:\New is on another disk. Pick a folder on the same disk."
        );
        let held = if cfg!(windows) {
            r"E:\New cannot be used: the catalog already holds E:\Existing."
        } else {
            r"E:\New cannot be used: the catalog already holds E:\/Existing."
        };
        assert_eq!(
            locate_refusal_text(folder, &LocateRefusal::Held("Existing".into()), 'E'),
            held
        );
        assert_eq!(
            locate_link_text(folder),
            r"E:\New is reached through a link, which the catalog does not follow. Pick the folder itself."
        );
        assert_eq!(
            locate_checking_text(folder),
            r"Looking for the catalog's images in E:\New…"
        );
        assert_eq!(
            locate_none_found_text(folder),
            r"None of the catalog's images were found in E:\New. Nothing was changed."
        );
        assert_eq!(
            locate_done_text(Path::new(r"E:\Old"), folder),
            r"The catalog folder E:\Old is now E:\New. Its images are being checked."
        );
    }

    #[test]
    fn catalog_thumbnails_size_or_none_yet() {
        assert_eq!(
            catalog_thumbnails_text(Some(1_572_864)),
            "Thumbnails: 1.5 MB"
        );
        assert_eq!(catalog_thumbnails_text(None), "Thumbnails: none yet");
    }

    #[test]
    fn catalog_tab_titles_include_the_kind_and_optional_search() {
        for (kind, title) in [
            (CatalogKind::Search, "Catalog"),
            (CatalogKind::AllPhotos, "All Photos"),
            (
                CatalogKind::Month {
                    year: 2024,
                    month: 3,
                },
                "March 2024",
            ),
            (CatalogKind::Undated, "No Capture Date"),
            (
                CatalogKind::Folder {
                    volume_key: "disk".into(),
                    folder: String::new(),
                    name: "Archive Disk".into(),
                },
                "Archive Disk",
            ),
            (CatalogKind::LastImport, "Last Import"),
            (CatalogKind::Missing, "Missing"),
            (CatalogKind::Unreadable, "Could Not Be Read"),
        ] {
            assert_eq!(catalog_tab_title_text(&kind, ""), title);
            assert_eq!(catalog_tab_title_text(&kind, "  "), title);
            assert_eq!(
                catalog_tab_title_text(&kind, "  osprey  "),
                format!("{title}: osprey")
            );
        }
    }

    #[test]
    fn catalog_month_names_cover_the_first_and_last_month() {
        assert_eq!(month_name_text(1), "January");
        assert_eq!(month_name_text(12), "December");
    }

    #[test]
    fn offline_folder_names_the_disk_and_omits_the_separator_at_its_top() {
        assert_eq!(
            offline_folder_text("Archive", r"2019\May"),
            r"Archive: 2019\May"
        );
        assert_eq!(offline_folder_text("Archive", ""), "Archive");
    }

    #[test]
    fn catalog_folder_not_connected_text_names_the_folder() {
        assert_eq!(
            catalog_folder_not_connected_text("Photos"),
            "Photos is on a disk that is not connected."
        );
    }

    #[test]
    fn missing_text_names_the_image_in_the_preview() {
        assert_eq!(missing_cell_text(), "Missing");
        assert_eq!(
            missing_image_text("fågel.jpg"),
            "fågel.jpg was not found. It is marked Missing."
        );
    }

    #[test]
    fn offline_text_names_the_cell_mark() {
        assert_eq!(offline_cell_text(), "Offline");
    }

    #[test]
    fn offline_loupe_text_explains_the_disk_and_thumbnail() {
        assert_eq!(
            offline_image_text(OfflineKind::NotConnected),
            "This image's disk is not connected."
        );
        assert_eq!(
            offline_image_text(OfflineKind::NotUnique),
            "This image's disk is not unique."
        );
        assert_eq!(offline_no_thumbnail_text(), "No thumbnail.");
    }

    #[test]
    fn missing_write_text_names_the_refused_image_or_counts_the_skipped_images() {
        assert_eq!(
            missing_refused_text("fågel.jpg"),
            "fågel.jpg is marked Missing: its file was not found."
        );
        assert_eq!(
            missing_skipped_text(1),
            "1 image skipped: its file was not found."
        );
        assert_eq!(
            missing_skipped_text(2),
            "2 images skipped: their files were not found."
        );
    }

    #[test]
    fn offline_command_texts_count_the_skipped_images_or_refuse() {
        assert_eq!(
            offline_skipped_text(1),
            "1 image skipped: its disk is not connected."
        );
        assert_eq!(
            offline_skipped_text(2),
            "2 images skipped: their disk is not connected."
        );
        assert_eq!(volume_not_connected_text(), "Volume not connected.");
    }

    fn root() -> IndexRoot {
        IndexRoot {
            volume_key: "volume".into(),
            label: None,
            letter: 'E',
            path: "Photos".into(),
        }
    }

    #[test]
    fn offline_listed_text_uses_singular_and_plural() {
        assert_eq!(
            catalog_offline_listed_text(1),
            "1 image on a disk not connected"
        );
        assert_eq!(
            catalog_offline_listed_text(12),
            "12 images on disks not connected"
        );
    }

    #[test]
    fn catalog_search_texts_cover_tab_states_counts_and_errors() {
        assert_eq!(
            catalog_search_hint_text(),
            "Type in the search box, or open Filter…, to search the catalog."
        );
        assert_eq!(
            catalog_search_no_hits_text(),
            "No images in the catalog match the search."
        );
        assert_eq!(catalog_searching_text(), "Searching the catalog…");
        assert_eq!(
            collection_no_match_text(),
            "No image in the catalog matches the collection's rules."
        );
        for (opened, left_out, text) in [
            (0, 0, "There are no collections in this group."),
            (
                0,
                2,
                "No collection in this group can be opened. A newer version of RawStride may have made them.",
            ),
            (
                1,
                2,
                "No image in the catalog matches the rules of any collection in this group.",
            ),
        ] {
            assert_eq!(group_no_match_text(opened, left_out), text);
        }
        assert_eq!(
            group_left_out_text(1),
            "1 collection left out: it cannot be opened"
        );
        assert_eq!(
            group_left_out_text(12),
            "12 collections left out: they cannot be opened"
        );
        assert_eq!(
            catalog_search_not_connected_text(1),
            "1 image not shown: its disk is not connected"
        );
        assert_eq!(
            catalog_search_not_connected_text(12),
            "12 images not shown: their disk is not connected"
        );
        assert_eq!(
            catalog_missing_hits_text(1),
            "1 image not shown: its file is missing"
        );
        assert_eq!(
            catalog_missing_hits_text(12),
            "12 images not shown: their file is missing"
        );
        assert_eq!(
            catalog_search_updating_text(),
            "The catalog is being updated; the search may not find every image."
        );
        assert_eq!(catalog_search_off_text(), "The catalog is turned off.");
        let error = CatalogError::NotACatalog;
        assert_eq!(
            catalog_search_error_text(&error),
            "The search could not be run: The file is not a RawStride catalog."
        );
        assert_eq!(
            catalog_search_failed_text(&error),
            "The catalog search failed: The file is not a RawStride catalog."
        );
    }

    #[test]
    fn catalog_index_text_describes_listing_reading_and_pausing() {
        assert_eq!(
            catalog_text(CatalogText::ReadAgainQuestion),
            "Read every image of the catalog folders again? For a large archive this takes hours. RawStride can be used meanwhile, and the reading can be paused in the Tasks list."
        );
        assert_eq!(catalog_text(CatalogText::ReadAgain), "Read Again");
        assert_eq!(catalog_text(CatalogText::Cancel), "Cancel");
        assert_eq!(catalog_text(CatalogText::Pause), "Pause");
        assert_eq!(catalog_text(CatalogText::Resume), "Resume");
        let mut progress = IndexProgress {
            done: 0,
            total: 0,
            disks: Vec::new(),
            paused: false,
            thumbnails: false,
        };
        assert_eq!(
            catalog_progress_text(&progress),
            "Updating the catalog: listing the catalog folders."
        );
        assert_eq!(catalog_status_text(&progress), "Catalog: listing");
        progress.paused = true;
        assert_eq!(
            catalog_progress_text(&progress),
            "Updating the catalog: paused."
        );
        assert_eq!(catalog_status_text(&progress), "Catalog: paused");
        for (done, total) in [(0, 1), (1, 1234), (1234, 1234)] {
            progress.done = done;
            progress.total = total;
            progress.paused = false;
            progress.disks.clear();
            assert_eq!(
                catalog_progress_text(&progress),
                format!("Updating the catalog: {done} of {total} images.")
            );
            assert_eq!(
                catalog_status_text(&progress),
                format!("Catalog: {done} of {total}")
            );
            progress.disks = vec!["Archive".into(), "F:".into()];
            assert_eq!(
                catalog_progress_text(&progress),
                format!("Updating the catalog: {done} of {total} images, reading Archive and F:.")
            );
            progress.paused = true;
            assert_eq!(
                catalog_progress_text(&progress),
                format!("Updating the catalog: paused at {done} of {total} images.")
            );
            assert_eq!(catalog_status_text(&progress), "Catalog: paused");
        }
    }

    #[test]
    fn catalog_thumbnail_progress_and_failure_text() {
        let mut progress = IndexProgress {
            done: 2,
            total: 17,
            disks: vec!["Archive".into()],
            paused: false,
            thumbnails: true,
        };
        assert_eq!(
            catalog_progress_text(&progress),
            "Making the catalog's thumbnails: 2 of 17 images."
        );
        assert_eq!(catalog_status_text(&progress), "Thumbnails: 2 of 17");
        progress.paused = true;
        assert_eq!(
            catalog_progress_text(&progress),
            "Making the catalog's thumbnails: paused at 2 of 17 images."
        );
        assert_eq!(catalog_status_text(&progress), "Thumbnails: paused");
        let error = CatalogError::Thumbnails("Access denied".into());
        assert_eq!(
            catalog_index_notice_text(IndexNotice::ThumbnailsFailed { error }),
            [
                "The catalog's thumbnails could not be saved: Access denied. The catalog itself is not affected."
            ]
        );
    }

    #[test]
    fn catalog_folder_errors_use_one_final_period_and_limit_the_folder_list() {
        let root = root();
        let path = folder_on_letter(root.letter, &root.path);
        let path = path.display();
        assert_eq!(
            catalog_root_not_found_text(&root),
            format!("The catalog folder {path} was not found and was skipped.")
        );
        assert_eq!(
            catalog_unreadable_folders_text(&root, &[]),
            format!("RawStride could not read 0 folders in {path}; they were skipped: .")
        );
        assert_eq!(
            catalog_unreadable_folders_text(&root, &["Summer.".into()]),
            format!("RawStride could not read 1 folder in {path}; it was skipped: Summer.")
        );
        let folders: Vec<_> = (1..=1234).map(|i| format!("Folder {i}")).collect();
        let first = folders[..20].join(", ");
        assert_eq!(
            catalog_unreadable_folders_text(&root, &folders),
            format!(
                "RawStride could not read 1234 folders in {path}; they were skipped: {first}, and 1214 more."
            )
        );
        assert_eq!(
            catalog_disk_gone_text(&root),
            "The disk E: was removed while the catalog was being updated. Its images are updated the next time it is connected and the catalog is updated."
        );
        assert_eq!(
            catalog_listing_failed_text(&root, "Access denied."),
            format!("The catalog folder {path} could not be read: Access denied.")
        );
        assert_eq!(
            catalog_reads_failed_text(&root, "Timed out."),
            format!(
                "The images in {path} could not be read for the catalog: Timed out. They are read the next time the catalog is updated."
            )
        );
        assert!(
            !catalog_write_error_text(&CatalogError::Damaged("failure.".into())).ends_with("..")
        );
    }

    #[test]
    fn catalog_unreadable_image_text_counts_and_caps_the_paths() {
        assert_eq!(
            catalog_unreadable_text(&[]),
            ["0 images could not be read and are found in the catalog by their file name only."]
        );
        let folder = index_root_path(&root());
        let path = folder.join("image.jpg");
        assert_eq!(
            catalog_unreadable_text(std::slice::from_ref(&path)),
            [
                "1 image could not be read and is found in the catalog by its file name only."
                    .into(),
                path.display().to_string()
            ]
        );
        let paths: Vec<_> = (1..=1234)
            .map(|i| folder.join(format!("{i}.jpg")))
            .collect();
        let lines = catalog_unreadable_text(&paths[..101]);
        assert_eq!(lines.len(), 102);
        assert_eq!(lines[100], paths[99].display().to_string());
        assert_eq!(lines[101], "and 1 more image");

        let lines = catalog_unreadable_text(&paths);
        assert_eq!(lines.len(), 102);
        assert_eq!(
            lines[0],
            "1234 images could not be read and are found in the catalog by their file name only."
        );
        assert_eq!(lines[100], paths[99].display().to_string());
        assert_eq!(lines[101], "and 1134 more images");
    }

    #[test]
    fn catalog_folder_counts_show_only_the_nonzero_details() {
        for (images, missing, unreadable, expected) in [
            (0, 0, 0, "0 images"),
            (1, 0, 0, "1 image"),
            (1234, 0, 0, "1234 images"),
            (1, 1, 0, "1 image, 1 missing"),
            (1234, 1234, 0, "1234 images, 1234 missing"),
            (1, 0, 1, "1 image, 1 could not be read"),
            (1234, 0, 1234, "1234 images, 1234 could not be read"),
            (1, 1, 1, "1 image, 1 missing, 1 could not be read"),
            (
                1234,
                1234,
                1234,
                "1234 images, 1234 missing, 1234 could not be read",
            ),
        ] {
            assert_eq!(
                catalog_counts_text(&RootCounts {
                    volume_key: "volume".into(),
                    path: "Photos".into(),
                    images,
                    missing,
                    unreadable
                }),
                expected
            );
        }
    }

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
    fn catalog_opening_is_a_status_and_not_an_error() {
        assert_eq!(catalog_opening_text(), "Opening the catalog…");
        assert_eq!(catalog_state_text(&CatalogState::Opening), None);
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
            (CatalogText::LocateFolder, "Locate Folder…"),
            (CatalogText::LocateFolderTitle, "Locate a Catalog Folder"),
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

    #[test]
    fn remove_missing_question_names_the_count() {
        assert_eq!(
            remove_missing_question_text(1),
            "Remove 1 missing image from the catalog? Nothing on the disk changes. This cannot be undone."
        );
        assert_eq!(
            remove_missing_question_text(3),
            "Remove 3 missing images from the catalog? Nothing on the disk changes. This cannot be undone."
        );
    }

    #[test]
    fn removing_a_folder_names_it_and_the_count() {
        assert_eq!(
            CatalogText::remove_folder_question("Sommar", 1),
            "Remove the folder Sommar from the catalog? 1 image in it or its subfolders goes with it. Nothing on the disk changes. This cannot be undone."
        );
        assert_eq!(
            CatalogText::remove_folder_question("Sommar", 3),
            "Remove the folder Sommar from the catalog? 3 images in it and its subfolders go with it. Nothing on the disk changes. This cannot be undone."
        );
        assert_eq!(
            CatalogText::folder_not_known_gone("Sommar"),
            "The folder Sommar could not be confirmed as gone from its disk. Nothing was removed from the catalog."
        );
    }

    #[test]
    fn remove_missing_result_names_the_committed_count() {
        assert_eq!(
            removed_from_catalog_text(0),
            "No images were removed from the catalog."
        );
        assert_eq!(
            removed_from_catalog_text(1),
            "1 image removed from the catalog."
        );
        assert_eq!(
            removed_from_catalog_text(3),
            "3 images removed from the catalog."
        );
    }
}
