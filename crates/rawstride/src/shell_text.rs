//! The texts of the main window's shell (ADR 0017 U1, T109; rule 13): the menu bar, the command
//! bar, the side columns, the folder dialog, the tabs, the window title, the settings window, the
//! messages at start (the recovery after an interrupted metadata write, ExifTool) and the general
//! status messages (T116). Each text is made here, whole; the drawing code in `main.rs` holds none
//! of them.

use std::borrow::Borrow;
use std::path::Path;

use egui::Key;
use rawstride_metadata::iim::Fallback;
use rawstride_metadata::journal::Recovered;
use rawstride_metadata::{MIN_EXIFTOOL_VERSION, ToolVersion};
use rawstride_viewcore::Channel;

use crate::clipping::MarkColour;
use crate::editor_files::EditMarks;
use crate::editor_profile::PatternError;
use crate::external_text::{open_in_another_text, program_number_text};
use crate::keymap::{KeyAction, KeyGroup, KeyRefusal};
use crate::monitor_profile::ProfileSource;
use crate::rating_text::label_name;
use crate::shell::{Command, KeyChord, MenuKind, SettingsPage, SubmenuKind, Theme, UNKNOWN_COMMIT};
use crate::sort::SortKey;
use crate::tabs::LibraryMode;
use crate::update_check::{CheckError, Version};

/// Title of the update check window.
pub fn update_window_title() -> &'static str {
    "Check for Updates"
}

/// Texts for the update window, startup notice and setting (ADR 0031 §9, T432).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateText<'a> {
    /// Progress while the worker is running.
    Checking,
    /// A newer version is available.
    Newer { latest: &'a str, current: &'a str },
    /// The installed version is up to date.
    UpToDate { current: &'a str },
    /// The check failed, with the reason displayed separately.
    Failed,
    /// Button that opens the release page from the window.
    OpenPage,
    /// Button that closes the update window.
    Close,
    /// Startup notice about an available version.
    Notice { latest: &'a str },
    /// Link to the release page in the notice.
    NoticePage,
    /// Button that dismisses the notice.
    HideNotice,
    /// Explanation of how long the notice stays hidden.
    HideNoticeHover,
    /// Warning when opening the release page fails.
    OpenFailed { error: &'a str },
    /// Reason opening a page is unavailable on this platform.
    OpenUnsupported,
    /// Label of the startup check box.
    StartupSetting,
    /// Network and privacy information for startup checks.
    StartupSettingNote,
}

/// Returns the selected update text in English.
pub fn update_text(text: UpdateText<'_>) -> String {
    match text {
        UpdateText::Checking => "Checking for updates…".to_owned(),
        UpdateText::Newer { latest, current } => {
            format!("RawStride {latest} is available. You have version {current}.")
        }
        UpdateText::UpToDate { current } => {
            format!("RawStride is up to date (version {current}).")
        }
        UpdateText::Failed => "Could not check for updates.".to_owned(),
        UpdateText::OpenPage => "Open the Release Page".to_owned(),
        UpdateText::Close => "Close".to_owned(),
        UpdateText::Notice { latest } => format!("RawStride {latest} is available."),
        UpdateText::NoticePage => "Release Page".to_owned(),
        UpdateText::HideNotice => "×".to_owned(),
        UpdateText::HideNoticeHover => "Hide until the next check".to_owned(),
        UpdateText::OpenFailed { error } => format!("Could not open the release page: {error}"),
        UpdateText::OpenUnsupported => "Opening a web page is possible only on Windows.".to_owned(),
        UpdateText::StartupSetting => "Check for updates at startup".to_owned(),
        UpdateText::StartupSettingNote => {
            "At most once a day, RawStride asks GitHub whether a newer version \
            has been published. GitHub sees this PC's IP address. Nothing is downloaded or \
            installed."
                .to_owned()
        }
    }
}

/// Formats a release version without its tag prefix.
pub fn version_text(version: Version) -> String {
    format!("{}.{}.{}", version.major, version.minor, version.patch)
}

/// Returns the reason the update window displays after a failed check.
pub fn update_error_text(error: &CheckError) -> String {
    match error {
        CheckError::Unsupported => "Checking for updates works only on Windows.".to_owned(),
        CheckError::BadRepository | CheckError::BadProgramVersion => {
            "This copy of RawStride has no valid version or address to check.".to_owned()
        }
        CheckError::Network { code: 12007 } => {
            "GitHub could not be found. Is the PC connected to the internet?".to_owned()
        }
        CheckError::Network { code: 12002 } => "GitHub did not answer in time.".to_owned(),
        CheckError::Network { code: 12029 } => "Could not connect to GitHub.".to_owned(),
        CheckError::Network { code: 12175 } => "The secure connection to GitHub failed.".to_owned(),
        CheckError::Network { code } => format!("Network error {code}."),
        CheckError::Status(404) => "No release has been published yet.".to_owned(),
        CheckError::Status(403 | 429) => {
            "GitHub's limit on checks has been reached. Try again later.".to_owned()
        }
        CheckError::Status(status) => format!("GitHub answered with status {status}."),
        CheckError::TooLarge | CheckError::BadAnswer => {
            "GitHub's answer could not be read.".to_owned()
        }
        CheckError::BadTag(tag) => {
            format!("The latest release's tag \"{tag}\" is not a version number.")
        }
        CheckError::NoResult => "The check could not be run.".to_owned(),
    }
}

/// The separator between the parts of the status line.
const STATUS_SEPARATOR: &str = "  ·  ";

/// A fixed text of the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellText {
    /// The left column's upper heading.
    Library,
    /// The left column's lower heading.
    Tasks,
    /// The right column's heading.
    Inspector,
    /// The line under "Tasks" when no import runs hidden.
    NoTasks,
    /// The folder dialog's title (Open Folder, Ctrl+O).
    OpenFolderTitle,
    /// View ▸ Filter.
    FilterMenu,
    /// View ▸ Filter ▸ Show All (clears the filter).
    ShowAll,
    /// The command bar's search box's hint text (ADR 0022 S3-Q1).
    SearchHint,
    /// The settings window's theme list.
    ThemeLabel,
    /// The collapse button of the left column (a glyph in the bundled font) and its hover text.
    CollapseLeft,
    /// The collapse button of the right column (a glyph).
    CollapseRight,
    CollapseHover,
    /// The open button of a collapsed left column (a glyph).
    ExpandLeft,
    /// The open button of a collapsed right column (a glyph).
    ExpandRight,
    ExpandHover,
    /// The title of a tab without a folder (T116, from `tabs.rs`).
    EmptyTab,
    /// The empty contact sheet without a folder (T116, from `main.rs`).
    DropHere,
    /// The status line of a tab without images (T116, from `main.rs`).
    NoImageSelected,
    /// A thumbnail whose pixels could not be used (T116, from `main.rs`).
    InvalidThumbnail,
    /// The thumbnail worker has stopped (T116, from `main.rs`).
    ThumbnailWorkerStopped,
    /// The thumbnail-size slider in the command bar (T116, from `main.rs`).
    ThumbnailSize,
    /// The title of the message about writes left unfinished at the last exit (T91; T116, from
    /// `main.rs`).
    RecoveryTitle,
    /// View ▸ Sort By (ADR 0017 U14-Q7, T138).
    SortMenu,
    /// The right-click menu's submenu Apply Template (ADR 0017 U13-Q8, T303).
    ApplyTemplate,
    CopyPosition,
    CopyPositionHover,
    ShowOnMapHover,
    /// Set on Map…'s hover text in the Location section (ADR 0028 L5-Q5, T595).
    SetOnMapHover,
}

/// The text of `text`.
pub fn shell_text(text: ShellText) -> &'static str {
    match text {
        ShellText::Library => "Library",
        ShellText::CopyPosition => crate::location_text::copy_position_label(),
        ShellText::CopyPositionHover => crate::location_text::copy_position_hover(),
        ShellText::ShowOnMapHover => crate::location_text::show_on_map_hover(),
        ShellText::SetOnMapHover => crate::location_text::set_on_map_hover(),
        ShellText::Tasks => "Tasks",
        ShellText::Inspector => "Inspector",
        ShellText::NoTasks => "No tasks in progress.",
        ShellText::OpenFolderTitle => "Open Folder",
        ShellText::FilterMenu => "Filter",
        ShellText::ShowAll => "Show All",
        ShellText::SearchHint => "Search",
        ShellText::ThemeLabel => "Theme",
        ShellText::CollapseLeft => "«",
        ShellText::CollapseRight => "»",
        ShellText::CollapseHover => "Collapse Column",
        ShellText::ExpandLeft => "»",
        ShellText::ExpandRight => "«",
        ShellText::ExpandHover => "Show Column",
        ShellText::EmptyTab => "Empty",
        ShellText::DropHere => "Drag a folder or an image here",
        ShellText::NoImageSelected => "No image selected",
        ShellText::InvalidThumbnail => "Invalid thumbnail data",
        ShellText::ThumbnailWorkerStopped => "Thumbnail loading has stopped",
        ShellText::ThumbnailSize => "Size",
        ShellText::RecoveryTitle => "Metadata writing was interrupted",
        ShellText::SortMenu => "Sort By",
        ShellText::ApplyTemplate => "Apply Template",
    }
}

/// The name of a sort key (View ▸ Sort By and the command bar's drop-down; U14-Q1, T138).
pub fn sort_key_text(key: SortKey) -> &'static str {
    match key {
        SortKey::Name => "File Name",
        SortKey::Capture => "Capture Time",
        SortKey::Modified => "Modified",
        SortKey::Type => "File Type",
        SortKey::Rating => "Rating",
    }
}

/// The command bar's sort drop-down when closed: "Sort: {key}" (U14-Q7).
pub fn sort_button_text(key: SortKey) -> String {
    format!("Sort: {}", sort_key_text(key))
}

/// The command bar's direction button: "↑" ascending, "↓" descending (U14-Q7).
pub fn sort_direction_text(descending: bool) -> &'static str {
    if descending { "↓" } else { "↑" }
}

/// The hover text of the direction button: the direction it shows.
pub fn sort_direction_hover(descending: bool) -> &'static str {
    if descending {
        "Descending"
    } else {
        "Ascending"
    }
}

/// The status bar while a tab waits for its capture times (U14-Q4): "{read} of {total}" read.
pub fn sorting_text(read: usize, total: usize) -> String {
    format!("Sorting by capture time: {read} of {total}")
}

/// The status line (the contact sheet's and the loupe's): its parts in order, joined with the
/// separator " · " with two spaces on each side.
pub fn status_line_text<S: Borrow<str>>(parts: &[S]) -> String {
    parts.join(STATUS_SEPARATOR)
}

/// The status message when a tab would exceed the file list capacity.
pub fn too_many_files_text() -> &'static str {
    "This folder has too many images to show."
}

/// The status message when a folder or a file cannot be opened.
pub fn open_error_text(error: &str) -> String {
    format!("Cannot open: {error}")
}

/// The status message when the opened folder has no images; `None` names no folder ("the folder").
pub fn no_images_text(folder: Option<&Path>) -> String {
    match folder {
        Some(folder) => format!("No images in {}", folder.display()),
        None => "No images in the folder".to_string(),
    }
}

/// The status message when "Reload Folder" finds the active tab's folder missing or unreadable;
/// the tab stays as it was (ADR 0026 §3.1, F-Q4, T241).
pub fn folder_gone_text(folder: &Path) -> String {
    format!("The folder is gone or cannot be read: {}", folder.display())
}

