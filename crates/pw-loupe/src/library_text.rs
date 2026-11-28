//! The texts of the library in the left column (ADR 0017 §2.1, U4, T135; rule 13): the sections'
//! headings, the right-click menus, the empty sections, the drives' names and the line of an
//! expand that failed. Each text is made here, whole; the drawing code in `main.rs` holds none of
//! them. Folder names and paths are data and are shown as they are; the one template that joins
//! them is [`folder_list_name_text`], a folder in Favourites or Recent with its parents (T164).

use std::io;

use crate::shell::KeyChord;
use crate::shell_text::key_text;

/// A fixed text of the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryText {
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
        LibraryText::Folders => "Folders",
        LibraryText::Favourites => "Favourites",
        LibraryText::Recent => "Recent",
        LibraryText::Expand => "+",
        LibraryText::Collapse => "−",
        LibraryText::More => "…",
        LibraryText::Refresh => "Refresh",
        LibraryText::RefreshHover => "Read the drives again (F5)",
        LibraryText::AddToFavourites => "Add to Favourites",
        LibraryText::RemoveFromFavourites => "Remove from Favourites",
        LibraryText::ClearRecent => "Clear Recent Folders",
        LibraryText::NoFavourites => "Right-click a folder to add it.",
        LibraryText::NoRecent => "No folders opened yet.",
        LibraryText::FolderNotFound => "Folder not found",
    }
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
    fn every_fixed_text_of_the_library() {
        let texts = [
            (LibraryText::Folders, "Folders"),
            (LibraryText::Favourites, "Favourites"),
            (LibraryText::Recent, "Recent"),
            (LibraryText::Expand, "+"),
            (LibraryText::Collapse, "−"),
            (LibraryText::More, "…"),
            (LibraryText::Refresh, "Refresh"),
            (LibraryText::RefreshHover, "Read the drives again (F5)"),
            (LibraryText::AddToFavourites, "Add to Favourites"),
            (LibraryText::RemoveFromFavourites, "Remove from Favourites"),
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
