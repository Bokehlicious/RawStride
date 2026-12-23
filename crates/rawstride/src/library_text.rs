//! The texts of the library in the left column (ADR 0017 §2.1, U4, T135; rule 13): the sections'
//! headings, the right-click menus, the empty sections, the drives' names and the line of an
//! expand that failed. Each text is made here, whole; the drawing code in `main.rs` holds none of
//! them. Folder names and paths are data and are shown as they are; the one template that joins
//! them is [`folder_list_name_text`], a folder in Favourites or Recent with its parents (T164).

use std::io;
use std::path::Path;

pub use crate::catalog_text::catalog_opening_hover;
use crate::catalog_text::{catalog_disk_text, month_name_text};
use crate::catalog_volumes::RootState;
use crate::shell::KeyChord;
use crate::shell_text::key_text;
use crate::smart_collections::CollectionError;

/// A fixed text of the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryText {
    Catalog,
    CatalogRefreshHover,
    /// The smart collections' section heading (ADR 0030 K-Q179).
    Collections,
    /// The empty Collections section.
    NoCollections,
    /// The hover text of a collection that cannot be opened.
    CollectionUnavailable,
    /// The folder tree's section heading.
    Folders,
    /// The favourites' section heading.
    Favourites,
    /// The recent folders' section heading.
    Recent,
    /// The section band's controls.
    Expand,
    Collapse,
    More,
    /// The menu item that reads the drives again, and its hover text.
    Refresh,
    RefreshHover,
    /// The right-click menu of a folder in the tree, of a folder tab and the File menu item.
    AddToFavourites,
    /// The right-click menu of a favourite.
    RemoveFromFavourites,
    /// The right-click menu of the Recent section.
    ClearRecent,
    /// The empty Favourites section.
    NoFavourites,
    /// The empty Recent section.
    NoRecent,
    /// The hover text of a favourite or a recent folder that no longer exists.
    FolderNotFound,
}

/// The text of `text`.
pub fn library_text(text: LibraryText) -> &'static str {
    match text {
        LibraryText::Catalog => "Catalog",
        LibraryText::CatalogRefreshHover => "Read the catalog again",
        LibraryText::Collections => "Collections",
        LibraryText::NoCollections => "There are no collections yet.",
        LibraryText::CollectionUnavailable => {
            "This collection cannot be opened. A newer version of RawStride may have made it."
        }
        LibraryText::Folders => "Folders",
        LibraryText::Favourites => "Favorites",
        LibraryText::Recent => "Recent",
        LibraryText::Expand => "+",
        LibraryText::Collapse => "−",
        LibraryText::More => "…",
        LibraryText::Refresh => "Refresh",
        LibraryText::RefreshHover => "Read the drives again (F5)",
        LibraryText::AddToFavourites => "Add to Favorites",
        LibraryText::RemoveFromFavourites => "Remove from Favorites",
        LibraryText::ClearRecent => "Clear Recent Folders",
        LibraryText::NoFavourites => "Right-click a folder to add it.",
        LibraryText::NoRecent => "No folders opened yet.",
        LibraryText::FolderNotFound => "Folder not found",
    }
}

#[derive(Debug)]
pub(crate) enum CatalogRowText<'a> {
    AllPhotos,
    Year(i32),
    Month(u8),
    Undated,
    LastImport,
    Missing(u64),
    Unreadable(u64),
    Disk(&'a str, &'a RootState, bool),
}

pub(crate) fn catalog_row_text(text: CatalogRowText<'_>) -> String {
    match text {
        CatalogRowText::AllPhotos => "All Photos".into(),
        CatalogRowText::Year(year) => year.to_string(),
        CatalogRowText::Month(month) => month_name_text(month).into(),
        CatalogRowText::Undated => "No Capture Date".into(),
        CatalogRowText::LastImport => "Last Import".into(),
        CatalogRowText::Missing(count) => {
            let count = catalog_count_text(count);
            format!("Missing ({count})")
        }
        CatalogRowText::Unreadable(count) => {
            let count = catalog_count_text(count);
            format!("Could Not Be Read ({count})")
        }
        CatalogRowText::Disk(_, RootState::Connected(letter), false) => {
            drive_text(*letter, None, true)
        }
        CatalogRowText::Disk(name, state, _) => catalog_disk_text(name, state),
    }
}