/// The status message when the current image is gone after "Reload Folder": the file name only,
/// the whole path when it has none (ADR 0026 §2 point 1, F-Q5, T241).
pub fn removed_by_another_program_text(file: &Path) -> String {
    let name = file.file_name().map_or_else(
        || file.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    format!("{name} was removed by another program")
}

/// The status message after RawStride listed a tab's folder again because it changed on disk
/// (ADR 0026 §3.3, F-Q9, T251): how many images came and how many another program removed;
/// `None` when neither. The current image removed has its own text
/// (`removed_by_another_program_text`, F-Q5). Each case is one whole sentence, singular or plural
/// for each number.
pub fn folder_changed_text(added: usize, removed: usize) -> Option<String> {
    let text = match (added, removed) {
        (0, 0) => return None,
        (1, 0) => "1 new image".to_string(),
        (added, 0) => format!("{added} new images"),
        (0, 1) => "1 image removed by another program".to_string(),
        (0, removed) => format!("{removed} images removed by another program"),
        (1, 1) => "1 new image, 1 removed by another program".to_string(),
        (1, removed) => format!("1 new image, {removed} removed by another program"),
        (added, 1) => format!("{added} new images, 1 removed by another program"),
        (added, removed) => format!("{added} new images, {removed} removed by another program"),
    };
    Some(text)
}

/// The status message when the metadata of closed tabs cannot be cleaned up.
pub fn prune_error_text(error: &str) -> String {
    format!("Cannot clean up metadata: {error}")
}

/// The status message when the current folder is unknown, so relative image paths cannot be
/// resolved (`main.rs` and `metadata.rs`).
pub fn path_resolution_error_text(error: &str) -> String {
    format!("cannot resolve image paths: {error}")
}

/// The window title naming the monitor profile (ADR 0016 §5; T116, from `monitor_profile.rs`).
pub fn window_title(source: &ProfileSource) -> String {
    match source {
        ProfileSource::File(name) => format!("RawStride  ·  Display profile: {name}"),
        ProfileSource::Missing => "RawStride  ·  No display profile – shown as sRGB".to_string(),
        ProfileSource::Unusable(_) => {
            "RawStride  ·  The display profile could not be used – shown as sRGB".to_string()
        }
    }
}

/// The first line of the recovery message (T91; T116, from `main.rs`).
/// The first line of that message.
const RECOVERY_HEADING: &str =
    "RawStride closed in the middle of a metadata write. Check these files:";

/// The message about the writes [`Journal::recover`](rawstride_metadata::journal::Journal::recover) could not resolve (`NeedsUser`, `Failed`,
/// `Unreadable`): one line per entry with the original and, when the backup file exists
/// (`exists`), the backup. `BackupKept` is shown with both files: the backup may hold what another
/// program saved (ADR 0032 Q-E36). `Cleaned` and `Restored` are not shown; `None` when nothing is
/// left.
pub fn recovery_text(recovered: &[Recovered], exists: impl Fn(&Path) -> bool) -> Option<String> {
    let lines: Vec<String> = recovered
        .iter()
        .filter_map(|item| match item {
            Recovered::Cleaned { .. } | Recovered::Restored { .. } => None,
            Recovered::NeedsUser { entry } | Recovered::Failed { entry, .. } => {
                Some(if exists(&entry.backup) {
                    format!(
                        "{} (backup: {})",
                        entry.original.display(),
                        entry.backup.display()
                    )
                } else {
                    entry.original.display().to_string()
                })
            }
            Recovered::BackupKept { entry, .. } => Some(format!(
                "{} (backup: {})",
                entry.original.display(),
                entry.backup.display()
            )),
            Recovered::Unreadable { file, .. } => Some(file.display().to_string()),
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(format!("{RECOVERY_HEADING}\n{}", lines.join("\n")))
}

/// The title and text of the message about the metadata worker's first ExifTool start (ADR 0007
/// §11, D9, T101): `None` when the version is at least [`MIN_EXIFTOOL_VERSION`].
pub fn exiftool_message(result: &Result<ToolVersion, String>) -> Option<(&'static str, String)> {
    match result {
        Err(text) => Some((
            "ExifTool is missing",
            format!(
                "ExifTool could not be started: {text}. Ratings and metadata cannot be read or \
                 saved."
            ),
        )),
        Ok(version) if *version < MIN_EXIFTOOL_VERSION => Some((
            "ExifTool is too old",
            format!(
                "ExifTool {version} is too old. RawStride needs version \
                 {MIN_EXIFTOOL_VERSION} or later. Ratings and metadata are not saved until \
                 ExifTool has been updated."
            ),
        )),
        Ok(_) => None,
    }
}

/// A fixed text of the settings window (ADR 0007 §5.2, §5.4/Q10, T106).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsText {
    /// The button in the top bar and the window's title.
    Title,
    /// The check box of §5.2.
    CreateIim,
    /// The small text under the check box.
    CreateIimNote,
    /// The label of the encoding drop-down (§5.4, Q10).
    Encoding,
    Save,
    Cancel,
    /// The reason the file could not be saved when there is no settings folder (no LOCALAPPDATA).
    NoFolder,
    /// The name of the list of external programs (ADR 0019 E-Q2, T200); the window names its page
    /// with `Page(SettingsPage::ExternalPrograms)` (T278).
    ExternalPrograms,
    /// The button under the list that chooses a program to add.
    AddProgram,
    /// The button of a row that moves the program one place up.
    MoveUp,
    /// The button of a row that takes the program away from the list.
    RemoveProgram,
    /// The line shown in place of the rows when the list is empty.
    NoPrograms,
    /// The title of the file dialog that chooses a program.
    ChooseProgram,
    /// The name of the file dialog's filter for `.exe` files.
    ProgramsFilter,
    /// The Edit File field label (T411).
    EditFileRule,
    /// The Export field label (T411).
    ExportRule,
    /// The button that fills in the DxO PhotoLab profile (T411).
    UseDxoProfile,
    /// The note about DxO PhotoLab metadata synchronization (T411).
    DxoSyncNote,
    /// The note explaining profile patterns and companion suffixes (T411).
    ProfileNote,
    /// The disabled Save button's tooltip for an invalid pattern (T411).
    PatternInvalid,
    /// The name of a page in the Settings menu (ADR 0017 U16-Q3, T360).
    Page(SettingsPage),
    /// The button under the page Metadata Window that sets its default layout back (T278); also
    /// the one under the page Keyboard Shortcuts that sets every action's default keys back (T281).
    RestoreDefaults,
    /// The button of a key slot on the page Keyboard Shortcuts that waits for a new key (T281).
    ChangeKey,
    /// The button of a key slot that takes its key away (T281).
    ClearKey,
    /// A key slot while its Change waits for a key (T281).
    PressKey,
    /// A key slot without a key (T281).
    NoKey,
    /// The heading of the page Keyboard Shortcuts' column of the actions' names (ADR 0017
    /// U8-Q15, T286).
    KeyActionHeading,
    /// The heading of the column of each action's first key, the one the menus show (U8-Q2,
    /// U8-Q15, T286).
    FirstKeyHeading,
    /// The heading of the column of each action's second key (U8-Q15, T286).
    SecondKeyHeading,
    /// The label of the field on the page General (ADR 0017 U8-Q10, T281).
    CompanionSuffixes,
    /// The small text under that field (T281).
    CompanionSuffixesNote,
    /// The heading of the section Sharpening on the page Preview (ADR 0027 §3.3, W3-Q7, T317).
    SharpeningHeading,
    /// The small text under that heading (T317).
    SharpeningNote,
    /// The label of the sharpening's amount slider (T317).
    SharpenAmount,
    /// The label of the sharpening's radius slider (T317).
    SharpenRadius,
    /// The label of the sharpening's threshold slider (T317).
    SharpenThreshold,
    /// The heading of the Shadows section on the page Preview (ADR 0027 §3.4, W5-Q6, T334).
    ShadowsHeading,
    /// The small text under the Shadows heading (T334).
    ShadowsNote,
    /// The label of the shadows' amount slider (T334).
    ShadowsAmount,
    /// The heading of the Exposure section on the page Preview (ADR 0027 §4.4, T340).
    ExposureHeading,
    /// The small text under the Exposure heading (T340).
    ExposureNote,
    /// The label of the auto exposure checkbox (T340).
    AutoExposureAtStart,
    MarksHeading,
    MarksNote,
    ClippingLevel,
    ClippingLevelSuffix,
    DeepShadowsLevel,
    DeepShadowsSuffix,
    FocusThreshold,
    FocusThresholdNote,
    HighlightColour,
    ShadowColour,
    FocusColour,
    FocusPointColour,
    HistogramHeading,
    HistogramScale,
    HistogramStandard,
    HistogramEv,
    HistogramNote,
    /// The choice of the built-in map on the page Map (ADR 0028 L9, T589).
    BuiltInMap,
    /// The choice of the street map on the page Map (T589).
    StreetMap,
    /// The note under the choice: what the tile provider sees (L9-Q3, T589).
    StreetMapNote,
    /// The label of the disk space of the kept map tiles (L9-Q7, T589).
    MapCacheSize,
    /// The suffix of that number, with its space (T589).
    MapCacheSizeSuffix,
    /// The button that removes the kept map tiles at once (L9-Q7, T589).
    EmptyMapCache,
    /// The note under the disk space row (T589).
    MapCacheNote,
    /// The note shown when Empty has removed the kept map tiles (T589).
    MapCacheEmptied,
    /// The reason Empty failed when its job stopped without a result (T589).
    MapEmptyStopped,
}

/// The text of `text` in the settings window.
pub fn settings_text(text: SettingsText) -> &'static str {
    match text {
        SettingsText::Title => "Settings",
        SettingsText::CreateIim => "Create IPTC-IIM for compatibility with older systems",
        SettingsText::CreateIimNote => {
            "Applies to JPEG, TIFF and DNG files without IIM. Off by default."
        }
        SettingsText::Encoding => "Character encoding for older IPTC and Exif text",
        SettingsText::Save => "Save",
        SettingsText::Cancel => "Cancel",
        SettingsText::NoFolder => "the settings folder is unknown (LOCALAPPDATA is missing)",
        SettingsText::ExternalPrograms => "External Programs",
        SettingsText::AddProgram => "Add…",
        SettingsText::MoveUp => "Move Up",
        SettingsText::RemoveProgram => "Remove",
        SettingsText::NoPrograms => "No programs added.",
        SettingsText::ChooseProgram => "Choose a Program",
        SettingsText::ProgramsFilter => "Programs",
        SettingsText::EditFileRule => "Edit File",
        SettingsText::ExportRule => "Export",
        SettingsText::UseDxoProfile => "Use DxO PhotoLab Profile",
        SettingsText::DxoSyncNote => {
            r#"DxO PhotoLab's setting "Synchronize metadata with XMP sidecar files" must be on, or it can write its own values over RawStride's."#
        }
        SettingsText::ProfileNote => {
            r#"Edit File and Export name the files a program leaves beside an image: {file} is the image's file name, {base} the name without its extension, {ext} the extension, and a subfolder may come first, as in Exports\{base}.jpg. An edit file's suffix is added to Companion File Suffixes on Save."#
        }
        SettingsText::PatternInvalid => "A pattern on the page External Programs is not valid.",
        SettingsText::Page(SettingsPage::General) => "General",
        SettingsText::Page(SettingsPage::ExternalPrograms) => "External Programs",
        SettingsText::Page(SettingsPage::MetadataWindow) => "Metadata Window",
        SettingsText::Page(SettingsPage::KeyboardShortcuts) => "Keyboard Shortcuts",
        SettingsText::Page(SettingsPage::Preview) => "Preview",
        SettingsText::Page(SettingsPage::MarksAndHistogram) => "Marks and Histogram",
        SettingsText::Page(SettingsPage::Catalog) => "Catalog",
        SettingsText::Page(SettingsPage::Map) => "Map",
        SettingsText::RestoreDefaults => "Restore Defaults",
        SettingsText::ChangeKey => "Change",
        SettingsText::ClearKey => "Clear",
        SettingsText::PressKey => "Press a key…",
        SettingsText::NoKey => "–",
        SettingsText::KeyActionHeading => "Action",
        SettingsText::FirstKeyHeading => "First Key",
        SettingsText::SecondKeyHeading => "Second Key",
        SettingsText::CompanionSuffixes => "Companion File Suffixes",
        SettingsText::CompanionSuffixesNote => {
            "Files with these suffixes move with an image; empty means the default"
        }
        SettingsText::SharpeningHeading => "Sharpening",
        SettingsText::SharpeningNote => {
            "Used in the preview while sharpening is turned on. Not saved in the images."
        }
        SettingsText::SharpenAmount => "Amount (%)",
        SettingsText::SharpenRadius => "Radius (pixels)",
        SettingsText::SharpenThreshold => "Threshold (levels)",
        SettingsText::ShadowsHeading => "Shadows",
        SettingsText::ShadowsNote => {
            "Lifts the dark tones of the preview in RAW mode while the shadows are turned on. Not saved in the images."
        }
        SettingsText::ShadowsAmount => "Amount",
        SettingsText::ExposureHeading => "Exposure",
        SettingsText::ExposureNote => {
            "Auto exposure sets the RAW preview's brightness from the RAW histogram. B turns it on or off for the session. Not saved in the images."
        }
        SettingsText::AutoExposureAtStart => "Auto exposure at start",
        SettingsText::MarksHeading => "Marks",
        SettingsText::MarksNote => {
            "The clipping and deep-shadow levels apply to RAW data. JPEG and TIFF files are marked at their top and bottom values."
        }
        SettingsText::ClippingLevel => "Clipping level",
        SettingsText::ClippingLevelSuffix => " %",
        SettingsText::DeepShadowsLevel => "Deep shadows",
        SettingsText::DeepShadowsSuffix => " EV below the white level",
        SettingsText::FocusThreshold => "Focus threshold",
        SettingsText::FocusThresholdNote => "Lower marks more edges.",
        SettingsText::HighlightColour => "Clipped highlights colour",
        SettingsText::ShadowColour => "Deep shadows colour",
        SettingsText::FocusColour => "Focus marking colour",
        SettingsText::FocusPointColour => "Focus point colour",
        SettingsText::HistogramHeading => "Histogram",
        SettingsText::HistogramScale => "Scale",
        SettingsText::HistogramStandard => "Standard",
        SettingsText::HistogramEv => "EV",
        SettingsText::HistogramNote => {
            "EV shows the stops below the white level, down to the deep-shadow level."
        }
        SettingsText::BuiltInMap => "Built-in map",
        SettingsText::StreetMap => "Street map from the internet (OpenStreetMap)",
        SettingsText::StreetMapNote => {
            "Map tiles are fetched from OpenStreetMap's servers. They see this PC's IP address and which area is viewed. No images or positions are sent."
        }
        SettingsText::MapCacheSize => "Disk space for map tiles",
        SettingsText::MapCacheSizeSuffix => " MB",
        SettingsText::EmptyMapCache => "Empty",
        SettingsText::MapCacheNote => {
            "Map tiles already seen are kept on this PC and shown without network. When the space is used up, the tiles used longest ago are removed."
        }
        SettingsText::MapCacheEmptied => "The kept map tiles were removed.",
        SettingsText::MapEmptyStopped => "the job stopped before it finished",
    }
}

/// The line shown on the page Map when Empty could not remove the kept map tiles (ADR 0028 L9,
/// L9-Q7, T589).
pub fn map_empty_error_text(error: &str) -> String {
    format!("The map tiles could not be removed: {error}")
}

/// The message shown under an invalid profile field (ADR 0029 §2.1.2, T411).
pub fn pattern_error_text(error: PatternError) -> &'static str {
    match error {
        PatternError::Empty => "The pattern is empty.",
        PatternError::EmptyPart => "A folder or file name in the pattern is empty.",
        PatternError::ForbiddenCharacter => {
            "A name in the pattern holds a character not allowed in file names, or starts or ends with a space, or ends with a dot."
        }
        PatternError::BadFolderName => "A subfolder cannot be . or .. or hold braces.",
        PatternError::NamesTheImage => "The pattern names the image itself.",
        PatternError::BadPlaceholder => "Only {file}, {base} and {ext} can stand in braces.",
        PatternError::NoFileOrBase => "The file name needs {file} or {base}.",
    }
}

