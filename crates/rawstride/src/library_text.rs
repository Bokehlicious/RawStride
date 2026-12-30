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
use crate::collection_window::{MoveBlocked, SaveBlocked, TabBlocked};
use crate::shell::KeyChord;
use crate::shell_text::key_text;
use crate::smart_collections::CollectionError;
use rawstride_core::smart_collection::Match;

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
    /// The plus sign on the heading of Collections, its hover text and its menu (ADR 0030 K-Q180,
    /// K-Q190).
    AddCollection,
    AddCollectionHover,
    NewCollection,
    NewGroup,
    /// The right-click menu of a collection (ADR 0030 K-Q181, K-Q185).
    EditCollection,
    RemoveCollection,
    /// The right-click menu of a group of collections (ADR 0030 K-Q192, K-Q223).
    RenameGroup,
    RemoveGroup,
    /// In the right-click menu of a collection and of a group (ADR 0030 K-Q190).
    MoveToGroup,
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
        LibraryText::AddCollection => "+",
        LibraryText::AddCollectionHover => "New Smart Collection or Group",
        LibraryText::NewCollection => "New Smart Collection…",
        LibraryText::NewGroup => "New Group…",
        LibraryText::EditCollection => "Edit…",
        LibraryText::RemoveCollection => "Remove…",
        LibraryText::RenameGroup => "Rename…",
        LibraryText::RemoveGroup => "Remove…",
        LibraryText::MoveToGroup => "Move to Group…",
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
        CollectionError::InvalidGroups => "the groups in it are not a list".to_owned(),
        CollectionError::InvalidGroupId => "a group in it has no valid id".to_owned(),
        CollectionError::DuplicateGroupId => {
            "a group in it has the same id as another group or a collection".to_owned()
        }
        CollectionError::InvalidGroupName => "a group in it has no valid name".to_owned(),
        CollectionError::InvalidPlace => {
            "the place of a collection or a group in it is not valid".to_owned()
        }
        CollectionError::DuplicatePlace => "a collection in it has two places".to_owned(),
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

/// A fixed text of the windows that make, edit or move a collection or a group (ADR 0030 K-Q180,
/// K-Q190, K-Q223).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionText {
    NewTitle,
    EditTitle,
    NewGroupTitle,
    RenameGroupTitle,
    /// The window of Move to Group… and its button.
    MoveTitle,
    Move,
    Name,
    /// The field with the group that a collection or a group is in, its button, the list of the
    /// groups that the button opens, and what stands for no group (ADR 0030 K-Q228).
    Group,
    ChooseGroup,
    GroupsTitle,
    TopLevel,
    Match,
    AddRule,
    /// The button of a Folder rule, and the list of the catalog's folders that it opens.
    ChooseFolder,
    FoldersTitle,
    FoldersAbout,
    NoFolders,
    Choose,
    /// The hover text of the greyed button.
    FoldersNotRead,
    /// Beside the folder of a rule (ADR 0030 K-Q207).
    FolderNotFound,
    /// In a window opened from the tab of a folder that the catalog does not have (ADR 0030 K-Q221).
    TabFolderNotInCatalog,
    /// The dialog of `collection_folders_lost_text` as the program closes (ADR 0030 K-Q218).
    UnsavedAtExitTitle,
    Save,
}

pub fn collection_text(text: CollectionText) -> &'static str {
    match text {
        CollectionText::NewTitle => "New Collection",
        CollectionText::EditTitle => "Edit Collection",
        CollectionText::NewGroupTitle => "New Group",
        CollectionText::RenameGroupTitle => "Rename Group",
        CollectionText::MoveTitle => "Move to Group",
        CollectionText::Move => "Move",
        CollectionText::Name => "Name",
        CollectionText::Group => "Group",
        CollectionText::ChooseGroup => "Choose Group…",
        CollectionText::GroupsTitle => "Choose Group",
        CollectionText::TopLevel => "Top Level",
        CollectionText::Match => "Match",
        CollectionText::AddRule => "Add Rule",
        CollectionText::ChooseFolder => "Choose Folder…",
        CollectionText::FoldersTitle => "Choose Folder",
        CollectionText::FoldersAbout => {
            "The rule finds the images in the folder and its subfolders. A disk stands for everything on it."
        }
        CollectionText::NoFolders => "The catalog has no folders yet.",
        CollectionText::Choose => "Choose",
        CollectionText::FoldersNotRead => "The catalog's folders have not been read yet.",
        CollectionText::FolderNotFound => "Folder not found",
        CollectionText::TabFolderNotInCatalog => {
            "This folder is not in the catalog, so its images will not be found."
        }
        CollectionText::UnsavedAtExitTitle => "Collections Not Saved",
        CollectionText::Save => "Save",
    }
}