fn catalog_count_text(count: u64) -> String {
    let digits = count.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.bytes().enumerate() {
        if index != 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(char::from(digit));
    }
    grouped
}

pub(crate) fn catalog_library_disk_name(
    label: Option<&str>,
    letter: Option<char>,
    volume_key: &str,
) -> String {
    match (label.filter(|label| !label.is_empty()), letter) {
        (Some(label), _) => label.to_owned(),
        (None, Some(letter)) => format!("{letter}:"),
        (None, None) => volume_key.to_owned(),
    }
}

pub(crate) fn catalog_folder_row_text(path: &str, disk: &str, not_found: bool) -> String {
    let name = path
        .rsplit('\\')
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(disk);
    if not_found {
        format!("{name} (not found)")
    } else {
        name.to_owned()
    }
}

/// A collection's row: its name, and that it cannot be opened when its rules are not known
/// (ADR 0030 §5.10).
pub fn collection_row_text(name: &str, can_open: bool) -> String {
    if can_open {
        name.to_owned()
    } else {
        format!("{name} (cannot be opened)")
    }
}

/// The row of a collection whose number of images is known (ADR 0030 K-Q186).
pub fn collection_number_row_text(name: &str, images: u64) -> String {
    let images = catalog_count_text(images);
    format!("{name} ({images})")
}

/// The Collections section when the file at `path` could not be read (ADR 0030 K-Q208). The
/// system's own message is not shown, as in `expand_error_text`.
pub fn collections_error_text(path: Option<&Path>, error: &CollectionError) -> String {
    let Some(path) = path else {
        return "The collections cannot be used: the program's data folder was not found."
            .to_owned();
    };
    let path = path.display();
    let reason = match error {
        CollectionError::EmptyFile => "it is empty".to_owned(),
        CollectionError::Json(error) => {
            let (line, column) = (error.line(), error.column());
            format!("it is not valid JSON at line {line}, column {column}")
        }
        CollectionError::InvalidFile => "it is not a file of collections".to_owned(),
        CollectionError::InvalidId => "a collection in it has no valid id".to_owned(),
        CollectionError::DuplicateId => "two collections in it have the same id".to_owned(),
        CollectionError::InvalidName => "a collection in it has no valid name".to_owned(),
        CollectionError::Read(error) => match (error.kind(), error.raw_os_error()) {
            (io::ErrorKind::PermissionDenied, _) => "no access to it".to_owned(),
            (_, Some(code)) => format!("error {code}"),
            (_, None) => "it cannot be opened".to_owned(),
        },
        _ => "it cannot be used".to_owned(),
    };
    format!(
        "The collections could not be read from {path}: {reason}. Mend the file or move it away, then start RawStride again."
    )
}

/// The hover text of the library's Refresh item with the key the key map gives Reload Folder,
/// which reads the drives again while the pointer is over the left column (ADR 0017 U4-Q1, U8-Q8,
/// T280): "Read the drives again (F5)" with the key given, without the parentheses when it has no
/// key.
pub fn refresh_hover_text(key: Option<KeyChord>) -> String {
    match key {
        Some(chord) => {
            let key = key_text(chord);
            format!("Read the drives again ({key})")
        }
        None => "Read the drives again".to_string(),
    }
}

/// A drive in the tree: "{label} ({letter}:)", "{letter}:" without a label, and
/// "{letter}: (no disk)" for an empty card reader or DVD drive.
pub fn drive_text(letter: char, label: Option<&str>, has_disk: bool) -> String {
    match (has_disk, label) {
        (false, _) => format!("{letter}: (no disk)"),
        (true, Some(label)) => format!("{label} ({letter}:)"),
        (true, None) => format!("{letter}:"),
    }
}

/// A folder in Favourites or Recent whose name another folder of the list has too, with as many
/// of its parent folders as make the names differ (ADR 0017 U4-Q8): "{name} ({parents})", for
/// example "2025-07-25 (import\2025)".
pub fn folder_list_name_text(name: &str, parents: &str) -> String {
    format!("{name} ({parents})")
}