/// The name shown for a mark colour in Settings.
pub fn mark_colour_name(colour: MarkColour) -> &'static str {
    match colour {
        MarkColour::Red => "Red",
        MarkColour::Orange => "Orange",
        MarkColour::Yellow => "Yellow",
        MarkColour::Green => "Green",
        MarkColour::Cyan => "Cyan",
        MarkColour::Blue => "Blue",
        MarkColour::Magenta => "Magenta",
        MarkColour::White => "White",
    }
}

/// The message shown when `keys.txt` could not be saved; the keys still apply until RawStride
/// closes (ADR 0017 U8-Q6, T281).
pub fn keys_save_error_text(error: &str) -> String {
    format!("The keyboard shortcuts could not be saved: {error}")
}

/// Why the page Keyboard Shortcuts refused a key (ADR 0017 U8-Q4, U8-Q5, T281); a taken key names
/// the action that has it.
pub fn key_refusal_text(refusal: KeyRefusal) -> String {
    match refusal {
        KeyRefusal::CtrlAlt => "Ctrl+Alt is not allowed".to_owned(),
        KeyRefusal::Modifier => "Shift, Ctrl or Alt alone is not allowed".to_owned(),
        KeyRefusal::Fixed => "This key cannot be changed".to_owned(),
        KeyRefusal::Taken(action) => {
            let action = key_action_text(action);
            format!("Used by {action}")
        }
    }
}

/// The name of an action on the page Keyboard Shortcuts (ADR 0017 U8-Q7, T281): its menu text,
/// "Open in First Program" for the first external program's key, and the preview's "Marked only".
pub fn key_action_text(action: KeyAction) -> String {
    match action {
        KeyAction::OpenIn => "Open in First Program".to_owned(),
        KeyAction::MarkedOnly => "Marked only".to_owned(),
        KeyAction::ExposureBrighter => "Exposure: Brighter".to_owned(),
        KeyAction::ExposureDarker => "Exposure: Darker".to_owned(),
        other => other.command().map(command_text).unwrap_or_default(),
    }
}

pub(crate) fn map_cluster_count_text(count: u32) -> String {
    count.to_string()
}

/// The heading of an action group on the page Keyboard Shortcuts: its menu's name.
pub fn key_group_text(group: KeyGroup) -> &'static str {
    menu_text(match group {
        KeyGroup::File => MenuKind::File,
        KeyGroup::Edit => MenuKind::Edit,
        KeyGroup::Image => MenuKind::Image,
        KeyGroup::View => MenuKind::View,
    })
}

/// A group of the page Keyboard Shortcuts: its heading and its actions with their names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyPageGroup {
    pub group: KeyGroup,
    pub heading: &'static str,
    pub actions: Vec<(KeyAction, String)>,
}

/// The rows of the page Keyboard Shortcuts (ADR 0017 U8-Q7, T281): the actions of
/// [`KeyAction::ALL`] in that order, a new group wherever the group changes.
pub fn key_page_groups() -> Vec<KeyPageGroup> {
    let mut groups: Vec<KeyPageGroup> = Vec::new();
    for action in KeyAction::ALL {
        let group = action.group();
        let row = (action, key_action_text(action));
        match groups.last_mut() {
            Some(last) if last.group == group => last.actions.push(row),
            _ => groups.push(KeyPageGroup {
                group,
                heading: key_group_text(group),
                actions: vec![row],
            }),
        }
    }
    groups
}

/// A text of the window "About RawStride": the version, the commit and the licence notice GPL-3.0
/// §0 calls "Appropriate Legal Notices" (ADR 0031 RL-Q9, T225). A `String`, since some variants
/// carry values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutText<'a> {
    /// The window's title.
    Title,
    /// The program's version (`shell::VERSION`).
    Version { version: &'a str },
    /// The commit the program was built from (`shell::COMMIT`), or `shell::UNKNOWN_COMMIT`.
    Commit { commit: &'a str },
    /// The copyright line; `authors` as Cargo gives them, separated by `:` (`shell::AUTHORS`).
    Copyright { authors: &'a str },
    /// The licence's grant.
    Licence,
    /// The disclaimer of warranty.
    Warranty,
    /// Where the licence is.
    LicenceFile,
    /// Where the source is (`shell::REPOSITORY`).
    Source { repository: &'a str },
    /// Where the third-party notices are (made by RL3, put in the program folder by RL4).
    ThirdParty,
    /// The button that closes the window.
    Close,
}

/// The text of `text` in the window "About RawStride" (ADR 0031 RL-Q9, GPL-3.0 §0, T225).
pub fn about_text(text: AboutText<'_>) -> String {
    match text {
        AboutText::Title => "About RawStride".to_owned(),
        AboutText::Version { version } => format!("Version {version}"),
        AboutText::Commit { commit } if commit == UNKNOWN_COMMIT => {
            "Built from an unknown commit".to_owned()
        }
        AboutText::Commit { commit } => format!("Built from commit {commit}"),
        AboutText::Copyright { authors } => {
            let authors = authors.split(':').collect::<Vec<_>>().join(", ");
            format!("Copyright © 2026 {authors}")
        }
        AboutText::Licence => "RawStride is free software: you can redistribute it and/or modify \
             it under the terms of the GNU General Public License as published by the Free \
             Software Foundation, either version 3 of the License, or (at your option) any later \
             version."
            .to_owned(),
        AboutText::Warranty => "RawStride comes with ABSOLUTELY NO WARRANTY, to the extent \
             permitted by law. See the GNU General Public License for details."
            .to_owned(),
        AboutText::LicenceFile => "The licence is in the file LICENSE in the program folder, and \
             at https://www.gnu.org/licenses/gpl-3.0.html."
            .to_owned(),
        AboutText::Source { repository } => format!("The source code is at {repository}."),
        AboutText::ThirdParty => "RawStride includes software by others under their own \
             licences; their notices are in the file THIRD-PARTY-NOTICES.txt in the program \
             folder."
            .to_owned(),
        AboutText::Close => "Close".to_owned(),
    }
}

/// The tooltip of the disabled "Add…" button when the list of external programs is full
/// (ADR 0019 E-Q1, T200).
pub fn external_program_limit_text(n: usize) -> String {
    if n == 1 {
        "At most 1 program".to_string()
    } else {
        format!("At most {n} programs")
    }
}

/// The message shown when the settings file could not be saved; the settings still apply until
/// RawStride closes (T106).
pub fn settings_save_error_text(error: &str) -> String {
    format!("The settings could not be saved: {error}")
}

/// The text of a fallback encoding in the settings window's drop-down.
pub fn fallback_text(fallback: Fallback) -> &'static str {
    match fallback {
        Fallback::Windows1252 => "Windows-1252 (Western European)",
        Fallback::Latin1 => "ISO 8859-1 (Latin-1)",
    }
}

/// The name of a menu in the menu bar.
pub fn menu_text(menu: MenuKind) -> &'static str {
    match menu {
        MenuKind::File => "File",
        MenuKind::Edit => "Edit",
        MenuKind::Image => "Image",
        MenuKind::View => "View",
        MenuKind::Catalog => "Catalog",
        MenuKind::Help => "Help",
    }
}

/// The name of a submenu.
pub fn submenu_text(submenu: SubmenuKind) -> &'static str {
    match submenu {
        SubmenuKind::Rating => "Rating",
        SubmenuKind::Label => "Label",
        SubmenuKind::Theme => "Theme",
        SubmenuKind::Exposure => "Exposure",
        SubmenuKind::WhiteBalance => "White Balance",
        SubmenuKind::Channel => "Channel",
        SubmenuKind::View => menu_text(MenuKind::View),
    }
}

/// The name of a theme (the menu and the settings window).
pub fn theme_text(theme: Theme) -> &'static str {
    match theme {
        Theme::Dark => "Dark",
        Theme::Light => "Light",
    }
}