/// How many of the rules an image must match.
pub fn match_text(mode: Match) -> &'static str {
    match mode {
        Match::All => "All of the rules",
        Match::Any => "Any of the rules",
        Match::None => "None of the rules",
    }
}

/// The folder of a rule on a disk that does not give it a full path now.
pub fn folder_rule_text(folder: &str, disk: &str) -> String {
    format!("{folder} on {disk}")
}

/// A group after those above it, `names` from the top one; Top Level without any. Of many, those in
/// the middle are left out.
pub fn group_path_text(names: &[&str]) -> String {
    const FIRST: usize = 2;
    const LAST: usize = 4;
    match names {
        [] => collection_text(CollectionText::TopLevel).to_owned(),
        [first @ .., _, _, _, _] if first.len() > FIRST => {
            let first = names.get(..FIRST).unwrap_or_default().join(" › ");
            let last = names.get(names.len() - LAST..).unwrap_or_default();
            let last = last.join(" › ");
            format!("{first} › … › {last}")
        }
        names => names.join(" › "),
    }
}

/// A collection or a group whose name another one has too, with the group it is in (ADR 0030
/// K-Q191); `groups` as `group_path_text` takes them.
pub fn collection_in_group_text(name: &str, groups: &[&str]) -> String {
    if groups.is_empty() {
        format!("{name} (at Top Level)")
    } else {
        let path = group_path_text(groups);
        format!("{name} (in {path})")
    }
}

/// Why Save is greyed in the window of a collection or a group.
pub fn collection_blocked_text(blocked: SaveBlocked) -> &'static str {
    match blocked {
        SaveBlocked::Gone => {
            "This collection is no longer in the file of collections, so the changes cannot be saved. Close this window."
        }
        SaveBlocked::Changed => {
            "This collection has been changed in the file of collections since this window was opened, so nothing can be saved here. Close this window and choose Edit… again."
        }
        SaveBlocked::GroupGone => {
            "This group is no longer in the file of collections, so its name cannot be saved. Close this window."
        }
        SaveBlocked::GroupChanged => {
            "This group has been changed in the file of collections since this window was opened, so nothing can be saved here. Close this window and choose Rename… again."
        }
        SaveBlocked::PlaceGone => {
            "The chosen group is no longer in the file of collections. Choose the group again."
        }
        SaveBlocked::PlaceChanged => {
            "The chosen group, or one above it, has been changed in the file of collections since it was chosen. Choose the group again."
        }
        SaveBlocked::EmptyName => "Enter a name.",
        SaveBlocked::NameInUse => "Another collection already has this name.",
        SaveBlocked::GroupNameInUse => "Another group in the same place already has this name.",
        SaveBlocked::NoRules => "Add at least one rule.",
        SaveBlocked::Incomplete => "A rule is not complete.",
    }
}

/// The line above the groups in the window of Move to Group… on a collection.
pub fn move_collection_text(name: &str) -> String {
    format!("Choose where to move the collection {name}.")
}

/// `move_collection_text` for a group.
pub fn move_group_text(name: &str) -> String {
    format!("Choose where to move the group {name} with everything in it.")
}

/// Why Move is greyed in the window of Move to Group…; `None` where what is moved is already.
pub fn move_blocked_text(blocked: MoveBlocked) -> Option<&'static str> {
    Some(match blocked {
        MoveBlocked::Here => return None,
        MoveBlocked::Gone => {
            "This collection is no longer in the file of collections, so it cannot be moved. Close this window."
        }
        MoveBlocked::Changed => {
            "This collection has been changed in the file of collections since this window was opened, so it cannot be moved here. Close this window and choose Move to Group… again."
        }
        MoveBlocked::GroupGone => {
            "This group is no longer in the file of collections, so it cannot be moved. Close this window."
        }
        MoveBlocked::GroupChanged => {
            "This group has been changed in the file of collections since this window was opened, so it cannot be moved here. Close this window and choose Move to Group… again."
        }
        MoveBlocked::Place(blocked) => collection_blocked_text(blocked),
        MoveBlocked::IntoItself => "A group cannot be moved into itself or into a group in it.",
        MoveBlocked::NameInUse => "Another collection there already has this name.",
        MoveBlocked::GroupNameInUse => "Another group there already has this name.",
    })
}