/// The greyed line under a folder whose subfolders could not be read. The system's own message
/// is not shown: it is in the system's language, not the program's (GR14).
pub fn expand_error_text(error: &io::Error) -> String {
    match (error.kind(), error.raw_os_error()) {
        (io::ErrorKind::PermissionDenied, _) => "No access to this folder".to_string(),
        (io::ErrorKind::NotFound, _) => "Folder not found".to_string(),
        (_, Some(code)) => format!("Cannot read this folder (error {code})"),
        (_, None) => "Cannot read this folder".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connected_disk_without_a_label_shows_only_its_letter() {
        assert_eq!(
            catalog_row_text(CatalogRowText::Disk(
                "D:",
                &RootState::Connected('D'),
                false
            )),
            "D:"
        );
    }

    #[test]
    fn every_fixed_text_of_the_library() {
        let texts = [
            (LibraryText::Folders, "Folders"),
            (LibraryText::Favourites, "Favorites"),
            (LibraryText::Recent, "Recent"),
            (LibraryText::Expand, "+"),
            (LibraryText::Collapse, "−"),
            (LibraryText::More, "…"),
            (LibraryText::Refresh, "Refresh"),
            (LibraryText::RefreshHover, "Read the drives again (F5)"),
            (LibraryText::AddToFavourites, "Add to Favorites"),
            (LibraryText::RemoveFromFavourites, "Remove from Favorites"),
            (LibraryText::ClearRecent, "Clear Recent Folders"),
            (LibraryText::NoFavourites, "Right-click a folder to add it."),
            (LibraryText::NoRecent, "No folders opened yet."),
            (LibraryText::FolderNotFound, "Folder not found"),
        ];
        for (text, expected) in texts {
            assert_eq!(library_text(text), expected, "{text:?}");
        }
    }

    #[test]
    fn catalog_library_labels_use_english_months_and_group_counts() {
        use CatalogRowText as Text;

        assert_eq!(library_text(LibraryText::Catalog), "Catalog");
        assert_eq!(
            library_text(LibraryText::CatalogRefreshHover),
            "Read the catalog again"
        );
        for (text, expected) in [
            (Text::AllPhotos, "All Photos"),
            (Text::Year(2026), "2026"),
            (Text::Month(1), "January"),
            (Text::Month(12), "December"),
            (Text::Undated, "No Capture Date"),
            (Text::LastImport, "Last Import"),
            (Text::Missing(0), "Missing (0)"),
            (Text::Missing(1), "Missing (1)"),
            (Text::Missing(1234), "Missing (1,234)"),
            (Text::Unreadable(0), "Could Not Be Read (0)"),
            (Text::Unreadable(1), "Could Not Be Read (1)"),
            (Text::Unreadable(1234), "Could Not Be Read (1,234)"),
            (
                Text::Disk("Archive", &RootState::Connected('E'), true),
                "Archive (on E:)",
            ),
        ] {
            assert_eq!(catalog_row_text(text), expected);
        }
        assert_eq!(
            catalog_folder_row_text(r"Archive\Photos", "Disk", false),
            "Photos"
        );
        assert_eq!(
            catalog_folder_row_text(r"Archive\Photos", "Disk", true),
            "Photos (not found)"
        );
        assert_eq!(catalog_folder_row_text("", "Disk", false), "Disk");
        assert_eq!(
            catalog_library_disk_name(Some("Disk"), Some('E'), "key"),
            "Disk"
        );
        assert_eq!(catalog_library_disk_name(None, Some('E'), "key"), "E:");
    }

    #[test]
    fn the_collections_section_has_its_own_texts() {
        for (text, expected) in [
            (LibraryText::Collections, "Collections"),
            (LibraryText::NoCollections, "There are no collections yet."),
            (
                LibraryText::CollectionUnavailable,
                "This collection cannot be opened. A newer version of RawStride may have made it.",
            ),
        ] {
            assert_eq!(library_text(text), expected);
        }
        assert_eq!(collection_row_text("Osprey", true), "Osprey");
        assert_eq!(
            collection_row_text("Osprey", false),
            "Osprey (cannot be opened)"
        );
        for (images, expected) in [
            (0, "Osprey (0)"),
            (999, "Osprey (999)"),
            (1234, "Osprey (1,234)"),
            (1_234_567, "Osprey (1,234,567)"),
        ] {
            assert_eq!(collection_number_row_text("Osprey", images), expected);
        }
    }

    #[test]
    fn an_unreadable_file_of_collections_is_named_with_the_reason_and_what_to_do() {
        let path = Path::new("smart-collections.json");
        let json = serde_json::from_str::<serde_json::Value>("{\n?").unwrap_err();
        for (error, reason) in [
            (CollectionError::EmptyFile, "it is empty"),
            (
                CollectionError::Json(json),
                "it is not valid JSON at line 2, column 1",
            ),
            (
                CollectionError::InvalidFile,
                "it is not a file of collections",
            ),
            (
                CollectionError::InvalidId,
                "a collection in it has no valid id",
            ),
            (
                CollectionError::DuplicateId,
                "two collections in it have the same id",
            ),
            (
                CollectionError::InvalidName,
                "a collection in it has no valid name",
            ),
            (
                CollectionError::Read(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Åtkomst nekad.",
                )),
                "no access to it",
            ),
            (
                CollectionError::Read(io::Error::from_raw_os_error(1117)),
                "error 1117",
            ),
        ] {
            assert_eq!(
                collections_error_text(Some(path), &error),
                format!(
                    "The collections could not be read from smart-collections.json: {reason}. Mend the file or move it away, then start RawStride again."
                )
            );
        }
        assert_eq!(
            collections_error_text(None, &CollectionError::NoLocalAppData),
            "The collections cannot be used: the program's data folder was not found."
        );
    }

    #[test]
    fn a_drive_is_named_by_its_label_and_letter_without_a_label_or_without_a_disk() {
        assert_eq!(drive_text('C', Some("System"), true), "System (C:)");
        assert_eq!(drive_text('D', None, true), "D:");
        assert_eq!(drive_text('E', None, false), "E: (no disk)");
        // A label left from an earlier disk is not shown when there is none now.
        assert_eq!(drive_text('E', Some("CARD"), false), "E: (no disk)");
    }

    #[test]
    fn a_folder_in_a_list_is_named_with_its_parents() {
        assert_eq!(
            folder_list_name_text("2025-07-25", r"import\2025"),
            r"2025-07-25 (import\2025)"
        );
    }

    #[test]
    fn an_expand_error_gives_an_english_reason_without_the_system_message() {
        let denied = io::Error::new(io::ErrorKind::PermissionDenied, "Åtkomst nekad.");
        assert_eq!(expand_error_text(&denied), "No access to this folder");
        let gone = io::Error::new(io::ErrorKind::NotFound, "Det går inte att hitta sökvägen.");
        assert_eq!(expand_error_text(&gone), "Folder not found");
        let other = io::Error::from_raw_os_error(1117);
        assert_eq!(
            expand_error_text(&other),
            "Cannot read this folder (error 1117)"
        );
        let plain = io::Error::other("anything");
        assert_eq!(expand_error_text(&plain), "Cannot read this folder");
    }

    /// The Refresh hover text shows the key map's key of Reload Folder (T280): the default key
    /// gives today's text, a moved key is shown, no key leaves out the parentheses.
    #[test]
    fn the_refresh_hover_text_shows_the_maps_key() {
        use crate::keymap::{KeyAction, KeyMap};
        let default = KeyMap::default().first_key(KeyAction::ReloadFolder);
        assert_eq!(
            refresh_hover_text(default),
            library_text(LibraryText::RefreshHover)
        );
        let ctrl_r = KeyChord {
            key: egui::Key::R,
            ctrl: true,
            shift: false,
            alt: false,
        };
        assert_eq!(
            refresh_hover_text(Some(ctrl_r)),
            "Read the drives again (Ctrl+R)"
        );
        assert_eq!(refresh_hover_text(None), "Read the drives again");
    }
}