/// The text of a menu item (also the command bar's buttons "Import…" and "Open Folder…").
pub fn command_text(command: Command) -> String {
    match command {
        Command::OpenFolder => "Open Folder…".to_owned(),
        Command::ShowInFolders => "Show in Folders".to_owned(),
        Command::ShowInCatalog => "Show in Catalog".to_owned(),
        Command::ShowFolderInCatalog => "Show Folder in Catalog".to_owned(),
        Command::RemoveFromCatalog => "Remove from Catalog…".to_owned(),
        Command::ReloadFolder => "Reload Folder".to_owned(),
        Command::Import => "Import…".to_owned(),
        Command::MetadataTemplate => "Metadata Template…".to_owned(),
        Command::CloseTab => "Close Tab".to_owned(),
        Command::RenameFolder => "Rename Folder…".to_owned(),
        Command::MoveFolderTo => "Move Folder To…".to_owned(),
        Command::DeleteFolder => crate::delete_folder_menu_text().to_owned(),
        Command::Settings => "Settings…".to_owned(),
        Command::Quit => "Exit".to_owned(),
        Command::SelectAll => "Mark All".to_owned(),
        Command::ClearSelection => "Unmark All".to_owned(),
        Command::Metadata => "Metadata…".to_owned(),
        Command::Search => "Search".to_owned(),
        Command::FilterWindow => "Filter…".to_owned(),
        Command::Stars(0) => "No stars".to_owned(),
        Command::Stars(1) => "1 star".to_owned(),
        Command::Stars(stars) => format!("{stars} stars"),
        Command::Reject => "Reject".to_owned(),
        Command::MovePicked => "Move to Picked".to_owned(),
        Command::MoveToSubfolders => "Move Rejected and Picked Images to Subfolders".to_owned(),
        Command::UndoMove => "Undo Move".to_owned(),
        Command::Label(label) => label_name(label).to_owned(),
        Command::ClearLabel => "No label".to_owned(),
        Command::RotateLeft => "Rotate Left".to_owned(),
        Command::RotateRight => "Rotate Right".to_owned(),
        Command::AdjustCaptureTime => "Adjust Capture Time…".to_owned(),
        Command::MatchGpxTrack => {
            use crate::match_gpx_text::{MatchGpxWindowText, match_gpx_window_text};
            match_gpx_window_text(MatchGpxWindowText::MenuItem).to_owned()
        }
        Command::ToggleMode => "RAW ↔ JPEG".to_owned(),
        Command::DeleteToRecycleBin => "Delete to Recycle Bin".to_owned(),
        Command::DeleteRejected => "Delete Rejected Images".to_owned(),
        // Never shown in the menu, which draws `open_in_text(name)`; `command_text` takes no name.
        Command::OpenIn(index) => program_number_text(usize::from(index) + 1),
        Command::OpenInAnother => open_in_another_text().to_owned(),
        Command::ShowInExplorer => "Show in File Explorer".to_owned(),
        Command::ToggleView => "Preview".to_owned(),
        Command::ToggleMap => {
            crate::map_text::map_switch_text(crate::map_text::MapSwitch::Map).to_owned()
        }
        Command::ShowOnMap => crate::location_text::show_on_map_label().to_owned(),
        Command::RemovePosition => crate::location_text::remove_position_label().to_owned(),
        Command::SetOnMap => crate::location_text::set_on_map_label().to_owned(),
        Command::Fit => "Fit".to_owned(),
        Command::ToggleZoom => "Fit ↔ 100%".to_owned(),
        Command::ZoomIn => "Zoom In".to_owned(),
        Command::ZoomOut => "Zoom Out".to_owned(),
        Command::ToggleAnchor => "Zoom at Pointer".to_owned(),
        Command::ClipHighlights => "Show Clipped Highlights".to_owned(),
        Command::ClipShadows => "Show Deep Shadows".to_owned(),
        Command::FocusMarking => "Show Focus Marking".to_owned(),
        Command::FocusPoint => "Show Focus Point".to_owned(),
        Command::ShowCrop => "Show Crop".to_owned(),
        Command::FineDetails => "Show Fine Details".to_owned(),
        Command::Sharpening => "Show Sharpening".to_owned(),
        Command::Shadows => "Show Shadows".to_owned(),
        Command::ExposureBrighter => "Brighter".to_owned(),
        Command::ExposureDarker => "Darker".to_owned(),
        Command::ResetExposure => "Reset Exposure".to_owned(),
        Command::AutoExposure => "Auto Exposure".to_owned(),
        Command::CameraBrightness => "Camera Brightness".to_owned(),
        Command::NextChannel => "Next Channel".to_owned(),
        Command::PreviousChannel => "Previous Channel".to_owned(),
        Command::WhiteBalanceShot => "As Shot".to_owned(),
        Command::AutoWhiteBalance => "Auto White Balance".to_owned(),
        Command::WhiteBalanceDaylight => "Daylight (LibRaw)".to_owned(),
        Command::PickGray => "Pick Gray".to_owned(),
        // The preset menu draws the name from the file.
        Command::WhiteBalancePreset(_) => "White balance preset".to_owned(),
        Command::Channel(channel) => match channel {
            Channel::Color => "Color",
            Channel::Red => "Red",
            Channel::Green => "Green",
            Channel::Blue => "Blue",
            Channel::Luminance => "Luminance",
        }
        .to_owned(),
        Command::ResetAdjustments => "Reset Adjustments".to_owned(),
        Command::Compare => "Compare".to_owned(),
        Command::HoldImage => "Hold Current Image".to_owned(),
        Command::SwapImages => "Swap Images".to_owned(),
        Command::AboveBelow => "Above and Below".to_owned(),
        Command::LockZoom => "Lock Zoom and Position".to_owned(),
        Command::ShowExport => "Show Export".to_owned(),
        Command::ToggleInfo => "Inspector".to_owned(),
        Command::NextTab => "Next Tab".to_owned(),
        Command::PreviousTab => "Previous Tab".to_owned(),
        Command::ToggleColumns => "Side Columns".to_owned(),
        Command::LeftColumn => "Left Column".to_owned(),
        Command::Fullscreen => "Full Screen".to_owned(),
        Command::ThumbnailButtons => "Buttons on Thumbnails".to_owned(),
        Command::EditMarks => "Edit Marks on Thumbnails".to_owned(),
        Command::ExportsAsImages => "Show Exports as Own Images".to_owned(),
        Command::ExportsOnThumbnails => "Show Exports on Thumbnails".to_owned(),
        Command::Theme(theme) => theme_text(theme).to_owned(),
        Command::Sort(key) => sort_key_text(key).to_owned(),
        Command::SortDescending => "Descending".to_owned(),
        Command::LibraryMode(LibraryMode::Folders) => "Folders".to_owned(),
        Command::LibraryMode(LibraryMode::Catalog) => "Catalog".to_owned(),
        Command::SearchCatalog => "Search the Catalog".to_owned(),
        Command::SaveAsCollection => "Save as Smart Collection…".to_owned(),
        Command::UpdateCatalog => "Update Catalog".to_owned(),
        Command::ReadCatalogAgain => "Read Every Image Again…".to_owned(),
        Command::CheckForUpdates => "Check for Updates…".to_owned(),
        Command::About => "About RawStride…".to_owned(),
        // Never shown in the menu, which draws each template file's name.
        Command::ApplyTemplate(_) => "Apply Template".to_owned(),
        Command::ApplyTemplateFile => "Choose File…".to_owned(),
    }
}

/// The hover text of the edit marks on a thumbnail (ADR 0029 §2.3.1, T415).
pub fn edit_marks_hover_text(marks: EditMarks) -> String {
    match (marks.edited, marks.exported, marks.export_older) {
        (true, true, true) => "Edited and exported; the export is older than the edit.",
        (true, true, false) => "Edited and exported.",
        (true, false, _) => "Edited: an edit file lies beside the image.",
        (false, true, _) => "Exported: an export of the image was found.",
        (false, false, _) => "",
    }
    .to_owned()
}

/// The hover text of the edit marks on a thumbnail that shows the export's picture: the marks and
/// the export's file name (ADR 0030 K-Q143, T572). A cell without an export mark does not show an
/// export; its text is the one of `edit_marks_hover_text`.
pub fn export_thumbnail_hover_text(marks: EditMarks, export_name: &str) -> String {
    match (marks.edited, marks.exported, marks.export_older) {
        (true, true, true) => format!(
            "Edited and exported; the export is older than the edit. The thumbnail shows the export {export_name}."
        ),
        (true, true, false) => {
            format!("Edited and exported. The thumbnail shows the export {export_name}.")
        }
        (false, true, _) => format!("Exported. The thumbnail shows the export {export_name}."),
        (_, false, _) => edit_marks_hover_text(marks),
    }
}

/// The status text after rotating originals whose thumbnails show their exports (ADR 0030 K-Q147, T574).
pub fn rotated_export_unchanged_text(count: usize, export_name: &str) -> String {
    if count == 1 {
        format!(
            "The original was rotated. The thumbnail shows its export {export_name}, which is not rotated."
        )
    } else {
        format!(
            "{count} originals were rotated. Their thumbnails show their exports, which are not rotated."
        )
    }
}

/// The hover text of a button on a thumbnail in the contact sheet (ADR 0017 §2.8, T245): the
/// command's menu text and the key its menu item shows, for example "Rotate Left (Ctrl+←)"; with
/// no key, the menu text alone.
pub fn thumb_button_hover_text(command: Command, key: Option<KeyChord>) -> String {
    let command = command_text(command);
    match key {
        Some(chord) => {
            let key = key_text(chord);
            format!("{command} ({key})")
        }
        None => command,
    }
}