/// Why Move is greyed while the catalog is not open in this window (ADR 0030 K-Q217).
pub fn move_catalog_closed_text() -> &'static str {
    "Nothing can be moved while the catalog is not open here. Close this window and turn the catalog on in Settings, or start RawStride again."
}

/// A collection that could not be moved to a group, as `collection_save_error_text`.
pub fn collection_move_error_text(error: &CollectionError) -> String {
    match error {
        CollectionError::FileChanged => "The collection could not be moved: another program has changed the file of collections. Close this window, then turn the catalog off and on in Settings, or start RawStride again.".to_owned(),
        error => {
            let reason = collection_write_reason(error);
            format!("The collection could not be moved: {reason}.")
        }
    }
}

/// `collection_move_error_text` for a group.
pub fn group_move_error_text(error: &CollectionError) -> String {
    match error {
        CollectionError::FileChanged => "The group could not be moved: another program has changed the file of collections. Close this window, then turn the catalog off and on in Settings, or start RawStride again.".to_owned(),
        error => {
            let reason = collection_write_reason(error);
            format!("The group could not be moved: {reason}.")
        }
    }
}

/// Why Save as Smart Collection… is greyed in the active tab (ADR 0030 K-Q183).
pub fn tab_blocked_text(blocked: TabBlocked) -> &'static str {
    match blocked {
        TabBlocked::CatalogClosed => {
            "A collection needs the catalog, which is not open here. See Catalog in Settings."
        }
        TabBlocked::EmptyTab => "This tab shows no folder and nothing from the catalog.",
        TabBlocked::NoRule => {
            "Last Import, Missing, Could Not Be Read and No Capture Date cannot be saved as a collection, since no rule describes them."
        }
        TabBlocked::CollectionGone => "This tab's collection has been removed.",
        TabBlocked::CollectionUnavailable => {
            "The rules of this tab's collection cannot be read. A newer version of RawStride may have changed them."
        }
        TabBlocked::Filtered => {
            "This tab's collection matches any or none of its rules, so the tab's own search and filter cannot be added to it. Choose Show All to save the collection's rules alone."
        }
        TabBlocked::Group => {
            "This tab shows a group of collections. It cannot be saved as a collection, since no list of rules describes several collections."
        }
    }
}

/// Why Save is greyed while the catalog is not open in this window (ADR 0030 K-Q217).
pub fn collection_catalog_closed_text() -> &'static str {
    "The collection cannot be saved while the catalog is not open here. Close this window and turn the catalog on in Settings, or start RawStride again. What was typed here is then lost."
}

/// `collection_catalog_closed_text` for a group.
pub fn group_catalog_closed_text() -> &'static str {
    "The group cannot be saved while the catalog is not open here. Close this window and turn the catalog on in Settings, or start RawStride again. What was typed here is then lost."
}

/// `collection_save_error_text` for a group.
pub fn group_save_error_text(error: &CollectionError) -> String {
    match error {
        CollectionError::FileChanged => "The group could not be saved: another program has changed the file of collections. Close this window, then turn the catalog off and on in Settings, or start RawStride again. What was typed here is then lost.".to_owned(),
        error => {
            let reason = collection_write_reason(error);
            format!("The group could not be saved: {reason}.")
        }
    }
}

/// A collection that could not be saved. The system's own message is not shown, as in
/// `expand_error_text`.
pub fn collection_save_error_text(error: &CollectionError) -> String {
    match error {
        CollectionError::FileChanged => "The collection could not be saved: another program has changed the file of collections. Close this window, then turn the catalog off and on in Settings, or start RawStride again. What was typed here is then lost.".to_owned(),
        error => {
            let reason = collection_write_reason(error);
            format!("The collection could not be saved: {reason}.")
        }
    }
}

/// The question of Remove… on a collection (ADR 0030 K-Q185).
pub fn remove_collection_question_text(name: &str) -> String {
    format!(
        "Remove the collection {name}? Only its name and rules are removed. No image is removed. This cannot be undone."
    )
}

/// A collection that could not be removed.
pub fn collection_remove_error_text(name: &str, error: &CollectionError) -> String {
    match error {
        CollectionError::FileChanged => format!(
            "The collection {name} was not removed: another program has changed the file of collections. Turn the catalog off and on in Settings, or start RawStride again."
        ),
        error => {
            let reason = collection_write_reason(error);
            format!("The collection {name} was not removed: {reason}.")
        }
    }
}

/// A collection that is gone from the file, or is another there, since its question was asked.
pub fn collection_remove_changed_text(name: &str) -> String {
    format!(
        "The collection {name} was not removed: it has been changed or removed in the file of collections."
    )
}

/// The question of Remove… on a group (ADR 0030 K-Q192); `empty` when it holds nothing.
pub fn remove_group_question_text(name: &str, empty: bool) -> String {
    if empty {
        format!("Remove the group {name}? No image is removed.")
    } else {
        format!(
            "Remove the group {name}? The collections and groups in it are kept and move up one level. No image is removed."
        )
    }
}

/// A group that could not be removed.
pub fn group_remove_error_text(name: &str, error: &CollectionError) -> String {
    match error {
        CollectionError::FileChanged => format!(
            "The group {name} was not removed: another program has changed the file of collections. Turn the catalog off and on in Settings, or start RawStride again."
        ),
        error => {
            let reason = collection_write_reason(error);
            format!("The group {name} was not removed: {reason}.")
        }
    }
}

/// A group that is gone from the file, or is another there or lies under another one, since its
/// question was asked.
pub fn group_remove_changed_text(name: &str) -> String {
    format!(
        "The group {name} was not removed: it, or a group above it, has been changed or removed in the file of collections."
    )
}

/// The collections in a text, at most twenty of them.
fn collection_names_text(names: &[String]) -> String {
    const LIMIT: usize = 20;
    match names.get(..LIMIT) {
        Some(first) if names.len() > LIMIT => {
            let more = names.len() - LIMIT;
            format!("{} and {more} more", first.join(", "))
        }
        _ => names.join(", "),
    }
}

/// The new place of a moved folder could not be saved in the rules of the collections `names`
/// (ADR 0030 K-Q207, K-Q219). It is tried again until RawStride closes.
pub fn collection_folders_not_saved_text(names: &[String], error: &CollectionError) -> String {
    let listed = collection_names_text(names);
    match (error, names) {
        (CollectionError::FileChanged, [_]) => format!(
            "The folder's new place could not be saved in the collection {listed}: another program has changed the file of collections. Turn the catalog off and on in Settings, or start RawStride again, so that the file is read again, and then choose the folder again in the collection."
        ),
        (CollectionError::FileChanged, _) => format!(
            "The folder's new place could not be saved in the collections {listed}: another program has changed the file of collections. Turn the catalog off and on in Settings, or start RawStride again, so that the file is read again, and then choose the folder again in each collection."
        ),
        (error, [_]) => {
            let reason = collection_write_reason(error);
            format!(
                "The folder's new place could not be saved in the collection {listed}: {reason}. The collection uses the new place, and RawStride tries to save it again with the next change of a collection and when it closes."
            )
        }
        (error, _) => {
            let reason = collection_write_reason(error);
            format!(
                "The folder's new place could not be saved in the collections {listed}: {reason}. The collections use the new place, and RawStride tries to save it again with the next change of a collection and when it closes."
            )
        }
    }
}

/// The last try, as RawStride closes or lets go of the catalog, failed too (ADR 0030 K-Q218,
/// K-Q219).
pub fn collection_folders_lost_text(names: &[String], error: &CollectionError) -> String {
    let listed = collection_names_text(names);
    let reason = match error {
        CollectionError::FileChanged => {
            "another program has changed the file of collections".to_owned()
        }
        error => collection_write_reason(error),
    };
    match names {
        [_] => format!(
            "The new place of a renamed or moved folder could not be saved in the collection {listed}: {reason}. When the catalog is open again, choose the folder again in the collection."
        ),
        _ => format!(
            "The new place of a renamed or moved folder could not be saved in the collections {listed}: {reason}. When the catalog is open again, choose the folder again in each collection."
        ),
    }
}