/// The key a menu item shows, for example "Ctrl+Shift+Tab", "F11", "5" or "−".
pub fn key_text(chord: KeyChord) -> String {
    let key = match chord.key {
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        Key::Plus => "+",
        Key::Minus => "−",
        Key::Escape => "Esc",
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        other => other.name(),
    };
    match (chord.ctrl, chord.shift, chord.alt) {
        (false, false, false) => key.to_owned(),
        (true, false, false) => format!("Ctrl+{key}"),
        (true, true, false) => format!("Ctrl+Shift+{key}"),
        (false, false, true) => format!("Alt+{key}"),
        (false, true, false) => format!("Shift+{key}"),
        (true, false, true) => format!("Ctrl+Alt+{key}"),
        (false, true, true) => format!("Shift+Alt+{key}"),
        (true, true, true) => format!("Ctrl+Shift+Alt+{key}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn too_many_files_status_text() {
        assert_eq!(
            super::too_many_files_text(),
            "This folder has too many images to show."
        );
    }

    #[test]
    fn show_on_map_uses_the_location_buttons_text() {
        use super::*;
        assert_eq!(command_text(Command::ShowOnMap), "Show on Map");
        assert_eq!(shell_text(ShellText::CopyPosition), "Copy");
        assert_eq!(
            shell_text(ShellText::CopyPositionHover),
            "Copy the position"
        );
        assert_eq!(
            shell_text(ShellText::ShowOnMapHover),
            "Show the image on the map"
        );
        assert_eq!(KeyAction::of_command(Command::ShowOnMap), None);
    }

    #[test]
    fn remove_position_uses_the_location_buttons_text() {
        use super::*;
        assert_eq!(command_text(Command::RemovePosition), "Remove Position");
        assert_eq!(KeyAction::of_command(Command::RemovePosition), None);
    }

    #[test]
    fn set_on_map_uses_the_location_buttons_texts() {
        use super::*;
        assert_eq!(command_text(Command::SetOnMap), "Set on Map…");
        assert_eq!(
            shell_text(ShellText::SetOnMapHover),
            "Click on the map to set the position"
        );
    }

    #[test]
    fn export_commands_have_english_menu_texts() {
        assert_eq!(command_text(Command::ShowExport), "Show Export");
        assert_eq!(
            command_text(Command::ExportsAsImages),
            "Show Exports as Own Images"
        );
        assert_eq!(
            command_text(Command::ExportsOnThumbnails),
            "Show Exports on Thumbnails"
        );
    }

    #[test]
    fn edit_marks_have_english_menu_and_hover_texts() {
        assert_eq!(command_text(Command::EditMarks), "Edit Marks on Thumbnails");
        for (edited, exported, export_older, expected) in [
            (
                true,
                false,
                false,
                "Edited: an edit file lies beside the image.",
            ),
            (
                false,
                true,
                false,
                "Exported: an export of the image was found.",
            ),
            (true, true, false, "Edited and exported."),
            (
                true,
                true,
                true,
                "Edited and exported; the export is older than the edit.",
            ),
            (false, false, false, ""),
        ] {
            assert_eq!(
                edit_marks_hover_text(EditMarks {
                    edited,
                    exported,
                    export_older
                }),
                expected
            );
        }
    }

    #[test]
    fn the_hover_text_of_a_thumbnail_showing_the_export_names_it() {
        for (edited, exported, export_older, expected) in [
            (
                true,
                true,
                true,
                "Edited and exported; the export is older than the edit. The thumbnail shows the \
                 export IMG_1_DxO.jpg.",
            ),
            (
                true,
                true,
                false,
                "Edited and exported. The thumbnail shows the export IMG_1_DxO.jpg.",
            ),
            (
                false,
                true,
                false,
                "Exported. The thumbnail shows the export IMG_1_DxO.jpg.",
            ),
            (
                true,
                false,
                false,
                "Edited: an edit file lies beside the image.",
            ),
            (false, false, false, ""),
        ] {
            let marks = EditMarks {
                edited,
                exported,
                export_older,
            };
            assert_eq!(
                export_thumbnail_hover_text(marks, "IMG_1_DxO.jpg"),
                expected
            );
        }
    }

    #[test]
    fn rotation_status_names_one_export_and_counts_multiple_originals() {
        assert_eq!(
            rotated_export_unchanged_text(1, "IMG_1_DxO.jpg"),
            "The original was rotated. The thumbnail shows its export IMG_1_DxO.jpg, which is not rotated."
        );
        assert_eq!(
            rotated_export_unchanged_text(3, "IMG_1_DxO.jpg"),
            "3 originals were rotated. Their thumbnails show their exports, which are not rotated."
        );
    }

    #[test]
    fn mark_colour_choices_have_english_labels_and_names() {
        assert_eq!(
            settings_text(SettingsText::HighlightColour),
            "Clipped highlights colour"
        );
        assert_eq!(
            settings_text(SettingsText::ShadowColour),
            "Deep shadows colour"
        );
        assert_eq!(
            settings_text(SettingsText::FocusColour),
            "Focus marking colour"
        );
        assert_eq!(
            settings_text(SettingsText::FocusPointColour),
            "Focus point colour"
        );
        assert_eq!(
            MarkColour::ALL.map(mark_colour_name),
            [
                "Red", "Orange", "Yellow", "Green", "Cyan", "Blue", "Magenta", "White"
            ]
        );
    }

    #[test]
    fn search_text_is_shared_by_the_box_command_and_shortcut() {
        assert_eq!(shell_text(ShellText::SearchHint), "Search");
        assert_eq!(command_text(Command::Search), "Search");
        assert_eq!(key_action_text(KeyAction::Search), "Search");
    }

    #[test]
    fn filter_window_text_is_shared_by_the_command_and_shortcut() {
        assert_eq!(command_text(Command::FilterWindow), "Filter…");
        assert_eq!(key_action_text(KeyAction::FilterWindow), "Filter…");
    }

    use super::*;
    use crate::shell::{MENUS, MenuEntry, menu_items};
    use rawstride_metadata::journal::Entry;

    #[test]
    fn every_fixed_text_of_the_shell() {
        let texts = [
            (ShellText::Library, "Library"),
            (ShellText::Tasks, "Tasks"),
            (ShellText::Inspector, "Inspector"),
            (ShellText::NoTasks, "No tasks in progress."),
            (ShellText::OpenFolderTitle, "Open Folder"),
            (ShellText::FilterMenu, "Filter"),
            (ShellText::ShowAll, "Show All"),
            (ShellText::ThemeLabel, "Theme"),
            (ShellText::CollapseLeft, "«"),
            (ShellText::CollapseRight, "»"),
            (ShellText::CollapseHover, "Collapse Column"),
            (ShellText::ExpandLeft, "»"),
            (ShellText::ExpandRight, "«"),
            (ShellText::ExpandHover, "Show Column"),
        ];
        for (text, expected) in texts {
            assert_eq!(shell_text(text), expected, "{text:?}");
        }
        assert_eq!(menu_text(MenuKind::File), "File");
        assert_eq!(menu_text(MenuKind::Edit), "Edit");
        assert_eq!(menu_text(MenuKind::Image), "Image");
        assert_eq!(menu_text(MenuKind::View), "View");
        assert_eq!(menu_text(MenuKind::Help), "Help");
        assert_eq!(submenu_text(SubmenuKind::Rating), "Rating");
        assert_eq!(submenu_text(SubmenuKind::Label), "Label");
        assert_eq!(submenu_text(SubmenuKind::Theme), "Theme");
        assert_eq!(submenu_text(SubmenuKind::Exposure), "Exposure");
        assert_eq!(submenu_text(SubmenuKind::WhiteBalance), "White Balance");
        assert_eq!(submenu_text(SubmenuKind::Channel), "Channel");
        assert_eq!(submenu_text(SubmenuKind::View), "View");
        assert_eq!(theme_text(Theme::Dark), "Dark");
        assert_eq!(theme_text(Theme::Light), "Light");
    }

    /// The template window's menu item (ADR 0017 U13, part U13c, T293).
    #[test]
    fn metadata_template_is_named_with_an_ellipsis() {
        assert_eq!(
            command_text(Command::MetadataTemplate),
            "Metadata Template…"
        );
    }

    #[test]
    fn white_balance_preset_command_has_placeholder_text() {
        assert_eq!(
            command_text(Command::WhiteBalancePreset(0)),
            "White balance preset"
        );
    }

    #[test]
    fn every_menu_item_text_in_menu_order() {
        let texts: Vec<String> = menu_items()
            .into_iter()
            .map(|item| command_text(item.command))
            .collect();
        assert_eq!(
            texts,
            vec![
                "Open Folder…",
                "Reload Folder",
                "Import…",
                "Metadata Template…",
                "Close Tab",
                "Rename Folder…",
                "Move Folder To…",
                "Delete Folder…",
                "Settings…",
                "Exit",
                "Undo Move",
                "Mark All",
                "Unmark All",
                "Metadata…",
                "Match GPX Track…",
                "No stars",
                "1 star",
                "2 stars",
                "3 stars",
                "4 stars",
                "5 stars",
                "Red",
                "Yellow",
                "Green",
                "Blue",
                "Purple",
                "No label",
                "Reject",
                "Move to Picked",
                "Move Rejected and Picked Images to Subfolders",
                "Rotate Left",
                "Rotate Right",
                "Adjust Capture Time…",
                "Show in File Explorer",
                "Delete to Recycle Bin",
                "Delete Rejected Images",
                "Preview",
                "Map",
                "Next Tab",
                "Previous Tab",
                "Folders",
                "Catalog",
                "Side Columns",
                "Left Column",
                "Inspector",
                "Full Screen",
                "Buttons on Thumbnails",
                "Edit Marks on Thumbnails",
                "Show Exports as Own Images",
                "Show Exports on Thumbnails",
                "Dark",
                "Light",
                "Search the Catalog",
                "Save as Smart Collection…",
                "Update Catalog",
                "Read Every Image Again…",
                "Remove from Catalog…",
                "Check for Updates…",
                "About RawStride…",
                "Fit",
                "Fit ↔ 100%",
                "Zoom In",
                "Zoom Out",
                "Zoom at Pointer",
                "Show Clipped Highlights",
                "Show Deep Shadows",
                "Show Focus Marking",
                "Show Focus Point",
                "Show Crop",
                "Show Fine Details",
                "Show Sharpening",
                "Show Shadows",
                "Brighter",
                "Darker",
                "Reset Exposure",
                "Auto Exposure",
                "Camera Brightness",
                "As Shot",
                "Auto White Balance",
                "Daylight (LibRaw)",
                "Pick Gray",
                "Next Channel",
                "Previous Channel",
                "Color",
                "Red",
                "Green",
                "Blue",
                "Luminance",
                "Reset Adjustments",
                "Compare",
                "Hold Current Image",
                "Swap Images",
                "Above and Below",
                "Lock Zoom and Position",
                "Show Export",
                "RAW ↔ JPEG",
            ]
        );
    }

    #[test]
    fn every_menu_key_text_in_menu_order() {
        let keys: Vec<Option<String>> = menu_items()
            .into_iter()
            .map(|item| item.key.map(key_text))
            .collect();
        let expected: Vec<Option<&str>> = vec![
            Some("Ctrl+O"),
            Some("F5"),
            Some("Ctrl+I"),
            // Metadata Template… has no key (T293).
            None,
            Some("Ctrl+W"),
            // Rename Folder…, Move Folder To… and Delete Folder… have no keys (T638, T642, T649).
            None,
            None,
            None,
            None,
            Some("Alt+F4"),
            Some("Ctrl+Z"),
            Some("Ctrl+A"),
            Some("Esc"),
            Some("M"),
            // Match GPX Track… has no key (T679).
            None,
            Some("0"),
            Some("1"),
            Some("2"),
            Some("3"),
            Some("4"),
            Some("5"),
            Some("6"),
            Some("7"),
            Some("8"),
            Some("9"),
            Some("Ctrl+5"),
            Some("Ctrl+0"),
            Some("X"),
            Some("P"),
            None,
            Some("Ctrl+←"),
            Some("Ctrl+→"),
            None,
            None,
            Some("Delete"),
            None,
            Some("G"),
            Some("T"),
            Some("Ctrl+Tab"),
            Some("Ctrl+Shift+Tab"),
            // Folders and Catalog (T620).
            None,
            None,
            Some("H"),
            None,
            Some("I"),
            Some("F11"),
            None,
            None,
            None,
            None,
            None,
            None,
            // Catalog (T464)
            Some("Ctrl+Shift+K"),
            // Save as Smart Collection… (T705)
            None,
            None,
            None,
            None,
            // Check for Updates… (T432)
            None,
            None,
            Some("F"),
            Some("Z"),
            Some("+"),
            Some("−"),
            Some("A"),
            Some("J"),
            Some("Shift+J"),
            Some("E"),
            Some("Shift+E"),
            Some("Shift+C"),
            Some("D"),
            Some("U"),
            Some("O"),
            Some("Ctrl+↑"),
            Some("Ctrl+↓"),
            Some("Shift+Backspace"),
            Some("B"),
            Some("Shift+B"),
            None,
            Some("W"),
            None,
            Some("Shift+W"),
            Some("N"),
            Some("Shift+N"),
            None,
            None,
            None,
            None,
            None,
            Some("Backspace"),
            Some("C"),
            Some("K"),
            Some("Shift+K"),
            Some("V"),
            Some("L"),
            Some("Shift+R"),
            Some("R"),
        ];
        let expected: Vec<Option<String>> = expected
            .into_iter()
            .map(|key| key.map(str::to_owned))
            .collect();
        assert_eq!(keys, expected);
        assert!(
            MENUS
                .iter()
                .any(|menu| menu.entries.contains(&MenuEntry::Filter))
        );
    }

    /// The hover texts of the four buttons on a thumbnail, each key taken from the command's item
    /// in the menu bar (ADR 0017 §2.8, T245).
    #[test]
    fn the_hover_texts_of_the_thumbnail_buttons() {
        let key_of = |command: Command| {
            menu_items()
                .into_iter()
                .find(|item| item.command == command)
                .and_then(|item| item.key)
        };
        let texts: Vec<String> = [
            Command::RotateLeft,
            Command::RotateRight,
            Command::Metadata,
            Command::ToggleView,
        ]
        .into_iter()
        .map(|command| thumb_button_hover_text(command, key_of(command)))
        .collect();
        assert_eq!(
            texts,
            [
                "Rotate Left (Ctrl+←)",
                "Rotate Right (Ctrl+→)",
                "Metadata… (M)",
                "Preview (G)",
            ]
        );
    }

    #[test]
    fn a_thumbnail_button_hover_text_without_a_key_is_the_menu_text() {
        assert_eq!(
            thumb_button_hover_text(Command::RotateLeft, None),
            "Rotate Left"
        );
        assert_eq!(
            thumb_button_hover_text(Command::ThumbnailButtons, None),
            "Buttons on Thumbnails"
        );
    }

    #[test]
    fn the_sort_texts_of_the_command_bar_the_menu_and_the_status_bar() {
        use crate::sort::SORT_KEYS;
        let names: Vec<&str> = SORT_KEYS.into_iter().map(sort_key_text).collect();
        assert_eq!(
            names,
            [
                "File Name",
                "Capture Time",
                "Modified",
                "File Type",
                "Rating"
            ]
        );
        for key in SORT_KEYS {
            assert_eq!(command_text(Command::Sort(key)), sort_key_text(key));
        }
        assert_eq!(sort_button_text(SortKey::Capture), "Sort: Capture Time");
        assert_eq!(sort_button_text(SortKey::Name), "Sort: File Name");
        assert_eq!(shell_text(ShellText::SortMenu), "Sort By");
        assert_eq!(command_text(Command::SortDescending), "Descending");
        assert_eq!(sort_direction_text(false), "↑");
        assert_eq!(sort_direction_text(true), "↓");
        assert_eq!(sort_direction_hover(false), "Ascending");
        assert_eq!(sort_direction_hover(true), "Descending");
        assert_eq!(sorting_text(3, 120), "Sorting by capture time: 3 of 120");
        assert!(
            MENUS
                .iter()
                .any(|menu| menu.entries.contains(&MenuEntry::Sort))
        );
    }

    /// The clipping overlays' menu items (ADR 0017 U7b-Q10, T148).
    #[test]
    fn the_clipping_menu_items_and_their_keys() {
        assert_eq!(
            command_text(Command::ClipHighlights),
            "Show Clipped Highlights"
        );
        assert_eq!(command_text(Command::ClipShadows), "Show Deep Shadows");
        let key_of = |command| {
            menu_items()
                .into_iter()
                .find(|item| item.command == command)
                .and_then(|item| item.key)
                .map(key_text)
        };
        assert_eq!(key_of(Command::ClipHighlights).as_deref(), Some("J"));
        assert_eq!(key_of(Command::ClipShadows).as_deref(), Some("Shift+J"));
    }

    /// The focus marking's menu item (ADR 0017 §2.6, U9-Q1, T168).
    #[test]
    fn the_focus_marking_menu_item_and_its_key() {
        assert_eq!(command_text(Command::FocusMarking), "Show Focus Marking");
        let key = menu_items()
            .into_iter()
            .find(|item| item.command == Command::FocusMarking)
            .and_then(|item| item.key)
            .map(key_text);
        assert_eq!(key.as_deref(), Some("E"));
    }

    /// Save as Smart Collection… is no key's (ADR 0030 K-Q212, T705).
    #[test]
    fn the_save_as_smart_collection_menu_item_has_no_key() {
        assert_eq!(
            command_text(Command::SaveAsCollection),
            "Save as Smart Collection…"
        );
        let item = menu_items()
            .into_iter()
            .find(|item| item.command == Command::SaveAsCollection)
            .expect("the menu item");
        assert_eq!(item.key, None);
        assert_eq!(
            crate::menu_key(item, &crate::keymap::KeyMap::default()),
            None
        );
    }

    #[test]
    fn the_show_crop_menu_item() {
        assert_eq!(command_text(Command::ShowCrop), "Show Crop");
    }

    #[test]
    fn the_focus_point_menu_item_and_colour_setting() {
        assert_eq!(command_text(Command::FocusPoint), "Show Focus Point");
        assert_eq!(
            settings_text(SettingsText::FocusPointColour),
            "Focus point colour"
        );
    }

    /// Fine details' menu item (ADR 0027 W2-Q4, T314).
    #[test]
    fn the_fine_details_menu_item_and_its_key() {
        assert_eq!(command_text(Command::FineDetails), "Show Fine Details");
        let key = menu_items()
            .into_iter()
            .find(|item| item.command == Command::FineDetails)
            .and_then(|item| item.key)
            .map(key_text);
        assert_eq!(key.as_deref(), Some("D"));
    }

    /// Sharpening's menu item and the reset of the adjustments (ADR 0027 W3-Q5, W3-Q8, T318).
    #[test]
    fn the_sharpening_and_reset_adjustments_menu_items_and_their_keys() {
        assert_eq!(command_text(Command::Sharpening), "Show Sharpening");
        assert_eq!(command_text(Command::ResetAdjustments), "Reset Adjustments");
        let key_of = |command| {
            menu_items()
                .into_iter()
                .find(|item| item.command == command)
                .and_then(|item| item.key)
                .map(key_text)
        };
        assert_eq!(key_of(Command::Sharpening).as_deref(), Some("U"));
        assert_eq!(
            key_of(Command::ResetAdjustments).as_deref(),
            Some("Backspace")
        );
    }

    /// The compare's menu items (ADR 0017 U6-Q12, T153, T154).
    #[test]
    fn the_compare_menu_items_and_their_keys() {
        let key_of = |command| {
            menu_items()
                .into_iter()
                .find(|item| item.command == command)
                .and_then(|item| item.key)
                .map(key_text)
        };
        for (command, text, key) in [
            (Command::Compare, "Compare", "C"),
            (Command::HoldImage, "Hold Current Image", "K"),
            (Command::SwapImages, "Swap Images", "Shift+K"),
            (Command::AboveBelow, "Above and Below", "V"),
            (Command::LockZoom, "Lock Zoom and Position", "L"),
        ] {
            assert_eq!(command_text(command), text);
            assert_eq!(key_of(command).as_deref(), Some(key), "{text}");
        }
    }

    #[test]
    fn key_text_of_every_modifier_combination() {
        let chord = |ctrl, shift, alt| KeyChord {
            key: Key::K,
            ctrl,
            shift,
            alt,
        };
        assert_eq!(key_text(chord(false, false, false)), "K");
        assert_eq!(key_text(chord(true, false, false)), "Ctrl+K");
        assert_eq!(key_text(chord(true, true, false)), "Ctrl+Shift+K");
        assert_eq!(key_text(chord(false, false, true)), "Alt+K");
        assert_eq!(key_text(chord(false, true, false)), "Shift+K");
        assert_eq!(key_text(chord(true, false, true)), "Ctrl+Alt+K");
        assert_eq!(key_text(chord(false, true, true)), "Shift+Alt+K");
        assert_eq!(key_text(chord(true, true, true)), "Ctrl+Shift+Alt+K");
    }

    /// ↑ and ↓ are shown as arrows, as ← and → are, since a key the user gives may be one (T280).
    #[test]
    fn key_text_of_the_up_and_down_arrows() {
        let chord = |key, shift| KeyChord {
            key,
            ctrl: false,
            shift,
            alt: false,
        };
        assert_eq!(key_text(chord(Key::ArrowUp, false)), "↑");
        assert_eq!(key_text(chord(Key::ArrowDown, false)), "↓");
        assert_eq!(key_text(chord(Key::ArrowUp, true)), "Shift+↑");
    }

    /// Rotate Left and Rotate Right (ADR 0024 §2.1, O-Q1, T237): their texts, and their keys
    /// shown with arrows, not egui's key names.
    #[test]
    fn the_rotate_texts_and_keys() {
        assert_eq!(command_text(Command::RotateLeft), "Rotate Left");
        assert_eq!(command_text(Command::RotateRight), "Rotate Right");
        let ctrl = |key| KeyChord {
            key,
            ctrl: true,
            shift: false,
            alt: false,
        };
        assert_eq!(key_text(ctrl(Key::ArrowLeft)), "Ctrl+←");
        assert_eq!(key_text(ctrl(Key::ArrowRight)), "Ctrl+→");
    }

    /// The texts of the two commands of the external programs (ADR 0019 §2.2, T202): a program
    /// by its number (never shown in the menu, which draws `open_in_text(name)`) and "Open in
    /// Another Program…"; the key shows as "Ctrl+E".
    #[test]
    fn the_open_in_command_texts_and_key() {
        use crate::shell::OPEN_IN_KEY;
        assert_eq!(command_text(Command::OpenIn(0)), "Open in Program 1");
        assert_eq!(command_text(Command::OpenIn(4)), "Open in Program 5");
        assert_eq!(
            command_text(Command::OpenInAnother),
            "Open in Another Program…"
        );
        assert_eq!(key_text(OPEN_IN_KEY), "Ctrl+E");
    }

    /// The right-click menu's submenu Apply Template and its two commands (ADR 0017 U13-Q8,
    /// U13-Q27, T303): a listed file (never shown, the menu draws the file's name) and Choose
    /// File….
    #[test]
    fn the_apply_template_texts() {
        assert_eq!(shell_text(ShellText::ApplyTemplate), "Apply Template");
        assert_eq!(command_text(Command::ApplyTemplate(0)), "Apply Template");
        assert_eq!(command_text(Command::ApplyTemplate(7)), "Apply Template");
        assert_eq!(command_text(Command::ApplyTemplateFile), "Choose File…");
    }

    /// Visa ▸ Förhandsvisning (G) opens and closes the preview (ADR 0017 §2.2, T111); the old
    /// "Kontaktark ↔ lupp" is gone.
    #[test]
    fn the_view_menu_opens_the_preview_with_g() {
        let Some(view) = MENUS.iter().find(|menu| menu.kind == MenuKind::View) else {
            panic!("there is a Visa menu");
        };
        let Some(MenuEntry::Item(first)) = view.entries.first() else {
            panic!("Visa starts with an item");
        };
        assert_eq!(first.command, Command::ToggleView);
        assert_eq!(command_text(first.command), "Preview");
        assert_eq!(first.key.map(key_text).as_deref(), Some("G"));
        let Some(MenuEntry::Item(map)) = view.entries.get(1) else {
            panic!("Map follows Preview");
        };
        assert_eq!(map.command, Command::ToggleMap);
        assert_eq!(command_text(map.command), "Map");
        assert_eq!(map.key.map(key_text).as_deref(), Some("T"));
        assert_eq!(key_action_text(KeyAction::Map), "Map");
        assert!(
            menu_items()
                .iter()
                .all(|item| !command_text(item.command).contains("lupp"))
        );
    }

    #[test]
    fn the_window_title_names_the_profile() {
        assert_eq!(
            window_title(&ProfileSource::File("Monitor 1.icc".to_string())),
            "RawStride  ·  Display profile: Monitor 1.icc"
        );
        assert_eq!(
            window_title(&ProfileSource::Missing),
            "RawStride  ·  No display profile – shown as sRGB"
        );
        assert_eq!(
            window_title(&ProfileSource::Unusable("detail".to_string())),
            "RawStride  ·  The display profile could not be used – shown as sRGB"
        );
    }

    fn entry(folder: &Path) -> Entry {
        Entry {
            original: folder.join("bild.jpg"),
            copy: folder.join("bild.pwtmp-1.jpg"),
            backup: folder.join("bild.pwbak-1.jpg"),
            original_existed: true,
        }
    }

    #[test]
    fn exiftool_message_names_a_start_error() {
        let result = Err("ExifTool: could not start exiftool: program not found".to_string());
        assert_eq!(
            exiftool_message(&result),
            Some((
                "ExifTool is missing",
                "ExifTool could not be started: ExifTool: could not start exiftool: program not \
                 found. Ratings and metadata cannot be read or saved."
                    .to_string()
            ))
        );
    }

    #[test]
    fn exiftool_message_says_that_12_40_is_too_old() {
        let result = Ok(ToolVersion {
            major: 12,
            minor: 40,
        });
        assert_eq!(
            exiftool_message(&result),
            Some((
                "ExifTool is too old",
                "ExifTool 12.40 is too old. RawStride needs version 13.64 or later. \
                 Ratings and metadata are not saved until ExifTool has been updated."
                    .to_string()
            ))
        );
    }

    #[test]
    fn exiftool_message_is_none_from_13_64() {
        for (major, minor) in [(13, 64), (13, 70)] {
            assert_eq!(exiftool_message(&Ok(ToolVersion { major, minor })), None);
        }
    }

    /// ADR 0007 §9.7 Q20 (T271): 13.59 is below the lowest version and gets the message.
    #[test]
    fn exiftool_message_says_that_13_59_is_too_old() {
        let result = Ok(ToolVersion {
            major: 13,
            minor: 59,
        });
        assert_eq!(
            exiftool_message(&result),
            Some((
                "ExifTool is too old",
                "ExifTool 13.59 is too old. RawStride needs version 13.64 or later. \
                 Ratings and metadata are not saved until ExifTool has been updated."
                    .to_string()
            ))
        );
    }

    #[test]
    fn the_settings_window_has_the_texts_of_the_task() {
        assert_eq!(settings_text(SettingsText::Title), "Settings");
        assert_eq!(
            settings_text(SettingsText::CreateIim),
            "Create IPTC-IIM for compatibility with older systems"
        );
        assert_eq!(
            settings_text(SettingsText::CreateIimNote),
            "Applies to JPEG, TIFF and DNG files without IIM. Off by default."
        );
        assert_eq!(
            settings_text(SettingsText::Encoding),
            "Character encoding for older IPTC and Exif text"
        );
        assert_eq!(settings_text(SettingsText::Save), "Save");
        assert_eq!(settings_text(SettingsText::Cancel), "Cancel");
        assert_eq!(
            settings_save_error_text("åtkomst nekad"),
            "The settings could not be saved: åtkomst nekad"
        );
    }

    #[test]
    fn editor_profile_settings_have_the_texts_of_t411() {
        for (variant, expected) in [
            (SettingsText::EditFileRule, "Edit File"),
            (SettingsText::ExportRule, "Export"),
            (SettingsText::UseDxoProfile, "Use DxO PhotoLab Profile"),
            (
                SettingsText::DxoSyncNote,
                r#"DxO PhotoLab's setting "Synchronize metadata with XMP sidecar files" must be on, or it can write its own values over RawStride's."#,
            ),
            (
                SettingsText::ProfileNote,
                r#"Edit File and Export name the files a program leaves beside an image: {file} is the image's file name, {base} the name without its extension, {ext} the extension, and a subfolder may come first, as in Exports\{base}.jpg. An edit file's suffix is added to Companion File Suffixes on Save."#,
            ),
            (
                SettingsText::PatternInvalid,
                "A pattern on the page External Programs is not valid.",
            ),
        ] {
            assert_eq!(settings_text(variant), expected);
        }
    }

    #[test]
    fn pattern_errors_have_the_texts_of_t411() {
        for (error, expected) in [
            (PatternError::Empty, "The pattern is empty."),
            (
                PatternError::EmptyPart,
                "A folder or file name in the pattern is empty.",
            ),
            (
                PatternError::ForbiddenCharacter,
                "A name in the pattern holds a character not allowed in file names, or starts or ends with a space, or ends with a dot.",
            ),
            (
                PatternError::BadFolderName,
                "A subfolder cannot be . or .. or hold braces.",
            ),
            (
                PatternError::NamesTheImage,
                "The pattern names the image itself.",
            ),
            (
                PatternError::BadPlaceholder,
                "Only {file}, {base} and {ext} can stand in braces.",
            ),
            (
                PatternError::NoFileOrBase,
                "The file name needs {file} or {base}.",
            ),
        ] {
            assert_eq!(pattern_error_text(error), expected);
        }
    }

    #[test]
    fn the_external_programs_section_has_the_texts_of_t200() {
        let texts = [
            (SettingsText::ExternalPrograms, "External Programs"),
            (SettingsText::AddProgram, "Add…"),
            (SettingsText::MoveUp, "Move Up"),
            (SettingsText::RemoveProgram, "Remove"),
            (SettingsText::NoPrograms, "No programs added."),
            (SettingsText::ChooseProgram, "Choose a Program"),
            (SettingsText::ProgramsFilter, "Programs"),
        ];
        for (text, expected) in texts {
            assert_eq!(settings_text(text), expected, "{text:?}");
        }
        assert_eq!(external_program_limit_text(1), "At most 1 program");
        assert_eq!(external_program_limit_text(5), "At most 5 programs");
    }

    /// The Settings window's pages in the order of their buttons, each with its own name, and
    /// "Restore Defaults" (ADR 0017 U10b-Q6, T278).
    #[test]
    fn the_settings_pages_are_in_order_with_distinct_names() {
        assert_eq!(
            SettingsPage::ALL,
            [
                SettingsPage::General,
                SettingsPage::ExternalPrograms,
                SettingsPage::MetadataWindow,
                SettingsPage::KeyboardShortcuts,
                SettingsPage::Preview,
                SettingsPage::MarksAndHistogram,
                SettingsPage::Catalog,
                SettingsPage::Map,
            ]
        );
        let names: Vec<&str> = SettingsPage::ALL
            .into_iter()
            .map(|page| settings_text(SettingsText::Page(page)))
            .collect();
        assert_eq!(
            names,
            [
                "General",
                "External Programs",
                "Metadata Window",
                "Keyboard Shortcuts",
                "Preview",
                "Marks and Histogram",
                "Catalog",
                "Map",
            ]
        );
        for (index, name) in names.iter().enumerate() {
            assert!(!name.is_empty(), "{name:?}");
            assert!(!names[..index].contains(name), "{name:?} twice");
        }
        assert_eq!(
            settings_text(SettingsText::RestoreDefaults),
            "Restore Defaults"
        );
    }

    #[test]
    fn the_marks_and_histogram_page_has_its_name() {
        assert_eq!(
            settings_text(SettingsText::Page(SettingsPage::MarksAndHistogram)),
            "Marks and Histogram"
        );
    }

    /// The headings, notes and control labels for Sharpening, Shadows and Exposure on the
    /// Preview page (ADR 0027 §3.3, T317, §3.4, T334 and §4.4, T340).
    #[test]
    fn the_preview_page_has_the_sharpening_texts() {
        assert_eq!(
            settings_text(SettingsText::Page(SettingsPage::Preview)),
            "Preview"
        );
        assert_eq!(settings_text(SettingsText::SharpeningHeading), "Sharpening");
        assert_eq!(
            settings_text(SettingsText::SharpeningNote),
            "Used in the preview while sharpening is turned on. Not saved in the images."
        );
        assert_eq!(settings_text(SettingsText::SharpenAmount), "Amount (%)");
        assert_eq!(
            settings_text(SettingsText::SharpenRadius),
            "Radius (pixels)"
        );
        assert_eq!(
            settings_text(SettingsText::SharpenThreshold),
            "Threshold (levels)"
        );
        assert_eq!(settings_text(SettingsText::ShadowsHeading), "Shadows");
        assert_eq!(
            settings_text(SettingsText::ShadowsNote),
            "Lifts the dark tones of the preview in RAW mode while the shadows are turned on. Not saved in the images."
        );
        assert_eq!(settings_text(SettingsText::ShadowsAmount), "Amount");
        assert_eq!(settings_text(SettingsText::ExposureHeading), "Exposure");
        assert_eq!(
            settings_text(SettingsText::ExposureNote),
            "Auto exposure sets the RAW preview's brightness from the RAW histogram. B turns it on or off for the session. Not saved in the images."
        );
        assert_eq!(
            settings_text(SettingsText::AutoExposureAtStart),
            "Auto exposure at start"
        );
    }

    #[test]
    fn marks_settings_texts() {
        for (text, expected) in [
            (SettingsText::MarksHeading, "Marks"),
            (
                SettingsText::MarksNote,
                "The clipping and deep-shadow levels apply to RAW data. JPEG and TIFF files are marked at their top and bottom values.",
            ),
            (SettingsText::ClippingLevel, "Clipping level"),
            (SettingsText::ClippingLevelSuffix, " %"),
            (SettingsText::DeepShadowsLevel, "Deep shadows"),
            (SettingsText::DeepShadowsSuffix, " EV below the white level"),
            (SettingsText::FocusThreshold, "Focus threshold"),
            (SettingsText::FocusThresholdNote, "Lower marks more edges."),
        ] {
            assert_eq!(settings_text(text), expected);
        }
    }

    /// The page Map's texts (ADR 0028 L9, L9-Q3, L9-Q7, T589).
    #[test]
    fn map_settings_texts() {
        for (text, expected) in [
            (SettingsText::Page(SettingsPage::Map), "Map"),
            (SettingsText::BuiltInMap, "Built-in map"),
            (
                SettingsText::StreetMap,
                "Street map from the internet (OpenStreetMap)",
            ),
            (
                SettingsText::StreetMapNote,
                "Map tiles are fetched from OpenStreetMap's servers. They see this PC's IP address and which area is viewed. No images or positions are sent.",
            ),
            (SettingsText::MapCacheSize, "Disk space for map tiles"),
            (SettingsText::MapCacheSizeSuffix, " MB"),
            (SettingsText::EmptyMapCache, "Empty"),
            (
                SettingsText::MapCacheNote,
                "Map tiles already seen are kept on this PC and shown without network. When the space is used up, the tiles used longest ago are removed.",
            ),
            (
                SettingsText::MapCacheEmptied,
                "The kept map tiles were removed.",
            ),
            (
                SettingsText::MapEmptyStopped,
                "the job stopped before it finished",
            ),
        ] {
            assert_eq!(settings_text(text), expected);
        }
        assert_eq!(
            map_empty_error_text("Access is denied. (os error 5)"),
            "The map tiles could not be removed: Access is denied. (os error 5)"
        );
    }

    #[test]
    fn histogram_settings_texts() {
        for (text, expected) in [
            (SettingsText::HistogramHeading, "Histogram"),
            (SettingsText::HistogramScale, "Scale"),
            (SettingsText::HistogramStandard, "Standard"),
            (SettingsText::HistogramEv, "EV"),
            (
                SettingsText::HistogramNote,
                "EV shows the stops below the white level, down to the deep-shadow level.",
            ),
        ] {
            assert_eq!(settings_text(text), expected);
        }
    }

    /// The page Keyboard Shortcuts lists every action of `KeyAction::ALL` in that order, under the
    /// headings File, Edit, Image and View, each with a name of its own (ADR 0017 U8-Q7, T281).
    #[test]
    fn the_keyboard_shortcuts_page_lists_every_action_in_order_under_its_menu() {
        let groups = key_page_groups();
        let headings: Vec<&str> = groups.iter().map(|group| group.heading).collect();
        assert_eq!(headings, ["File", "Edit", "Image", "View"]);
        let mut actions = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for group in &groups {
            assert_eq!(group.heading, key_group_text(group.group));
            for (action, name) in &group.actions {
                assert_eq!(action.group(), group.group, "{action:?}");
                assert!(!name.is_empty(), "{action:?}");
                assert_eq!(*name, key_action_text(*action));
                assert!(!names.contains(name), "{name:?} twice");
                actions.push(*action);
                names.push(name.clone());
            }
        }
        assert_eq!(actions, KeyAction::ALL);
        assert_eq!(key_action_text(KeyAction::OpenIn), "Open in First Program");
        assert_eq!(key_action_text(KeyAction::MarkedOnly), "Marked only");
        assert_eq!(
            key_action_text(KeyAction::ExposureBrighter),
            "Exposure: Brighter"
        );
        assert_eq!(
            key_action_text(KeyAction::ExposureDarker),
            "Exposure: Darker"
        );
        assert_eq!(key_action_text(KeyAction::Fit), "Fit");
        assert_eq!(key_action_text(KeyAction::Stars0), "No stars");
        assert_eq!(key_action_text(KeyAction::Delete), "Delete to Recycle Bin");
    }

    /// Each reason a key is refused on the page Keyboard Shortcuts (U8-Q4, U8-Q5, T281).
    #[test]
    fn each_key_refusal_has_its_text() {
        assert_eq!(
            key_refusal_text(KeyRefusal::CtrlAlt),
            "Ctrl+Alt is not allowed"
        );
        assert_eq!(
            key_refusal_text(KeyRefusal::Modifier),
            "Shift, Ctrl or Alt alone is not allowed"
        );
        assert_eq!(
            key_refusal_text(KeyRefusal::Fixed),
            "This key cannot be changed"
        );
        assert_eq!(
            key_refusal_text(KeyRefusal::Taken(KeyAction::Compare)),
            "Used by Compare"
        );
        assert_eq!(
            key_refusal_text(KeyRefusal::Taken(KeyAction::MarkedOnly)),
            "Used by Marked only"
        );
    }

    /// The other texts of the page Keyboard Shortcuts and of the field Companion File Suffixes
    /// (T281).
    #[test]
    fn the_keyboard_shortcuts_and_suffixes_texts() {
        let texts = [
            (SettingsText::ChangeKey, "Change"),
            (SettingsText::ClearKey, "Clear"),
            (SettingsText::PressKey, "Press a key…"),
            (SettingsText::NoKey, "–"),
            (SettingsText::CompanionSuffixes, "Companion File Suffixes"),
            (
                SettingsText::CompanionSuffixesNote,
                "Files with these suffixes move with an image; empty means the default",
            ),
        ];
        for (text, expected) in texts {
            assert_eq!(settings_text(text), expected, "{text:?}");
        }
        assert_eq!(
            keys_save_error_text("åtkomst nekad"),
            "The keyboard shortcuts could not be saved: åtkomst nekad"
        );
    }

    /// The headings of the page Keyboard Shortcuts' three columns (ADR 0017 U8-Q15, T286).
    #[test]
    fn the_keyboard_shortcuts_column_headings() {
        let texts = [
            (SettingsText::KeyActionHeading, "Action"),
            (SettingsText::FirstKeyHeading, "First Key"),
            (SettingsText::SecondKeyHeading, "Second Key"),
        ];
        for (text, expected) in texts {
            assert_eq!(settings_text(text), expected, "{text:?}");
        }
    }

    #[test]
    fn update_check_texts_are_in_english() {
        assert_eq!(command_text(Command::CheckForUpdates), "Check for Updates…");
        assert_eq!(update_window_title(), "Check for Updates");
        assert_eq!(
            version_text(Version {
                major: 2,
                minor: 10,
                patch: 3
            }),
            "2.10.3"
        );
        for (text, expected) in [
            (UpdateText::Checking, "Checking for updates…"),
            (
                UpdateText::Newer {
                    latest: "2.10.3",
                    current: "1.0.0",
                },
                "RawStride 2.10.3 is available. You have version 1.0.0.",
            ),
            (
                UpdateText::UpToDate { current: "1.0.0" },
                "RawStride is up to date (version 1.0.0).",
            ),
            (UpdateText::Failed, "Could not check for updates."),
            (UpdateText::OpenPage, "Open the Release Page"),
            (UpdateText::Close, "Close"),
            (
                UpdateText::Notice { latest: "2.10.3" },
                "RawStride 2.10.3 is available.",
            ),
            (UpdateText::NoticePage, "Release Page"),
            (UpdateText::HideNotice, "×"),
            (UpdateText::HideNoticeHover, "Hide until the next check"),
            (
                UpdateText::OpenFailed {
                    error: "access denied",
                },
                "Could not open the release page: access denied",
            ),
            (
                UpdateText::OpenUnsupported,
                "Opening a web page is possible only on Windows.",
            ),
            (UpdateText::StartupSetting, "Check for updates at startup"),
            (
                UpdateText::StartupSettingNote,
                "At most once a day, RawStride asks GitHub whether a newer version has been \
                 published. GitHub sees this PC's IP address. Nothing is downloaded or installed.",
            ),
        ] {
            assert_eq!(update_text(text), expected, "{text:?}");
        }
    }

    #[test]
    fn update_check_error_texts_explain_each_reason() {
        for (error, expected) in [
            (
                CheckError::Unsupported,
                "Checking for updates works only on Windows.",
            ),
            (
                CheckError::BadRepository,
                "This copy of RawStride has no valid version or address to check.",
            ),
            (
                CheckError::BadProgramVersion,
                "This copy of RawStride has no valid version or address to check.",
            ),
            (
                CheckError::Network { code: 12007 },
                "GitHub could not be found. Is the PC connected to the internet?",
            ),
            (
                CheckError::Network { code: 12002 },
                "GitHub did not answer in time.",
            ),
            (
                CheckError::Network { code: 12029 },
                "Could not connect to GitHub.",
            ),
            (
                CheckError::Network { code: 12175 },
                "The secure connection to GitHub failed.",
            ),
            (CheckError::Network { code: 42 }, "Network error 42."),
            (
                CheckError::Status(404),
                "No release has been published yet.",
            ),
            (
                CheckError::Status(403),
                "GitHub's limit on checks has been reached. Try again later.",
            ),
            (
                CheckError::Status(429),
                "GitHub's limit on checks has been reached. Try again later.",
            ),
            (CheckError::Status(500), "GitHub answered with status 500."),
            (CheckError::TooLarge, "GitHub's answer could not be read."),
            (CheckError::BadAnswer, "GitHub's answer could not be read."),
            (
                CheckError::BadTag("latest".to_owned()),
                "The latest release's tag \"latest\" is not a version number.",
            ),
            (CheckError::NoResult, "The check could not be run."),
        ] {
            assert_eq!(update_error_text(&error), expected, "{error:?}");
        }
    }

    /// Every text of the window "About RawStride", with sample values, not the real authors
    /// (ADR 0031 RL-Q9, T225).
    #[test]
    fn the_about_window_has_the_texts_of_the_task() {
        assert_eq!(about_text(AboutText::Title), "About RawStride");
        assert_eq!(
            about_text(AboutText::Version { version: "1.2.3" }),
            "Version 1.2.3"
        );
        assert_eq!(
            about_text(AboutText::Commit {
                commit: "0123456789ab"
            }),
            "Built from commit 0123456789ab"
        );
        assert_eq!(
            about_text(AboutText::Commit {
                commit: UNKNOWN_COMMIT
            }),
            "Built from an unknown commit"
        );
        assert_eq!(
            about_text(AboutText::Copyright { authors: "A" }),
            "Copyright © 2026 A"
        );
        assert_eq!(
            about_text(AboutText::Copyright { authors: "A:B" }),
            "Copyright © 2026 A, B"
        );
        assert_eq!(
            about_text(AboutText::Licence),
            "RawStride is free software: you can redistribute it and/or modify it under the terms \
             of the GNU General Public License as published by the Free Software Foundation, \
             either version 3 of the License, or (at your option) any later version."
        );
        assert_eq!(
            about_text(AboutText::Warranty),
            "RawStride comes with ABSOLUTELY NO WARRANTY, to the extent permitted by law. See the \
             GNU General Public License for details."
        );
        assert_eq!(
            about_text(AboutText::LicenceFile),
            "The licence is in the file LICENSE in the program folder, and at \
             https://www.gnu.org/licenses/gpl-3.0.html."
        );
        assert_eq!(
            about_text(AboutText::Source {
                repository: "https://example.com/source"
            }),
            "The source code is at https://example.com/source."
        );
        assert_eq!(
            about_text(AboutText::ThirdParty),
            "RawStride includes software by others under their own licences; their notices are in \
             the file THIRD-PARTY-NOTICES.txt in the program folder."
        );
        assert_eq!(about_text(AboutText::Close), "Close");
    }

    #[test]
    fn recovery_lists_a_file_that_needs_the_user_without_a_backup() {
        let folder = std::env::temp_dir().join("rawstride-recovery");
        let recovered = [Recovered::NeedsUser {
            entry: entry(&folder),
        }];

        let text = recovery_text(&recovered, |_| false);

        assert_eq!(
            text,
            Some(format!(
                "RawStride closed in the middle of a metadata write. Check these files:\n{}",
                folder.join("bild.jpg").display()
            ))
        );
    }

    #[test]
    fn recovery_names_the_backup_when_it_exists() {
        let folder = std::env::temp_dir().join("rawstride-recovery");
        let backup = folder.join("bild.pwbak-1.jpg");
        let recovered = [Recovered::NeedsUser {
            entry: entry(&folder),
        }];

        let text = recovery_text(&recovered, |path| path == backup);

        assert_eq!(
            text,
            Some(format!(
                "RawStride closed in the middle of a metadata write. Check these \
                 files:\n{} (backup: {})",
                folder.join("bild.jpg").display(),
                backup.display()
            ))
        );
    }

    /// The backup was seen when it was kept, so it is named without asking again.
    #[test]
    fn recovery_names_a_sidecar_and_its_kept_backup() {
        let folder = std::env::temp_dir().join("rawstride-recovery");
        let (original, backup) = (folder.join("bild.xmp"), folder.join("bild.pwbak-1.xmp"));
        let recovered = [Recovered::BackupKept {
            entry: Entry {
                original: original.clone(),
                backup: backup.clone(),
                ..entry(&folder)
            },
            deleted: Vec::new(),
        }];
        assert_eq!(
            recovery_text(&recovered, |_| false),
            Some(format!(
                "RawStride closed in the middle of a metadata write. Check these \
                 files:\n{} (backup: {})",
                original.display(),
                backup.display()
            ))
        );
    }

    #[test]
    fn recovery_shows_nothing_for_cleaned_and_restored_entries() {
        let folder = std::env::temp_dir().join("rawstride-recovery");
        let recovered = [
            Recovered::Cleaned {
                entry: entry(&folder),
                deleted: vec![folder.join("bild.pwtmp-1.jpg")],
            },
            Recovered::Restored {
                entry: entry(&folder),
                deleted: Vec::new(),
            },
        ];

        assert_eq!(recovery_text(&recovered, |_| true), None);
        assert_eq!(recovery_text(&[], |_| true), None);
    }

    #[test]
    fn recovery_lists_failed_and_unreadable_entries_but_not_cleaned_ones() {
        let folder = std::env::temp_dir().join("rawstride-recovery");
        let journal_file = folder.join("journal").join("0001.json");
        let recovered = [
            Recovered::Cleaned {
                entry: entry(&folder),
                deleted: Vec::new(),
            },
            Recovered::Failed {
                entry: entry(&folder),
                error: "access denied".to_string(),
            },
            Recovered::Unreadable {
                file: journal_file.clone(),
                error: "not JSON".to_string(),
            },
        ];

        let text = recovery_text(&recovered, |_| false);

        assert_eq!(
            text,
            Some(format!(
                "RawStride closed in the middle of a metadata write. Check these \
                 files:\n{}\n{}",
                folder.join("bild.jpg").display(),
                journal_file.display()
            ))
        );
    }

    /// One example of each text moved here by T116, as it was before.
    #[test]
    fn every_moved_shell_text_keeps_its_wording() {
        let texts = [
            (ShellText::EmptyTab, "Empty"),
            (ShellText::DropHere, "Drag a folder or an image here"),
            (ShellText::NoImageSelected, "No image selected"),
            (ShellText::InvalidThumbnail, "Invalid thumbnail data"),
            (
                ShellText::ThumbnailWorkerStopped,
                "Thumbnail loading has stopped",
            ),
            (ShellText::ThumbnailSize, "Size"),
            (ShellText::RecoveryTitle, "Metadata writing was interrupted"),
        ];
        for (text, expected) in texts {
            assert_eq!(shell_text(text), expected, "{text:?}");
        }
        assert_eq!(
            status_line_text(&["3 / 31", "TN100423.ARW", "Läser betyg …"]),
            "3 / 31  ·  TN100423.ARW  ·  Läser betyg …"
        );
        assert_eq!(
            status_line_text(&["Ingen bild vald".to_string()]),
            "Ingen bild vald"
        );
        assert_eq!(open_error_text("D:/x: nekad"), "Cannot open: D:/x: nekad");
        assert_eq!(
            no_images_text(Some(Path::new("D:/Foto"))),
            "No images in D:/Foto"
        );
        assert_eq!(no_images_text(None), "No images in the folder");
        assert_eq!(prune_error_text("nekad"), "Cannot clean up metadata: nekad");
        assert_eq!(
            path_resolution_error_text("denied"),
            "cannot resolve image paths: denied"
        );
        assert_eq!(fallback_text(Fallback::Latin1), "ISO 8859-1 (Latin-1)");
        assert_eq!(
            settings_text(SettingsText::NoFolder),
            "the settings folder is unknown (LOCALAPPDATA is missing)"
        );
    }

    /// The status line when "Reload Folder" finds the folder gone (ADR 0026 F-Q4, T241).
    #[test]
    fn the_folder_gone_text_names_the_folder() {
        assert_eq!(
            folder_gone_text(Path::new("D:/Foto/2026")),
            "The folder is gone or cannot be read: D:/Foto/2026"
        );
    }

    /// The status line when the current image is gone after a reload: the file name only, the
    /// whole path when it has none (ADR 0026 F-Q5, T241).
    #[test]
    fn the_removed_by_another_program_text_names_the_file_only() {
        assert_eq!(
            removed_by_another_program_text(Path::new("D:/Foto/TN100423.ARW")),
            "TN100423.ARW was removed by another program"
        );
        assert_eq!(
            removed_by_another_program_text(Path::new("..")),
            ".. was removed by another program"
        );
    }

    /// The status line after a tab's folder changed on disk (ADR 0026 §3.3, F-Q9, T249).
    #[test]
    fn the_folder_changed_text_counts_new_and_removed_images() {
        let text = |added, removed| folder_changed_text(added, removed);
        assert_eq!(text(0, 0), None);
        assert_eq!(text(1, 0).as_deref(), Some("1 new image"));
        assert_eq!(text(3, 0).as_deref(), Some("3 new images"));
        assert_eq!(
            text(0, 1).as_deref(),
            Some("1 image removed by another program")
        );
        assert_eq!(
            text(0, 2).as_deref(),
            Some("2 images removed by another program")
        );
        assert_eq!(
            text(1, 1).as_deref(),
            Some("1 new image, 1 removed by another program")
        );
        assert_eq!(
            text(1, 2).as_deref(),
            Some("1 new image, 2 removed by another program")
        );
        assert_eq!(
            text(3, 1).as_deref(),
            Some("3 new images, 1 removed by another program")
        );
        assert_eq!(
            text(3, 2).as_deref(),
            Some("3 new images, 2 removed by another program")
        );
    }
}