fn collection_write_reason(error: &CollectionError) -> String {
    match error {
        CollectionError::Save(error) | CollectionError::CannotCompare(error) => {
            match (error.kind(), error.raw_os_error()) {
                (io::ErrorKind::PermissionDenied, _) => {
                    "no access to the file of collections".to_owned()
                }
                (io::ErrorKind::StorageFull, _) => "the disk is full".to_owned(),
                (_, Some(code)) => {
                    format!("the file of collections could not be written (error {code})")
                }
                (_, None) => "the file of collections could not be written".to_owned(),
            }
        }
        CollectionError::NameInUse => "another collection already has this name".to_owned(),
        CollectionError::GroupNameInUse => {
            "another group in the same place already has this name".to_owned()
        }
        CollectionError::UnknownPlace => {
            "the chosen group is no longer in the file of collections".to_owned()
        }
        CollectionError::MoveIntoItself => {
            "a group cannot be moved into itself or into a group in it".to_owned()
        }
        CollectionError::UnknownId => "it is no longer in the file of collections".to_owned(),
        _ => "the file of collections cannot be used".to_owned(),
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
    fn the_window_of_a_collection_has_its_own_texts() {
        for (text, expected) in [
            (LibraryText::AddCollection, "+"),
            (
                LibraryText::AddCollectionHover,
                "New Smart Collection or Group",
            ),
            (LibraryText::NewCollection, "New Smart Collection…"),
            (LibraryText::NewGroup, "New Group…"),
            (LibraryText::RenameGroup, "Rename…"),
            (LibraryText::RemoveGroup, "Remove…"),
            (LibraryText::MoveToGroup, "Move to Group…"),
            (LibraryText::EditCollection, "Edit…"),
            (LibraryText::RemoveCollection, "Remove…"),
        ] {
            assert_eq!(library_text(text), expected);
        }
        for (text, expected) in [
            (CollectionText::NewTitle, "New Collection"),
            (CollectionText::EditTitle, "Edit Collection"),
            (CollectionText::NewGroupTitle, "New Group"),
            (CollectionText::RenameGroupTitle, "Rename Group"),
            (CollectionText::MoveTitle, "Move to Group"),
            (CollectionText::Move, "Move"),
            (CollectionText::Name, "Name"),
            (CollectionText::Group, "Group"),
            (CollectionText::ChooseGroup, "Choose Group…"),
            (CollectionText::GroupsTitle, "Choose Group"),
            (CollectionText::TopLevel, "Top Level"),
            (CollectionText::Match, "Match"),
            (CollectionText::AddRule, "Add Rule"),
            (CollectionText::Save, "Save"),
        ] {
            assert_eq!(collection_text(text), expected);
        }
        for (mode, expected) in [
            (Match::All, "All of the rules"),
            (Match::Any, "Any of the rules"),
            (Match::None, "None of the rules"),
        ] {
            assert_eq!(match_text(mode), expected);
        }
        assert_eq!(
            folder_rule_text(r"\Photos", "Archive (not connected)"),
            r"\Photos on Archive (not connected)"
        );
        let question = remove_collection_question_text("Osprey");
        assert!(question.starts_with("Remove the collection Osprey?"));
        assert!(question.contains("No image is removed."));
    }

    #[test]
    fn a_group_is_shown_with_those_above_it_and_a_long_way_is_shortened() {
        for (names, path) in [
            (&[][..], "Top Level"),
            (&["Birds"], "Birds"),
            (&["Birds", "Owls"], "Birds › Owls"),
            (&["a", "b", "c", "d", "e", "f"], "a › b › c › d › e › f"),
            (
                &["a", "b", "c", "d", "e", "f", "g"],
                "a › b › … › d › e › f › g",
            ),
        ] {
            assert_eq!(group_path_text(names), path);
        }
        let deep: Vec<_> = (0..10_000).map(|_| "Birds").collect();
        assert!(group_path_text(&deep).len() < 100);
        assert_eq!(
            collection_in_group_text("Best", &["Birds", "Owls"]),
            "Best (in Birds › Owls)"
        );
        assert_eq!(collection_in_group_text("Best", &[]), "Best (at Top Level)");
    }

    #[test]
    fn a_group_that_cannot_be_saved_says_why_and_what_to_do() {
        for (error, reason) in [
            (
                CollectionError::GroupNameInUse,
                "another group in the same place already has this name",
            ),
            (
                CollectionError::UnknownPlace,
                "the chosen group is no longer in the file of collections",
            ),
            (
                CollectionError::MoveIntoItself,
                "a group cannot be moved into itself or into a group in it",
            ),
            (
                CollectionError::UnknownId,
                "it is no longer in the file of collections",
            ),
            (
                CollectionError::Save(io::Error::from(io::ErrorKind::StorageFull)),
                "the disk is full",
            ),
        ] {
            assert_eq!(
                group_save_error_text(&error),
                format!("The group could not be saved: {reason}.")
            );
            assert_eq!(
                collection_save_error_text(&error),
                format!("The collection could not be saved: {reason}.")
            );
        }
        for text in [
            group_save_error_text(&CollectionError::FileChanged),
            group_catalog_closed_text().to_owned(),
        ] {
            assert!(text.starts_with("The group "), "{text}");
            assert!(
                text.contains("in Settings, or start RawStride again"),
                "{text}"
            );
        }
        for (blocked, part) in [
            (
                SaveBlocked::GroupGone,
                "This group is no longer in the file",
            ),
            (
                SaveBlocked::GroupChanged,
                "This group has been changed in the file",
            ),
            (
                SaveBlocked::PlaceGone,
                "The chosen group is no longer in the file",
            ),
            (
                SaveBlocked::PlaceChanged,
                "The chosen group, or one above it, has been changed",
            ),
            (
                SaveBlocked::GroupNameInUse,
                "Another group in the same place already has this name.",
            ),
        ] {
            let text = collection_blocked_text(blocked);
            assert!(text.contains(part), "{text}");
        }
    }

    #[test]
    fn a_move_that_is_refused_says_why_and_speaks_of_moving() {
        assert_eq!(
            move_collection_text("Best (in Birds)"),
            "Choose where to move the collection Best (in Birds)."
        );
        assert_eq!(
            move_group_text("Owls"),
            "Choose where to move the group Owls with everything in it."
        );
        assert_eq!(move_blocked_text(MoveBlocked::Here), None);
        for (blocked, part) in [
            (
                MoveBlocked::Gone,
                "This collection is no longer in the file",
            ),
            (
                MoveBlocked::Changed,
                "This collection has been changed in the file",
            ),
            (
                MoveBlocked::GroupGone,
                "This group is no longer in the file",
            ),
            (
                MoveBlocked::GroupChanged,
                "This group has been changed in the file",
            ),
            (
                MoveBlocked::Place(SaveBlocked::PlaceGone),
                "The chosen group is no longer in the file",
            ),
            (
                MoveBlocked::Place(SaveBlocked::PlaceChanged),
                "The chosen group, or one above it, has been changed",
            ),
            (
                MoveBlocked::IntoItself,
                "into itself or into a group in it.",
            ),
            (
                MoveBlocked::NameInUse,
                "Another collection there already has this name.",
            ),
            (
                MoveBlocked::GroupNameInUse,
                "Another group there already has this name.",
            ),
        ] {
            let text = move_blocked_text(blocked).unwrap();
            assert!(text.contains(part), "{text}");
            for other in ["saved", "typed", "Edit…", "Rename…"] {
                assert!(!text.contains(other), "{text}");
            }
        }
        let changed = CollectionError::FileChanged;
        for text in [
            collection_move_error_text(&changed),
            group_move_error_text(&changed),
            move_catalog_closed_text().to_owned(),
        ] {
            assert!(
                text.contains("in Settings, or start RawStride again."),
                "{text}"
            );
            assert!(!text.contains("typed") && !text.contains("saved"), "{text}");
        }
        let full = CollectionError::Save(io::Error::from(io::ErrorKind::StorageFull));
        assert_eq!(
            collection_move_error_text(&full),
            "The collection could not be moved: the disk is full."
        );
        assert_eq!(
            group_move_error_text(&full),
            "The group could not be moved: the disk is full."
        );
    }

    #[test]
    fn the_question_and_the_refusals_of_removing_a_group_have_their_own_texts() {
        assert_eq!(
            remove_group_question_text("Owls (in Birds)", false),
            "Remove the group Owls (in Birds)? The collections and groups in it are kept and move up one level. No image is removed."
        );
        assert_eq!(
            remove_group_question_text("Owls", true),
            "Remove the group Owls? No image is removed."
        );
        let text = group_remove_error_text("Owls", &CollectionError::FileChanged);
        assert!(
            text.starts_with("The group Owls was not removed: another program has changed")
                && text.contains("in Settings, or start RawStride again."),
            "{text}"
        );
        let full = CollectionError::Save(io::Error::from(io::ErrorKind::StorageFull));
        assert_eq!(
            group_remove_error_text("Owls", &full),
            "The group Owls was not removed: the disk is full."
        );
        assert_eq!(
            group_remove_changed_text("Owls"),
            "The group Owls was not removed: it, or a group above it, has been changed or removed in the file of collections."
        );
    }

    #[test]
    fn a_collection_that_cannot_be_saved_or_removed_says_why_and_what_to_do() {
        let denied = || io::Error::new(io::ErrorKind::PermissionDenied, "Åtkomst nekad.");
        for (error, reason) in [
            (
                CollectionError::Save(denied()),
                "no access to the file of collections",
            ),
            (
                CollectionError::CannotCompare(denied()),
                "no access to the file of collections",
            ),
            (
                CollectionError::Save(io::Error::from(io::ErrorKind::StorageFull)),
                "the disk is full",
            ),
            (
                CollectionError::Save(io::Error::from_raw_os_error(1117)),
                "the file of collections could not be written (error 1117)",
            ),
            (
                CollectionError::Save(io::Error::other("anything")),
                "the file of collections could not be written",
            ),
            (
                CollectionError::UnknownId,
                "it is no longer in the file of collections",
            ),
            (
                CollectionError::NameInUse,
                "another collection already has this name",
            ),
            (
                CollectionError::Closed,
                "the file of collections cannot be used",
            ),
        ] {
            assert_eq!(
                collection_save_error_text(&error),
                format!("The collection could not be saved: {reason}.")
            );
            assert_eq!(
                collection_remove_error_text("Osprey", &error),
                format!("The collection Osprey was not removed: {reason}.")
            );
        }
        let changed = CollectionError::FileChanged;
        for text in [
            collection_save_error_text(&changed),
            collection_remove_error_text("Osprey", &changed),
        ] {
            assert!(
                text.contains("another program has changed the file"),
                "{text}"
            );
            assert!(
                text.contains("in Settings, or start RawStride again"),
                "{text}"
            );
        }
        let closed = collection_catalog_closed_text();
        assert!(closed.contains("turn the catalog on in Settings, or start RawStride again"));
        assert_eq!(
            collection_remove_changed_text("Osprey"),
            "The collection Osprey was not removed: it has been changed or removed in the file of collections."
        );
        for (blocked, text) in [
            (SaveBlocked::Gone, "no longer in the file"),
            (SaveBlocked::Changed, "has been changed in the file"),
            (SaveBlocked::EmptyName, "Enter a name."),
            (SaveBlocked::NameInUse, "already has this name."),
            (SaveBlocked::NoRules, "Add at least one rule."),
            (SaveBlocked::Incomplete, "A rule is not complete."),
        ] {
            assert!(
                collection_blocked_text(blocked).contains(text),
                "{blocked:?}"
            );
        }
    }

    #[test]
    fn the_list_of_folders_has_its_own_texts() {
        for (text, expected) in [
            (CollectionText::ChooseFolder, "Choose Folder…"),
            (CollectionText::FoldersTitle, "Choose Folder"),
            (
                CollectionText::FoldersAbout,
                "The rule finds the images in the folder and its subfolders. A disk stands for everything on it.",
            ),
            (CollectionText::NoFolders, "The catalog has no folders yet."),
            (CollectionText::Choose, "Choose"),
            (
                CollectionText::FoldersNotRead,
                "The catalog's folders have not been read yet.",
            ),
            (CollectionText::FolderNotFound, "Folder not found"),
            (CollectionText::UnsavedAtExitTitle, "Collections Not Saved"),
            (
                CollectionText::TabFolderNotInCatalog,
                "This folder is not in the catalog, so its images will not be found.",
            ),
        ] {
            assert_eq!(collection_text(text), expected);
        }
    }

    #[test]
    fn each_reason_that_a_tab_cannot_be_saved_as_a_collection_has_its_own_text() {
        let reasons = [
            (TabBlocked::CatalogClosed, "the catalog, which is not open"),
            (TabBlocked::EmptyTab, "shows no folder"),
            (
                TabBlocked::NoRule,
                "Last Import, Missing, Could Not Be Read and No Capture Date",
            ),
            (TabBlocked::CollectionGone, "has been removed"),
            (TabBlocked::CollectionUnavailable, "cannot be read"),
            (TabBlocked::Filtered, "any or none of its rules"),
            (TabBlocked::Group, "shows a group of collections"),
        ];
        for (blocked, part) in reasons {
            let text = tab_blocked_text(blocked);
            assert!(text.contains(part) && text.ends_with('.'), "{text}");
        }
        // The window's own text speaks of what was typed there.
        let closed = tab_blocked_text(TabBlocked::CatalogClosed);
        assert_ne!(closed, collection_catalog_closed_text());
        assert!(!closed.contains("typed"), "{closed}");
    }

    #[test]
    fn a_folders_new_place_that_was_not_saved_names_one_or_several_collections() {
        let one = ["Osprey".to_owned()];
        let two = ["Osprey".to_owned(), "Owls".to_owned()];
        let full = || CollectionError::Save(io::Error::from(io::ErrorKind::StorageFull));
        assert_eq!(
            collection_folders_not_saved_text(&one, &full()),
            "The folder's new place could not be saved in the collection Osprey: the disk is full. The collection uses the new place, and RawStride tries to save it again with the next change of a collection and when it closes."
        );
        assert_eq!(
            collection_folders_not_saved_text(&two, &full()),
            "The folder's new place could not be saved in the collections Osprey, Owls: the disk is full. The collections use the new place, and RawStride tries to save it again with the next change of a collection and when it closes."
        );
        // K-Q219: nothing is tried again over another program's file.
        assert_eq!(
            collection_folders_not_saved_text(&one, &CollectionError::FileChanged),
            "The folder's new place could not be saved in the collection Osprey: another program has changed the file of collections. Turn the catalog off and on in Settings, or start RawStride again, so that the file is read again, and then choose the folder again in the collection."
        );
        assert_eq!(
            collection_folders_not_saved_text(&two, &CollectionError::FileChanged),
            "The folder's new place could not be saved in the collections Osprey, Owls: another program has changed the file of collections. Turn the catalog off and on in Settings, or start RawStride again, so that the file is read again, and then choose the folder again in each collection."
        );
        // K-Q218: the last try.
        for (error, reason) in [
            (full(), "the disk is full"),
            (
                CollectionError::FileChanged,
                "another program has changed the file of collections",
            ),
        ] {
            assert_eq!(
                collection_folders_lost_text(&one, &error),
                format!(
                    "The new place of a renamed or moved folder could not be saved in the collection Osprey: {reason}. When the catalog is open again, choose the folder again in the collection."
                )
            );
            assert_eq!(
                collection_folders_lost_text(&two, &error),
                format!(
                    "The new place of a renamed or moved folder could not be saved in the collections Osprey, Owls: {reason}. When the catalog is open again, choose the folder again in each collection."
                )
            );
        }
        let many: Vec<_> = (1..=23).map(|number| format!("C{number}")).collect();
        let text = collection_folders_lost_text(&many, &full());
        assert!(
            text.contains("C19, C20 and 3 more: the disk is full"),
            "{text}"
        );
        let text = collection_folders_lost_text(&many[..20], &full());
        assert!(text.contains("C19, C20: the disk is full"), "{text}");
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
                CollectionError::InvalidGroups,
                "the groups in it are not a list",
            ),
            (
                CollectionError::InvalidGroupId,
                "a group in it has no valid id",
            ),
            (
                CollectionError::DuplicateGroupId,
                "a group in it has the same id as another group or a collection",
            ),
            (
                CollectionError::InvalidGroupName,
                "a group in it has no valid name",
            ),
            (
                CollectionError::InvalidPlace,
                "the place of a collection or a group in it is not valid",
            ),
            (
                CollectionError::DuplicatePlace,
                "a collection in it has two places",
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
