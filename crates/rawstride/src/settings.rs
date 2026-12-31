//! RawStride's settings file (ADR 0007 §5.2 and §5.4/Q10; owner decision D10): the setting "Skapa
//! IPTC-IIM för kompatibilitet med äldre system" (off by default) and the fallback encoding for IIM
//! and Exif text (Windows-1252 by default). The file is `%LOCALAPPDATA%\RawStride\settings.txt`,
//! next to the write journal, for this user on this computer only: UTF-8 text with one
//! `key = value` per line. Loading never fails: what cannot be read keeps its default and gives a
//! problem text in English for the log. Saving writes a temporary file and renames it onto the
//! settings file, so a crash never leaves half a file. The main window's remembered state (ADR
//! 0017 §2.5, U1, T109: theme, window, full screen, side columns; the metadata window's sections,
//! T123) is kept in the same file, and so are the library's favourites and recent folders and
//! its sections' states (ADR 0017 §2.1, U4, T135), and the sort order of the tabs (ADR 0017
//! §6.1, U14, T138).

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use rawstride_map::TileSource;
use rawstride_metadata::SidecarWriter;
use rawstride_metadata::edit::EditOptions;
use rawstride_metadata::iim::Fallback;
use rawstride_metadata::write_plan::WriteSettings;
use rawstride_viewcore::{FocusMap, Levels, Sharpening, shadows};

use crate::clipping::{MarkColour, MarkColours};
use crate::editor::EditorSection;
use crate::editor_layout::{EditorItem, EditorLayout, section_from_name, section_name};
use crate::editor_profile::{EditorProfile, NamePattern, PatternError, ProfileTexts};
use crate::histogram::HistogramScale;
use crate::import::ImportForm;
use crate::shell::{
    ColumnState, DEFAULT_LEFT_WIDTH, DEFAULT_RIGHT_WIDTH, KEY_ACTION_WIDTH_DEFAULT, Theme,
};
use crate::smart_collections::GroupId;
use crate::sort::{SortKey, SortOrder};
use crate::tabs::LibraryMode;

/// The key of the setting "Skapa IPTC-IIM för kompatibilitet med äldre system".
const CREATE_IIM: &str = "create_iim";
/// The key of the fallback encoding.
const FALLBACK_ENCODING: &str = "fallback_encoding";
/// The key of the startup update check (ADR 0031 UC-Q2, T432).
const CHECK_UPDATES_AT_STARTUP: &str = "check_updates_at_startup";
/// The key of the way back to ExifTool's writing (ADR 0032 Q-E26, T728).
const SIDECAR_WRITER: &str = "sidecar_writer";
const CATALOG: &str = "catalog";
/// The keys of the settings page Map (ADR 0028 L9, L9-Q1, L9-Q7, T589).
const MAP_SOURCE: &str = "map_source";
const MAP_TILE_ADDRESS: &str = "map_tile_address";
const MAP_ATTRIBUTION: &str = "map_attribution";
const MAP_CACHE_MB: &str = "map_cache_mb";
/// The values of [`MAP_SOURCE`].
const BUILT_IN: &str = "built-in";
const STREET: &str = "street";
/// The highest zoom of the street map's tiles (L9-Q1).
const MAP_MAX_ZOOM: u8 = 19;
/// The value of [`FALLBACK_ENCODING`] for Windows-1252.
const WINDOWS_1252: &str = "windows-1252";
/// The value of [`FALLBACK_ENCODING`] for ISO 8859-1 (Latin-1).
const ISO_8859_1: &str = "iso-8859-1";
/// The keys of the main window's remembered state (T109).
const THEME: &str = "theme";
const WINDOW: &str = "window";
const WINDOW_MAXIMIZED: &str = "window_maximized";
const FULLSCREEN: &str = "fullscreen";
const LEFT_COLUMN_WIDTH: &str = "left_column_width";
const RIGHT_COLUMN_WIDTH: &str = "right_column_width";
const LEFT_COLUMN: &str = "left_column";
const RIGHT_COLUMN: &str = "right_column";
const COLUMNS_HIDDEN: &str = "columns_hidden";
/// The keys of the inspector's sections, open or collapsed (ADR 0017 §2.1, §2.5, T110).
const INSPECTOR_INFO: &str = "inspector_info";
/// The Edits section, open or collapsed (ADR 0029 §2.3.1, P-Q24, T416).
const INSPECTOR_EDITS: &str = "inspector_edits";
const INSPECTOR_METADATA: &str = "inspector_metadata";
/// The keys of the preview's remembered state (ADR 0017 §2.2, U3, T111).
const PREVIEW_COLUMN: &str = "preview_column";
const PREVIEW_COLUMN_WIDTH: &str = "preview_column_width";
const PREVIEW_INFO: &str = "preview_info";
const PREVIEW_ZOOM: &str = "preview_zoom";
const FILMSTRIP: &str = "filmstrip";
const FILMSTRIP_MARKED: &str = "filmstrip_marked";
const PREVIEW_HIDDEN: &str = "preview_hidden";
/// The key of the Action column's width on the Settings window's page Keyboard Shortcuts (ADR 0017
/// U8-Q15, T286).
const KEY_ACTION_WIDTH: &str = "key_action_width";
/// The keys of the Histogram sections of the preview's column and of the inspector, open or
/// collapsed (ADR 0017 §2.6, U7-Q7, T142).
const PREVIEW_HISTOGRAM: &str = "preview_histogram";
const INSPECTOR_HISTOGRAM: &str = "inspector_histogram";
/// The keys of the clipping overlays of the preview, on or off, and of the Clipping section of the
/// preview's column, open or collapsed (ADR 0017 §2.6, U7b-Q6, U7b-Q9, T148).
const CLIP_HIGHLIGHTS: &str = "clip_highlights";
const CLIP_SHADOWS: &str = "clip_shadows";
const PREVIEW_CLIPPING: &str = "preview_clipping";
const INSPECTOR_CAMERA_DATA: &str = "inspector_camera_data";
const PREVIEW_CAMERA_DATA: &str = "preview_camera_data";
/// The key of the inspector's Location section, open or collapsed (ADR 0028 L4-Q1, T583).
const INSPECTOR_LOCATION: &str = "inspector_location";
const PREVIEW_LOCATION: &str = "preview_location";
/// The key of the preview's focus marking, on or off (ADR 0017 §2.6, U9-Q1, T168).
const FOCUS_MARKING: &str = "focus_marking";
const FOCUS_POINT: &str = "focus_point";
const SHOW_CROP: &str = "show_crop";
/// The keys of the compare's layout (above and below instead of side by side) and of its lock of
/// zoom and position (ADR 0017 §2.2, U6-Q7, U6-Q8, T151).
const COMPARE_ABOVE_BELOW: &str = "compare_above_below";
const COMPARE_LOCKED: &str = "compare_locked";
const IMPORT_FOLDER: &str = "import_folder";
const IMPORT_NAME: &str = "import_name";
/// The key of the import dialog's "copy new images only" check box (ADR 0005 choice 6, T158).
const IMPORT_INCREMENTAL: &str = "import_incremental";
/// The key of the import's metadata template file, a full path; written only when a template is
/// chosen (ADR 0017 U13, part U13c, T295).
const IMPORT_TEMPLATE: &str = "import_template";
/// The keys of whether `X` and `P` move images into subfolders and of the suffixes of the
/// companion files that move with an image (ADR 0017 §2.6, U9-Q5, U9-Q10, T171).
const MOVE_TO_SUBFOLDERS: &str = "move_to_subfolders";
const COMPANION_SUFFIXES: &str = "companion_suffixes";
/// The key of the four buttons on a thumbnail in the contact sheet, on or off (ADR 0017 §2.8,
/// U15-Q7, T245).
const THUMBNAIL_BUTTONS: &str = "thumbnail_buttons";
const EDIT_MARKS: &str = "edit_marks";
const EXPORTS_AS_IMAGES: &str = "exports_as_images";
const EXPORTS_ON_THUMBNAILS: &str = "exports_on_thumbnails";
/// The keys of the sharpening's three values: amount in whole percent, radius in pixels with one
/// decimal, threshold in levels (ADR 0027 §3.3, W3-Q7, T317).
const SHARPEN_AMOUNT: &str = "sharpen_amount";
const SHARPEN_RADIUS: &str = "sharpen_radius";
const SHARPEN_THRESHOLD: &str = "sharpen_threshold";
/// The key of the shadows' amount (ADR 0027 §3.4, W5-Q6, T334).
const SHADOWS_AMOUNT: &str = "shadows_amount";
/// The key of the default exposure mode at start (ADR 0027 §4.4, T340).
const AUTO_EXPOSURE_AT_START: &str = "auto_exposure_at_start";
/// The keys of the Marks settings (ADR 0027 §4.7, T357).
const CLIP_LEVEL: &str = "clip_level";
const DEEP_SHADOW_EV: &str = "deep_shadow_ev";
const FOCUS_THRESHOLD: &str = "focus_threshold";
const HIGHLIGHT_COLOUR: &str = "highlight_colour";
const SHADOW_COLOUR: &str = "shadow_colour";
const FOCUS_COLOUR: &str = "focus_colour";
const FOCUS_POINT_COLOUR: &str = "focus_point_colour";
const HISTOGRAM_SCALE: &str = "histogram_scale";
/// The companion suffixes by default (U9-Q10).
const DEFAULT_COMPANION_SUFFIXES: [&str; 3] = ["dop", "pp3", "on1"];
/// The keys of the metadata window's sections, open or collapsed (ADR 0017 U10-Q6, T123).
const EDITOR_CONTENT: &str = "editor_content";
const EDITOR_CREATOR_RIGHTS: &str = "editor_creator_rights";
const EDITOR_TIME_PLACE: &str = "editor_time_place";
const EDITOR_ASSIGNMENT: &str = "editor_assignment";
/// The key of the metadata window's Rating and Label section (U10c-Q5, T124).
const EDITOR_RATING_LABEL: &str = "editor_rating_label";
/// The key of the metadata window's Licence (PLUS) section (U10d, T128).
const EDITOR_LICENCE: &str = "editor_licence";
/// The keys of the metadata window's layout (ADR 0017 U10b-Q7, T277): the order of the sections
/// and of every section's items, and the hidden sections and items, each a list of names
/// separated by `, `, written only when it differs from the default.
const EDITOR_SECTION_ORDER: &str = "editor_section_order";
const EDITOR_ITEM_ORDER: &str = "editor_item_order";
const EDITOR_HIDDEN_SECTIONS: &str = "editor_hidden_sections";
const EDITOR_HIDDEN_ITEMS: &str = "editor_hidden_items";
const LIBRARY_MODE: &str = "library_mode";
/// The keys of the library's sections (T135, U4-Q7).
const LIBRARY_CATALOG: &str = "library_catalog";
const LIBRARY_COLLECTIONS: &str = "library_collections";
/// The identities of the groups unfolded in the section Collections (ADR 0030 K-Q191).
const UNFOLDED_COLLECTION_GROUPS: &str = "unfolded_collection_groups";
const LIBRARY_FOLDERS: &str = "library_folders";
const LIBRARY_FAVOURITES: &str = "library_favourites";
const LIBRARY_RECENT: &str = "library_recent";
/// The key of the Tasks section under the library (T140, U5-Q1).
const LIBRARY_TASKS: &str = "library_tasks";
/// The keys of the sort order of every tab (U14-Q3, T138).
const SORT: &str = "sort";
const SORT_DESCENDING: &str = "sort_descending";
/// The keys of a favourite and of a recent folder: one line per folder, in the list's order
/// (T135, U4-Q3, U4-Q4).
const FAVOURITE: &str = "favourite";
const RECENT: &str = "recent";
/// The key of an external program, `<name> | <path>`: one line per program, in the list's order
/// (ADR 0019 §2.1, E-Q1, T200); `<name> | <path> | <edit file rule> | <export rule>` with a
/// profile (ADR 0029 §2.1.1, T410).
const EXTERNAL_PROGRAM: &str = "external_program";
/// The values of [`FILMSTRIP`] and [`FILMSTRIP_MARKED`].
const SHOWN: &str = "shown";
const HIDDEN: &str = "hidden";
const ALL: &str = "all";
const MARKED: &str = "marked";
/// The only value of [`SIDECAR_WRITER`].
const EXIFTOOL: &str = "exiftool";

/// RawStride's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Create IIM in a JPEG, TIFF or DNG that has none (§5.2).
    pub create_iim: bool,
    /// The encoding for IIM and Exif text that is neither ASCII nor UTF-8 (§5.4, Q10).
    pub fallback: Fallback,
    /// Check for updates at startup when due (ADR 0031 UC-Q2, T432).
    pub check_updates_at_startup: bool,
    pub catalog: bool,
    /// The line `sidecar_writer = exiftool` was in the file: ExifTool writes every sidecar (ADR 0032
    /// Q-E26). Not shown in the program.
    pub exiftool_writes_sidecars: bool,
    /// The maps' background: the built-in map or the street map (ADR 0028 L9, L-Q2, T589).
    pub map_source: MapSource,
    /// The street map's tile address and attribution (L9-Q1); not shown in the Settings window,
    /// so the source can change by the settings file without a new version.
    pub map_tile_address: String,
    pub map_attribution: String,
    /// The disk space the kept map tiles may use, in MB, within [`Settings::MAP_CACHE_MB_RANGE`]
    /// (L9-Q7).
    pub map_cache_mb: u32,
    /// The main window's remembered state (ADR 0017 §2.5, T109).
    pub shell: ShellSettings,
    /// The external programs in the list's order, the first the default program; at most
    /// [`MAX_EXTERNAL_PROGRAMS`] (ADR 0019 §2.1, E-Q1, T200).
    pub external_programs: Vec<ExternalProgram>,
    /// The metadata window's sections and items, their order and which are shown (ADR 0017
    /// §2.3.1, U10b, T277).
    pub editor_layout: EditorLayout,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            create_iim: false,
            fallback: Fallback::Windows1252,
            check_updates_at_startup: false,
            catalog: false,
            exiftool_writes_sidecars: false,
            map_source: MapSource::BuiltIn,
            map_tile_address: TileSource::openstreetmap().template().to_owned(),
            map_attribution: TileSource::openstreetmap().attribution().to_owned(),
            map_cache_mb: Settings::MAP_CACHE_MB_DEFAULT,
            shell: ShellSettings::default(),
            external_programs: Vec::new(),
            editor_layout: EditorLayout::default(),
        }
    }
}

impl Settings {
    /// The range of [`Settings::map_cache_mb`] (L9-Q7).
    pub const MAP_CACHE_MB_RANGE: RangeInclusive<u32> = 50..=20_000;
    /// The default of [`Settings::map_cache_mb`] (L9-Q7).
    pub const MAP_CACHE_MB_DEFAULT: u32 = 500;

    /// The street map's tile source (L9-Q1): the address and attribution of the settings, or
    /// OpenStreetMap's with its own attribution when the address does not parse.
    pub fn tile_source(&self) -> TileSource {
        TileSource::parse(&self.map_tile_address, &self.map_attribution, MAP_MAX_ZOOM)
            .unwrap_or_else(TileSource::openstreetmap)
    }

    /// Restore Defaults of the settings page Map (T589): the map source, the disk space, the tile
    /// address and the attribution.
    pub fn restore_map_defaults(&mut self) {
        let defaults = Settings::default();
        self.map_source = defaults.map_source;
        self.map_cache_mb = defaults.map_cache_mb;
        self.map_tile_address = defaults.map_tile_address;
        self.map_attribution = defaults.map_attribution;
    }
}

/// The maps' background (ADR 0028 L9, L-Q2, T589).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapSource {
    /// The built-in map, drawn without network.
    BuiltIn,
    /// The street map, whose tiles are fetched from the internet (OpenStreetMap by default).
    Street,
}

/// Reads [`MAP_CACHE_MB`]: a whole number, clamped into [`Settings::MAP_CACHE_MB_RANGE`] (a
/// negative number and one too large for a `u32` are clamped too); `None` for anything else.
fn parse_map_cache_mb(value: &str) -> Option<u32> {
    let (negative, digits) = match value.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, value),
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let range = Settings::MAP_CACHE_MB_RANGE;
    if negative {
        return Some(*range.start());
    }
    Some(
        digits
            .parse::<u32>()
            .map_or(*range.end(), |mb| mb.clamp(*range.start(), *range.end())),
    )
}

/// The most external programs the list holds (ADR 0019 §2.1, E-Q1).
pub const MAX_EXTERNAL_PROGRAMS: usize = 5;

/// A program the chosen images can be opened in: the name shown to the user and the path to its
/// `.exe`, which need not exist (ADR 0019 §2.1, E-Q9, T200).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalProgram {
    pub name: String,
    pub path: PathBuf,
    /// The optional rules on the program's settings line (ADR 0029 §2.1.1, T410).
    pub profile: EditorProfile,
}

/// The window's last normal (not maximized, not full screen) place: the outer position and the
/// inner size in points, as eframe reports them, and the points-to-pixels scale at that time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

/// The main window's remembered state (ADR 0017 §2.5, U1, T109).
#[derive(Clone, Debug, PartialEq)]
pub struct ShellSettings {
    pub theme: Theme,
    /// `None` until the window has had a normal size; the window then opens maximized.
    pub window: Option<WindowRect>,
    pub window_maximized: bool,
    pub fullscreen: bool,
    /// The side columns' widths in points.
    pub left_column_width: u32,
    pub right_column_width: u32,
    pub left_column: ColumnState,
    pub right_column: ColumnState,
    /// Both side columns hidden with the hide key.
    pub columns_hidden: bool,
    /// The inspector's Info section (T110).
    pub inspector_info: ColumnState,
    /// The inspector's Edits section (ADR 0029 §2.3.1, P-Q24, T416).
    pub inspector_edits: ColumnState,
    /// The inspector's Metadata section (T110).
    pub inspector_metadata: ColumnState,
    /// The preview's right column, remembered apart from the main window's (T111, U3-Q2).
    pub preview_column: ColumnState,
    /// The preview's right column's width in points.
    pub preview_column_width: u32,
    /// The preview column's Info and Zoom sections.
    pub preview_info: ColumnState,
    pub preview_zoom: ColumnState,
    /// The filmstrip shown under the preview (`filmstrip = shown`).
    pub filmstrip: bool,
    /// "Only the marked" in the filmstrip (`filmstrip_marked = marked`, `S`, U3-Q3).
    pub filmstrip_marked: bool,
    /// The right column and the filmstrip hidden with `H` in the preview.
    pub preview_hidden: bool,
    /// The Action column's width in points on the Settings window's page Keyboard Shortcuts,
    /// dragged by the user (ADR 0017 U8-Q15, T286).
    pub key_action_width: u32,
    /// The metadata window's sections (T123, U10-Q6): Content, Creator and Rights, Time and
    /// Place, Assignment; Rating and Label (T124, U10c-Q5); Licence (PLUS) (T128, U10d).
    pub editor_content: ColumnState,
    pub editor_creator_rights: ColumnState,
    pub editor_time_place: ColumnState,
    pub editor_assignment: ColumnState,
    pub editor_rating_label: ColumnState,
    pub editor_licence: ColumnState,
    /// The last library mode chosen by the user (ADR 0030 K-Q130).
    pub library_mode: LibraryMode,
    /// The library's sections Catalog, Collections, Folders, Favourites and Recent (T135, U4-Q7;
    /// Catalog: ADR 0030 K6c; Collections: ADR 0030 K-Q179).
    pub library_catalog: ColumnState,
    pub library_collections: ColumnState,
    pub library_folders: ColumnState,
    pub library_favourites: ColumnState,
    pub library_recent: ColumnState,
    /// The groups unfolded in the section Collections, by identity (ADR 0030 K-Q191).
    pub unfolded_groups: BTreeSet<GroupId>,
    /// The Tasks section under the library (T140, U5-Q1).
    pub library_tasks: ColumnState,
    /// The sort order of every tab (U14-Q3, T138): `sort` and `sort_descending`.
    pub sort: SortOrder,
    /// The Histogram sections of the preview's column and of the inspector (T142, U7-Q7).
    pub preview_histogram: ColumnState,
    pub inspector_histogram: ColumnState,
    /// The preview's overlays that mark the clipped highlights (`J`) and the deepest shadows
    /// (`Shift+J`) on the image (T148, U7b-Q5, U7b-Q6); they stay as they are from image to image.
    pub clip_highlights: bool,
    pub clip_shadows: bool,
    /// The preview's focus marking (`E`): the edges of high local contrast marked in green on the
    /// image (T168, U9-Q1); it stays as it is from image to image.
    pub focus_marking: bool,
    /// Whether the preview shows the camera's focus point (ADR 0027 W9-Q8).
    pub focus_point: bool,
    pub show_crop: bool,
    /// The Clipping section of the preview's column (T148, U7b-Q9).
    pub preview_clipping: ColumnState,
    /// The All Camera Data section of the inspector (ADR 0023 A-Q1, T371).
    pub inspector_camera_data: ColumnState,
    /// The All Camera Data section of the preview's column (ADR 0023 A-Q1, T371).
    pub preview_camera_data: ColumnState,
    /// The Location section of the inspector (ADR 0028 L4-Q1, T583).
    pub inspector_location: ColumnState,
    /// The Location section of the preview's right column.
    pub preview_location: ColumnState,
    /// The compare's two images above and below each other (`V`) instead of side by side (T151,
    /// U6-Q7), and its zoom and position locked together (`L`, U6-Q8). The compare itself is not
    /// remembered (U6-Q11).
    pub compare_above_below: bool,
    pub compare_locked: bool,
    /// The import dialog's folder and file-name templates (ADR 0010 §3.1, T509).
    pub import_folder: String,
    pub import_name: String,
    /// The import dialog's "copy new images only" check box (ADR 0005 choice 6, T158).
    pub import_incremental: bool,
    /// The import dialog's metadata template file, a full path; `None`: no template (ADR 0017
    /// U13, part U13c, T295).
    pub import_template: Option<PathBuf>,
    /// `X` and `P` move images into subfolders (ADR 0017 §2.6, U9-Q5, T171); off by default.
    pub move_to_subfolders: bool,
    /// The suffixes of the companion files that move with an image, without the dot, trimmed and
    /// in lower case (U9-Q10, T171).
    pub companion_suffixes: Vec<String>,
    /// The four buttons on a thumbnail in the contact sheet, shown while the pointer is over the
    /// cell (View ▸ Buttons on Thumbnails; ADR 0017 §2.8, U15-Q7, T245); on by default.
    pub thumbnail_buttons: bool,
    /// Edit marks on thumbnails (ADR 0029 §2.3.1, P-Q25, T415).
    pub edit_marks: bool,
    /// Show exports as own images (ADR 0029 §2.3.2, P-Q28, T419).
    pub exports_as_images: bool,
    /// Show exports on thumbnails (ADR 0030 §5.9, K-Q141, T571); on by default.
    pub exports_on_thumbnails: bool,
    /// The sharpening's amount, radius and threshold, set on the Settings page Preview (ADR 0027
    /// §3.3, W3-Q7, T317); whether sharpening is on is not saved.
    pub sharpening: Sharpening,
    /// The amount of the shadows, set on the Settings page Preview (ADR 0027 §3.4, W5-Q6, T334).
    pub shadows_amount: u8,
    /// Whether the app starts with auto exposure on (ADR 0027 §4.4, T340).
    pub auto_exposure_at_start: bool,
    pub levels: Levels,
    pub focus_threshold: u16,
    pub mark_colours: MarkColours,
    pub histogram_scale: HistogramScale,
}

/// The library's lists as `settings.txt` keeps them (T135, U4-Q3, U4-Q4): the favourites in the
/// order they were added and the recent folders, most recent first. Kept apart from [`Settings`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedLibrary {
    pub favourites: Vec<PathBuf>,
    pub recent: Vec<PathBuf>,
}

impl Default for ShellSettings {
    fn default() -> Self {
        let import = ImportForm::default();
        Self {
            theme: Theme::Dark,
            window: None,
            window_maximized: false,
            fullscreen: false,
            left_column_width: DEFAULT_LEFT_WIDTH,
            right_column_width: DEFAULT_RIGHT_WIDTH,
            left_column: ColumnState::Open,
            // The main window starts without the inspector; it is opened from Visa (owner,
            // 2026-11-13).
            right_column: ColumnState::Collapsed,
            columns_hidden: false,
            // Info and Metadata open (U2-Q5), as is Edits (P-Q24).
            inspector_info: ColumnState::Open,
            inspector_edits: ColumnState::Open,
            inspector_metadata: ColumnState::Open,
            // The preview's column starts open, with both sections (U3-Q2); the filmstrip is
            // shown with every visible image (U3-Q3).
            preview_column: ColumnState::Open,
            preview_column_width: DEFAULT_RIGHT_WIDTH,
            preview_info: ColumnState::Open,
            preview_zoom: ColumnState::Open,
            filmstrip: true,
            filmstrip_marked: false,
            preview_hidden: false,
            // 220 points (U8-Q15).
            key_action_width: KEY_ACTION_WIDTH_DEFAULT as u32,
            // Every section of the metadata window open (U10-Q6).
            editor_content: ColumnState::Open,
            editor_creator_rights: ColumnState::Open,
            editor_time_place: ColumnState::Open,
            editor_assignment: ColumnState::Open,
            editor_rating_label: ColumnState::Open,
            editor_licence: ColumnState::Open,
            library_mode: LibraryMode::Folders,
            // Every section of the library open.
            library_catalog: ColumnState::Open,
            library_collections: ColumnState::Open,
            library_folders: ColumnState::Open,
            library_favourites: ColumnState::Open,
            library_recent: ColumnState::Open,
            unfolded_groups: BTreeSet::new(),
            // The Tasks section open (U5-Q1).
            library_tasks: ColumnState::Open,
            // File-name order, ascending: the order before T138 (U14-Q1).
            sort: SortOrder::default(),
            // Both Histogram sections open, as the other sections of their columns.
            preview_histogram: ColumnState::Open,
            inspector_histogram: ColumnState::Open,
            // Both overlays off (U7b-Q6); the Clipping section open (U7b-Q9).
            clip_highlights: false,
            clip_shadows: false,
            // The focus marking off (T168).
            focus_marking: false,
            focus_point: false,
            show_crop: false,
            preview_clipping: ColumnState::Open,
            inspector_camera_data: ColumnState::Collapsed,
            preview_camera_data: ColumnState::Collapsed,
            // Collapsed by default (ADR 0028 L4-Q1).
            inspector_location: ColumnState::Collapsed,
            preview_location: ColumnState::Collapsed,
            // The compare side by side (U6-Q7) and locked (U6-Q8).
            compare_above_below: false,
            compare_locked: true,
            import_folder: import.folder,
            import_name: import.name,
            // New images only (owner, 2026-11-16, ADR 0005 choice 6).
            import_incremental: true,
            // No metadata template (T295).
            import_template: None,
            // Images are not moved (U9-Q5); the companion suffixes of U9-Q10.
            move_to_subfolders: false,
            companion_suffixes: default_companion_suffixes(),
            // The buttons on a thumbnail shown (U15-Q7).
            thumbnail_buttons: true,
            edit_marks: true,
            exports_as_images: false,
            exports_on_thumbnails: true,
            // Amount 80 %, radius 0.8 px, threshold 2 (ADR 0027 §3.3).
            sharpening: Sharpening::DEFAULT,
            shadows_amount: shadows::DEFAULT_AMOUNT,
            auto_exposure_at_start: true,
            levels: Levels::DEFAULT,
            focus_threshold: FocusMap::FOCUS_THRESHOLD,
            mark_colours: MarkColours::DEFAULT,
            histogram_scale: HistogramScale::default(),
        }
    }
}

impl ShellSettings {
    /// The state of a section of the metadata window (T123).
    pub fn editor_section(&self, section: EditorSection) -> ColumnState {
        match section {
            EditorSection::Content => self.editor_content,
            EditorSection::CreatorRights => self.editor_creator_rights,
            EditorSection::TimePlace => self.editor_time_place,
            EditorSection::Assignment => self.editor_assignment,
            EditorSection::Licence => self.editor_licence,
            EditorSection::RatingLabel => self.editor_rating_label,
        }
    }

    /// Opens a collapsed section of the metadata window, or collapses an open one.
    pub fn toggle_editor_section(&mut self, section: EditorSection) {
        let state = match section {
            EditorSection::Content => &mut self.editor_content,
            EditorSection::CreatorRights => &mut self.editor_creator_rights,
            EditorSection::TimePlace => &mut self.editor_time_place,
            EditorSection::Assignment => &mut self.editor_assignment,
            EditorSection::Licence => &mut self.editor_licence,
            EditorSection::RatingLabel => &mut self.editor_rating_label,
        };
        *state = state.toggled();
    }
}

impl Settings {
    /// The options the metadata writes and reads use with these settings.
    pub fn edit_options(&self) -> EditOptions {
        EditOptions {
            settings: WriteSettings {
                create_iim: self.create_iim,
            },
            fallback: self.fallback,
            writer: if self.exiftool_writes_sidecars {
                SidecarWriter::ExifTool
            } else {
                SidecarWriter::RawStride
            },
        }
    }
}

/// `%LOCALAPPDATA%\RawStride\settings.txt`; `None` without `LOCALAPPDATA` (or when it is empty).
pub fn settings_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|data| !data.is_empty())
        .map(|data| PathBuf::from(data).join("RawStride").join("settings.txt"))
}

/// Reads the settings file without the library's lists ([`load_settings_and_library`]).
pub fn load_settings(path: &Path) -> (Settings, Vec<String>) {
    let (settings, _, problems) = load_settings_and_library(path);
    (settings, problems)
}

/// Reads the settings file. A missing file gives the defaults and no problem. An unknown key, a
/// bad value or a line without `=` keeps the default for it and gives one problem naming the line
/// number; a file that cannot be read gives the defaults and one problem. The problems are English,
/// for the log (`eprintln!` by the caller). The `favourite` and `recent` lines give the library's
/// lists in their order; a path that is empty or not a full path is skipped with a problem.
/// An `external_program` value can be `<name> | <path> | <edit file rule> | <export rule>`
/// (ADR 0029 §2.1.1, T410). Each refused rule gives a problem while the program is kept.
pub fn load_settings_and_library(path: &Path) -> (Settings, SavedLibrary, Vec<String>) {
    let mut settings = Settings::default();
    let mut library = SavedLibrary::default();
    let mut problems = Vec::new();
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return (settings, library, problems);
        }
        Err(error) => {
            problems.push(format!(
                "settings file {} could not be read, defaults used: {error}",
                path.display()
            ));
            return (settings, library, problems);
        }
    };
    // A byte order mark written by an editor is not part of the first key.
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            problems.push(format!(
                "settings file {}, line {number}: no '=' in \"{line}\", line ignored",
                path.display()
            ));
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let bad = |expected: &str| {
            format!(
                "settings file {}, line {number}: bad value \"{value}\" for {key} (expected \
                 {expected}), default used",
                path.display()
            )
        };
        let shell = &mut settings.shell;
        match key {
            CREATE_IIM => match parse_bool(value) {
                Some(on) => settings.create_iim = on,
                None => problems.push(format!(
                    "settings file {}, line {number}: bad value \"{value}\" for {CREATE_IIM} \
                     (expected true or false), default used",
                    path.display()
                )),
            },
            FALLBACK_ENCODING => match parse_fallback(value) {
                Some(fallback) => settings.fallback = fallback,
                None => problems.push(format!(
                    "settings file {}, line {number}: bad value \"{value}\" for \
                     {FALLBACK_ENCODING} (expected {WINDOWS_1252} or {ISO_8859_1}), default used",
                    path.display()
                )),
            },
            SIDECAR_WRITER if value.eq_ignore_ascii_case(EXIFTOOL) => {
                settings.exiftool_writes_sidecars = true;
            }
            SIDECAR_WRITER => problems.push(bad(EXIFTOOL)),
            CHECK_UPDATES_AT_STARTUP => match parse_bool(value) {
                Some(on) => settings.check_updates_at_startup = on,
                None => problems.push(bad("true or false")),
            },
            CATALOG => match parse_bool(value) {
                Some(on) => settings.catalog = on,
                None => problems.push(bad("true or false")),
            },
            MAP_SOURCE => match value {
                BUILT_IN => settings.map_source = MapSource::BuiltIn,
                STREET => settings.map_source = MapSource::Street,
                _ => problems.push(bad(&format!("{BUILT_IN} or {STREET}"))),
            },
            // An address that does not parse is kept; `tile_source` falls back (L9-Q1).
            MAP_TILE_ADDRESS => settings.map_tile_address = value.to_string(),
            MAP_ATTRIBUTION => settings.map_attribution = value.to_string(),
            // A number outside the range is clamped without a problem (L9-Q7).
            MAP_CACHE_MB => match parse_map_cache_mb(value) {
                Some(mb) => settings.map_cache_mb = mb,
                None => problems.push(bad(&format!(
                    "a whole number from {} to {}",
                    Settings::MAP_CACHE_MB_RANGE.start(),
                    Settings::MAP_CACHE_MB_RANGE.end()
                ))),
            },
            THEME => match parse_theme(value) {
                Some(theme) => shell.theme = theme,
                None => problems.push(bad("dark or light")),
            },
            WINDOW => match parse_window(value) {
                Some(window) => shell.window = Some(window),
                None => problems.push(bad("x,y,width,height,scale")),
            },
            SORT => match parse_sort_key(value) {
                Some(key) => shell.sort.key = key,
                None => problems.push(bad("name, capture, modified, type or rating")),
            },
            WINDOW_MAXIMIZED
            | FULLSCREEN
            | COLUMNS_HIDDEN
            | PREVIEW_HIDDEN
            | SORT_DESCENDING
            | CLIP_HIGHLIGHTS
            | CLIP_SHADOWS
            | FOCUS_MARKING
            | FOCUS_POINT
            | SHOW_CROP
            | COMPARE_ABOVE_BELOW
            | COMPARE_LOCKED
            | IMPORT_INCREMENTAL
            | MOVE_TO_SUBFOLDERS
            | THUMBNAIL_BUTTONS
            | EDIT_MARKS
            | EXPORTS_AS_IMAGES
            | EXPORTS_ON_THUMBNAILS
            | AUTO_EXPOSURE_AT_START => match parse_bool(value) {
                Some(on) => match key {
                    WINDOW_MAXIMIZED => shell.window_maximized = on,
                    FULLSCREEN => shell.fullscreen = on,
                    PREVIEW_HIDDEN => shell.preview_hidden = on,
                    SORT_DESCENDING => shell.sort.descending = on,
                    CLIP_HIGHLIGHTS => shell.clip_highlights = on,
                    CLIP_SHADOWS => shell.clip_shadows = on,
                    FOCUS_MARKING => shell.focus_marking = on,
                    FOCUS_POINT => shell.focus_point = on,
                    SHOW_CROP => shell.show_crop = on,
                    COMPARE_ABOVE_BELOW => shell.compare_above_below = on,
                    COMPARE_LOCKED => shell.compare_locked = on,
                    IMPORT_INCREMENTAL => shell.import_incremental = on,
                    MOVE_TO_SUBFOLDERS => shell.move_to_subfolders = on,
                    THUMBNAIL_BUTTONS => shell.thumbnail_buttons = on,
                    EDIT_MARKS => shell.edit_marks = on,
                    EXPORTS_AS_IMAGES => shell.exports_as_images = on,
                    EXPORTS_ON_THUMBNAILS => shell.exports_on_thumbnails = on,
                    AUTO_EXPOSURE_AT_START => shell.auto_exposure_at_start = on,
                    _ => shell.columns_hidden = on,
                },
                None => problems.push(bad("true or false")),
            },
            LEFT_COLUMN_WIDTH | RIGHT_COLUMN_WIDTH | PREVIEW_COLUMN_WIDTH | KEY_ACTION_WIDTH => {
                match value.parse::<u32>() {
                    Ok(width) if key == LEFT_COLUMN_WIDTH => shell.left_column_width = width,
                    Ok(width) if key == PREVIEW_COLUMN_WIDTH => shell.preview_column_width = width,
                    Ok(width) if key == KEY_ACTION_WIDTH => shell.key_action_width = width,
                    Ok(width) => shell.right_column_width = width,
                    Err(_) => problems.push(bad("a width in points")),
                }
            }
            LEFT_COLUMN | RIGHT_COLUMN => match parse_column(value) {
                Some(state) if key == LEFT_COLUMN => shell.left_column = state,
                Some(state) => shell.right_column = state,
                None => problems.push(bad("open or collapsed")),
            },
            INSPECTOR_INFO | INSPECTOR_EDITS | INSPECTOR_METADATA => match parse_column(value) {
                Some(state) if key == INSPECTOR_INFO => shell.inspector_info = state,
                Some(state) if key == INSPECTOR_EDITS => shell.inspector_edits = state,
                Some(state) => shell.inspector_metadata = state,
                None => problems.push(bad("open or collapsed")),
            },
            EDITOR_CONTENT
            | EDITOR_CREATOR_RIGHTS
            | EDITOR_TIME_PLACE
            | EDITOR_ASSIGNMENT
            | EDITOR_LICENCE
            | EDITOR_RATING_LABEL => match parse_column(value) {
                Some(state) => match key {
                    EDITOR_CONTENT => shell.editor_content = state,
                    EDITOR_CREATOR_RIGHTS => shell.editor_creator_rights = state,
                    EDITOR_TIME_PLACE => shell.editor_time_place = state,
                    EDITOR_ASSIGNMENT => shell.editor_assignment = state,
                    EDITOR_LICENCE => shell.editor_licence = state,
                    _ => shell.editor_rating_label = state,
                },
                None => problems.push(bad("open or collapsed")),
            },
            PREVIEW_COLUMN | PREVIEW_INFO | PREVIEW_ZOOM => match parse_column(value) {
                Some(state) => match key {
                    PREVIEW_COLUMN => shell.preview_column = state,
                    PREVIEW_INFO => shell.preview_info = state,
                    _ => shell.preview_zoom = state,
                },
                None => problems.push(bad("open or collapsed")),
            },
            PREVIEW_HISTOGRAM | INSPECTOR_HISTOGRAM => match parse_column(value) {
                Some(state) if key == PREVIEW_HISTOGRAM => shell.preview_histogram = state,
                Some(state) => shell.inspector_histogram = state,
                None => problems.push(bad("open or collapsed")),
            },
            PREVIEW_CLIPPING => match parse_column(value) {
                Some(state) => shell.preview_clipping = state,
                None => problems.push(bad("open or collapsed")),
            },
            INSPECTOR_CAMERA_DATA => match parse_column(value) {
                Some(state) => shell.inspector_camera_data = state,
                None => problems.push(bad("open or collapsed")),
            },
            PREVIEW_CAMERA_DATA => match parse_column(value) {
                Some(state) => shell.preview_camera_data = state,
                None => problems.push(bad("open or collapsed")),
            },
            INSPECTOR_LOCATION => match parse_column(value) {
                Some(state) => shell.inspector_location = state,
                None => problems.push(bad("open or collapsed")),
            },
            PREVIEW_LOCATION => match parse_column(value) {
                Some(state) => shell.preview_location = state,
                None => problems.push(bad("open or collapsed")),
            },
            // A line without a valid entry gives the default; it is not reported (T171).
            COMPANION_SUFFIXES => shell.companion_suffixes = parse_companion_suffixes(value),
            FILMSTRIP => match value {
                SHOWN => shell.filmstrip = true,
                HIDDEN => shell.filmstrip = false,
                _ => problems.push(bad("shown or hidden")),
            },
            FILMSTRIP_MARKED => match value {
                MARKED => shell.filmstrip_marked = true,
                ALL => shell.filmstrip_marked = false,
                _ => problems.push(bad("all or marked")),
            },
            LIBRARY_MODE => match value {
                "folders" => shell.library_mode = LibraryMode::Folders,
                "catalog" => shell.library_mode = LibraryMode::Catalog,
                _ => problems.push(bad("folders or catalog")),
            },
            LIBRARY_CATALOG | LIBRARY_COLLECTIONS | LIBRARY_FOLDERS | LIBRARY_FAVOURITES
            | LIBRARY_RECENT | LIBRARY_TASKS => match parse_column(value) {
                Some(state) => match key {
                    LIBRARY_CATALOG => shell.library_catalog = state,
                    LIBRARY_COLLECTIONS => shell.library_collections = state,
                    LIBRARY_FOLDERS => shell.library_folders = state,
                    LIBRARY_FAVOURITES => shell.library_favourites = state,
                    LIBRARY_RECENT => shell.library_recent = state,
                    _ => shell.library_tasks = state,
                },
                None => problems.push(bad("open or collapsed")),
            },
            UNFOLDED_COLLECTION_GROUPS => {
                for id in value.split(',').map(str::trim) {
                    match GroupId::parse(id) {
                        Some(id) => {
                            shell.unfolded_groups.insert(id);
                        }
                        None => problems.push(format!(
                            "settings file {}, line {number}: bad identity \"{id}\" in {key} \
                             (expected a whole number from 1), skipped",
                            path.display()
                        )),
                    }
                }
            }
            // A value that cannot be read or lies outside its range keeps that value's default
            // (W3-Q7, T317).
            SHARPEN_AMOUNT => match parse_sharpen_amount(value) {
                Some(amount) => shell.sharpening.amount = amount,
                None => problems.push(bad(&format!(
                    "a whole number from {} to {}",
                    Sharpening::AMOUNT_RANGE.start(),
                    Sharpening::AMOUNT_RANGE.end()
                ))),
            },
            SHARPEN_RADIUS => match parse_sharpen_radius(value) {
                Some(tenths) => shell.sharpening.radius_tenths = tenths,
                None => problems.push(bad(&format!(
                    "a number from {} to {}",
                    tenths_text(*Sharpening::RADIUS_TENTHS_RANGE.start()),
                    tenths_text(*Sharpening::RADIUS_TENTHS_RANGE.end())
                ))),
            },
            SHARPEN_THRESHOLD => match parse_sharpen_threshold(value) {
                Some(threshold) => shell.sharpening.threshold = threshold,
                None => problems.push(bad(&format!(
                    "a whole number from {} to {}",
                    Sharpening::THRESHOLD_RANGE.start(),
                    Sharpening::THRESHOLD_RANGE.end()
                ))),
            },
            SHADOWS_AMOUNT => match value.parse::<u8>() {
                Ok(amount) if shadows::AMOUNT_RANGE.contains(&amount) => {
                    shell.shadows_amount = amount;
                }
                _ => problems.push(bad(&format!(
                    "a whole number from {} to {}",
                    shadows::AMOUNT_RANGE.start(),
                    shadows::AMOUNT_RANGE.end()
                ))),
            },
            CLIP_LEVEL => match value.parse::<u8>() {
                Ok(percent) if Levels::CLIP_PERCENT_RANGE.contains(&percent) => {
                    shell.levels.clip_percent = percent;
                }
                _ => problems.push(bad(&format!(
                    "a whole number from {} to {}",
                    Levels::CLIP_PERCENT_RANGE.start(),
                    Levels::CLIP_PERCENT_RANGE.end()
                ))),
            },
            DEEP_SHADOW_EV => match value.parse::<u8>() {
                Ok(ev) if Levels::SHADOW_EV_RANGE.contains(&ev) => {
                    shell.levels.shadow_ev = ev;
                }
                _ => problems.push(bad(&format!(
                    "a whole number from {} to {}",
                    Levels::SHADOW_EV_RANGE.start(),
                    Levels::SHADOW_EV_RANGE.end()
                ))),
            },
            FOCUS_THRESHOLD => match value.parse::<u16>() {
                Ok(threshold) if FocusMap::THRESHOLD_RANGE.contains(&threshold) => {
                    shell.focus_threshold = threshold;
                }
                _ => problems.push(bad(&format!(
                    "a whole number from {} to {}",
                    FocusMap::THRESHOLD_RANGE.start(),
                    FocusMap::THRESHOLD_RANGE.end()
                ))),
            },
            HIGHLIGHT_COLOUR | SHADOW_COLOUR | FOCUS_COLOUR | FOCUS_POINT_COLOUR => {
                let (colour, default) = match key {
                    HIGHLIGHT_COLOUR => (
                        &mut shell.mark_colours.highlights,
                        MarkColours::DEFAULT.highlights,
                    ),
                    SHADOW_COLOUR => (
                        &mut shell.mark_colours.shadows,
                        MarkColours::DEFAULT.shadows,
                    ),
                    FOCUS_COLOUR => (&mut shell.mark_colours.focus, MarkColours::DEFAULT.focus),
                    FOCUS_POINT_COLOUR => (
                        &mut shell.mark_colours.focus_point,
                        MarkColours::DEFAULT.focus_point,
                    ),
                    _ => continue,
                };
                *colour = match parse_mark_colour(value) {
                    Some(parsed) => parsed,
                    None => {
                        problems.push(bad(
                            "red, orange, yellow, green, cyan, blue, magenta or white",
                        ));
                        default
                    }
                };
            }
            HISTOGRAM_SCALE => {
                shell.histogram_scale = match value {
                    "standard" => HistogramScale::Standard,
                    "ev" => HistogramScale::Ev,
                    _ => {
                        problems.push(bad("standard or ev"));
                        HistogramScale::default()
                    }
                };
            }
            // The import dialog validates these editable templates (T509).
            IMPORT_FOLDER => shell.import_folder = value.to_string(),
            IMPORT_NAME => shell.import_name = value.to_string(),
            // An empty value is no template and no problem; anything but a full path is one
            // problem and no template (T295).
            IMPORT_TEMPLATE if value.is_empty() => shell.import_template = None,
            IMPORT_TEMPLATE => {
                shell.import_template = parse_folder(value);
                if shell.import_template.is_none() {
                    problems.push(format!(
                        "settings file {}, line {number}: bad value \"{value}\" for {key} \
                         (expected a full file path), no template used",
                        path.display()
                    ));
                }
            }
            FAVOURITE | RECENT => match parse_folder(value) {
                Some(folder) if key == FAVOURITE => library.favourites.push(folder),
                Some(folder) => library.recent.push(folder),
                None => problems.push(format!(
                    "settings file {}, line {number}: bad value \"{value}\" for {key} (expected \
                     a full folder path), line ignored",
                    path.display()
                )),
            },
            // The value is checked before the count, so a bad line is reported as bad wherever
            // it is (T200).
            EXTERNAL_PROGRAM => match parse_external_program(value) {
                Some(_) if settings.external_programs.len() >= MAX_EXTERNAL_PROGRAMS => {
                    problems.push(format!(
                        "settings file {}, line {number}: more than {MAX_EXTERNAL_PROGRAMS} \
                         external programs, line ignored",
                        path.display()
                    ));
                }
                Some((program, refused)) => {
                    problems.extend(refused.into_iter().map(|(kind, rule)| {
                        format!(
                            "settings file {}, line {number}: bad {kind} rule \"{rule}\" for \
                             {EXTERNAL_PROGRAM}, rule ignored",
                            path.display()
                        )
                    }));
                    settings.external_programs.push(program);
                }
                None => problems.push(format!(
                    "settings file {}, line {number}: bad value \"{value}\" for {key} (expected \
                     a name, '|' and a full path to a program), line ignored",
                    path.display()
                )),
            },
            // Each unknown name is skipped with a problem; the rest of the line is used (T277).
            // A hidden line names every hidden one, so it replaces an earlier line.
            EDITOR_SECTION_ORDER | EDITOR_HIDDEN_SECTIONS => {
                let (sections, unknown) = layout_names(value, section_from_name);
                problems.extend(
                    unknown
                        .iter()
                        .map(|name| unknown_name(path, number, key, name)),
                );
                let layout = &mut settings.editor_layout;
                if key == EDITOR_SECTION_ORDER {
                    layout.set_section_order(&sections);
                } else {
                    for section in EditorSection::ALL {
                        layout.set_section_shown(section, !sections.contains(&section));
                    }
                }
            }
            EDITOR_ITEM_ORDER | EDITOR_HIDDEN_ITEMS => {
                let (items, unknown) = layout_names(value, EditorItem::from_name);
                problems.extend(
                    unknown
                        .iter()
                        .map(|name| unknown_name(path, number, key, name)),
                );
                let layout = &mut settings.editor_layout;
                if key == EDITOR_ITEM_ORDER {
                    layout.set_item_order(&items);
                } else {
                    for section in EditorSection::ALL {
                        for (item, _) in layout.items(section) {
                            layout.set_item_shown(item, !items.contains(&item));
                        }
                    }
                }
            }
            _ => problems.push(format!(
                "settings file {}, line {number}: unknown key \"{key}\", line ignored",
                path.display()
            )),
        }
    }
    add_profile_suffixes(&mut settings);
    (settings, library, problems)
}

/// Writes the settings without favourites or recent folders ([`save_settings_with_library`]).
pub fn save_settings(path: &Path, settings: &Settings) -> io::Result<()> {
    save_settings_with_library(path, settings, &SavedLibrary::default())
}

/// Writes the settings: creates the folder, writes every key (after the comment line
/// `# RawStride`; `window` only when there is one) to `<file name>.tmp` in the same folder, then renames it onto the settings file
/// (which replaces it on Windows), so a crash never leaves half a file. The library's favourites
/// and recent folders follow, one line each in their order; a path that could not be read back
/// as it is (not UTF-8, a line break in it, spaces at either end, not a full path) is left out.
pub fn save_settings_with_library(
    path: &Path,
    settings: &Settings,
    library: &SavedLibrary,
) -> io::Result<()> {
    let Some(file_name) = path.file_name() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("settings path {} has no file name", path.display()),
        ));
    };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut temp_name = file_name.to_os_string();
    temp_name.push(".tmp");
    let temp = path.with_file_name(temp_name);
    let mut text = format!(
        "# RawStride\n{CREATE_IIM} = {}\n{FALLBACK_ENCODING} = {}\n",
        settings.create_iim,
        fallback_value(settings.fallback)
    );
    if settings.check_updates_at_startup {
        text.push_str(&format!("{CHECK_UPDATES_AT_STARTUP} = true\n"));
    }
    if settings.catalog {
        text.push_str(&format!("{CATALOG} = true\n"));
    }
    if settings.exiftool_writes_sidecars {
        text.push_str(&format!("{SIDECAR_WRITER} = {EXIFTOOL}\n"));
    }
    text.push_str(&map_lines(settings));
    text.push_str(&shell_lines(&settings.shell));
    text.push_str(&editor_layout_lines(&settings.editor_layout));
    text.push_str(&external_program_lines(&settings.external_programs));
    text.push_str(&library_lines(library));
    let written = write_synced(&temp, text.as_bytes()).and_then(|()| std::fs::rename(&temp, path));
    if written.is_err() {
        // Best effort: the error of the write or the rename is the one reported.
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// Writes the bytes to a new file and waits until they are on the disk, so the rename that follows
/// never puts an incomplete file in place.
fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// The lines of the settings page Map (T589), each only when it is not the default.
fn map_lines(settings: &Settings) -> String {
    let defaults = Settings::default();
    let mut text = String::new();
    if settings.map_source == MapSource::Street {
        text.push_str(&format!("{MAP_SOURCE} = {STREET}\n"));
    }
    if settings.map_tile_address != defaults.map_tile_address {
        text.push_str(&format!(
            "{MAP_TILE_ADDRESS} = {}\n",
            settings.map_tile_address
        ));
    }
    if settings.map_attribution != defaults.map_attribution {
        text.push_str(&format!(
            "{MAP_ATTRIBUTION} = {}\n",
            settings.map_attribution
        ));
    }
    if settings.map_cache_mb != defaults.map_cache_mb {
        text.push_str(&format!("{MAP_CACHE_MB} = {}\n", settings.map_cache_mb));
    }
    text
}

/// The lines of the main window's remembered state.
fn shell_lines(shell: &ShellSettings) -> String {
    let mut text = format!("{THEME} = {}\n", theme_value(shell.theme));
    if let Some(w) = shell.window {
        text.push_str(&format!(
            "{WINDOW} = {},{},{},{},{}\n",
            w.x, w.y, w.width, w.height, w.scale
        ));
    }
    text.push_str(&format!(
        "{WINDOW_MAXIMIZED} = {}\n{FULLSCREEN} = {}\n{LEFT_COLUMN_WIDTH} = {}\n\
         {RIGHT_COLUMN_WIDTH} = {}\n{LEFT_COLUMN} = {}\n{RIGHT_COLUMN} = {}\n\
         {COLUMNS_HIDDEN} = {}\n{INSPECTOR_INFO} = {}\n{INSPECTOR_EDITS} = {}\n{INSPECTOR_METADATA} = {}\n\
         {PREVIEW_COLUMN} = {}\n{PREVIEW_COLUMN_WIDTH} = {}\n{PREVIEW_INFO} = {}\n\
         {PREVIEW_ZOOM} = {}\n{FILMSTRIP} = {}\n{FILMSTRIP_MARKED} = {}\n{PREVIEW_HIDDEN} = {}\n\
         {KEY_ACTION_WIDTH} = {}\n",
        shell.window_maximized,
        shell.fullscreen,
        shell.left_column_width,
        shell.right_column_width,
        column_value(shell.left_column),
        column_value(shell.right_column),
        shell.columns_hidden,
        column_value(shell.inspector_info),
        column_value(shell.inspector_edits),
        column_value(shell.inspector_metadata),
        column_value(shell.preview_column),
        shell.preview_column_width,
        column_value(shell.preview_info),
        column_value(shell.preview_zoom),
        if shell.filmstrip { SHOWN } else { HIDDEN },
        if shell.filmstrip_marked { MARKED } else { ALL },
        shell.preview_hidden,
        shell.key_action_width
    ));
    text.push_str(&format!(
        "{EDITOR_CONTENT} = {}\n{EDITOR_CREATOR_RIGHTS} = {}\n{EDITOR_TIME_PLACE} = {}\n\
         {EDITOR_ASSIGNMENT} = {}\n{EDITOR_RATING_LABEL} = {}\n{EDITOR_LICENCE} = {}\n",
        column_value(shell.editor_content),
        column_value(shell.editor_creator_rights),
        column_value(shell.editor_time_place),
        column_value(shell.editor_assignment),
        column_value(shell.editor_rating_label),
        column_value(shell.editor_licence)
    ));
    text.push_str(&format!(
        "{LIBRARY_MODE} = {}\n{LIBRARY_CATALOG} = {}\n{LIBRARY_COLLECTIONS} = {}\n{LIBRARY_FOLDERS} = {}\n{LIBRARY_FAVOURITES} = {}\n{LIBRARY_RECENT} = {}\n\
         {LIBRARY_TASKS} = {}\n",
        match shell.library_mode {
            LibraryMode::Folders => "folders",
            LibraryMode::Catalog => "catalog",
        },
        column_value(shell.library_catalog),
        column_value(shell.library_collections),
        column_value(shell.library_folders),
        column_value(shell.library_favourites),
        column_value(shell.library_recent),
        column_value(shell.library_tasks)
    ));
    if !shell.unfolded_groups.is_empty() {
        let ids: Vec<_> = shell
            .unfolded_groups
            .iter()
            .map(GroupId::to_string)
            .collect();
        text.push_str(&format!(
            "{UNFOLDED_COLLECTION_GROUPS} = {}\n",
            ids.join(", ")
        ));
    }
    text.push_str(&format!(
        "{SORT} = {}\n{SORT_DESCENDING} = {}\n",
        sort_key_value(shell.sort.key),
        shell.sort.descending
    ));
    text.push_str(&format!(
        "{PREVIEW_HISTOGRAM} = {}\n{INSPECTOR_HISTOGRAM} = {}\n",
        column_value(shell.preview_histogram),
        column_value(shell.inspector_histogram)
    ));
    text.push_str(&format!(
        "{CLIP_HIGHLIGHTS} = {}\n{CLIP_SHADOWS} = {}\n{FOCUS_MARKING} = {}\n{FOCUS_POINT} = {}\n{SHOW_CROP} = {}\n{PREVIEW_CLIPPING} = {}\n{INSPECTOR_CAMERA_DATA} = {}\n{PREVIEW_CAMERA_DATA} = {}\n{INSPECTOR_LOCATION} = {}\n{PREVIEW_LOCATION} = {}\n",
        shell.clip_highlights,
        shell.clip_shadows,
        shell.focus_marking,
        shell.focus_point,
        shell.show_crop,
        column_value(shell.preview_clipping),
        column_value(shell.inspector_camera_data),
        column_value(shell.preview_camera_data),
        column_value(shell.inspector_location),
        column_value(shell.preview_location)
    ));
    text.push_str(&format!(
        "{COMPARE_ABOVE_BELOW} = {}\n{COMPARE_LOCKED} = {}\n",
        shell.compare_above_below, shell.compare_locked
    ));
    text.push_str(&format!(
        "{IMPORT_FOLDER} = {}\n{IMPORT_NAME} = {}\n{IMPORT_INCREMENTAL} = {}\n",
        shell.import_folder, shell.import_name, shell.import_incremental
    ));
    // Only a chosen template that is read back as it is, so a file without one is written as
    // before T295.
    if let Some(value) = shell
        .import_template
        .as_deref()
        .and_then(Path::to_str)
        .filter(|value| parse_folder(value).as_deref() == shell.import_template.as_deref())
    {
        text.push_str(&format!("{IMPORT_TEMPLATE} = {value}\n"));
    }
    text.push_str(&format!(
        "{MOVE_TO_SUBFOLDERS} = {}\n{COMPANION_SUFFIXES} = {}\n",
        shell.move_to_subfolders,
        shell.companion_suffixes.join(", ")
    ));
    text.push_str(&format!(
        "{THUMBNAIL_BUTTONS} = {}\n",
        shell.thumbnail_buttons
    ));
    text.push_str(&format!("{EDIT_MARKS} = {}\n", shell.edit_marks));
    text.push_str(&format!(
        "{EXPORTS_AS_IMAGES} = {}\n",
        shell.exports_as_images
    ));
    text.push_str(&format!(
        "{EXPORTS_ON_THUMBNAILS} = {}\n",
        shell.exports_on_thumbnails
    ));
    // The sharpening's three values (T317).
    text.push_str(&format!(
        "{SHARPEN_AMOUNT} = {}\n{SHARPEN_RADIUS} = {}\n{SHARPEN_THRESHOLD} = {}\n",
        shell.sharpening.amount,
        tenths_text(shell.sharpening.radius_tenths),
        shell.sharpening.threshold
    ));
    text.push_str(&format!("{SHADOWS_AMOUNT} = {}\n", shell.shadows_amount));
    text.push_str(&format!(
        "{AUTO_EXPOSURE_AT_START} = {}\n",
        shell.auto_exposure_at_start
    ));
    text.push_str(&format!(
        "{CLIP_LEVEL} = {}\n{DEEP_SHADOW_EV} = {}\n{FOCUS_THRESHOLD} = {}\n",
        shell.levels.clip_percent, shell.levels.shadow_ev, shell.focus_threshold
    ));
    text.push_str(&format!(
        "{HIGHLIGHT_COLOUR} = {}\n{SHADOW_COLOUR} = {}\n{FOCUS_COLOUR} = {}\n{FOCUS_POINT_COLOUR} = {}\n",
        mark_colour_value(shell.mark_colours.highlights),
        mark_colour_value(shell.mark_colours.shadows),
        mark_colour_value(shell.mark_colours.focus),
        mark_colour_value(shell.mark_colours.focus_point)
    ));
    let scale = match shell.histogram_scale {
        HistogramScale::Standard => "standard",
        HistogramScale::Ev => "ev",
    };
    text.push_str(&format!("{HISTOGRAM_SCALE} = {scale}\n"));
    text
}

/// Tenths written as a number with one decimal, `6` as `0.6` (T317).
fn tenths_text(tenths: u8) -> String {
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// The sharpening's amount, a whole number inside its range (T317).
fn parse_sharpen_amount(value: &str) -> Option<u16> {
    value
        .parse::<u16>()
        .ok()
        .filter(|amount| Sharpening::AMOUNT_RANGE.contains(amount))
}

/// The sharpening's radius in pixels, made into tenths: a finite number rounded to tenths and
/// then checked against the range, before any cast, so 0.25 is 3 tenths (T317).
fn parse_sharpen_radius(value: &str) -> Option<u8> {
    let pixels = value.parse::<f64>().ok().filter(|v| v.is_finite())?;
    let tenths = (pixels * 10.0).round();
    let start = f64::from(*Sharpening::RADIUS_TENTHS_RANGE.start());
    let end = f64::from(*Sharpening::RADIUS_TENTHS_RANGE.end());
    if !(start..=end).contains(&tenths) {
        return None;
    }
    u8::try_from(tenths as i64).ok()
}

/// The sharpening's threshold, a whole number inside its range (T317).
fn parse_sharpen_threshold(value: &str) -> Option<u8> {
    value
        .parse::<u8>()
        .ok()
        .filter(|threshold| Sharpening::THRESHOLD_RANGE.contains(threshold))
}

/// The lines of the metadata window's layout (T277), each only when it differs from the
/// default, so a file with the default layout has none: the sections in the layout's order; every
/// item of every section, the sections in `EditorSection::ALL` order and each section's items in
/// the layout's order; the hidden sections and the hidden items in the same orders.
fn editor_layout_lines(layout: &EditorLayout) -> String {
    let mut text = String::new();
    let sections = layout.sections();
    let section_order: Vec<EditorSection> = sections.iter().map(|(section, _)| *section).collect();
    if section_order != EditorSection::ALL {
        let names: Vec<&str> = section_order.iter().map(|s| section_name(*s)).collect();
        text.push_str(&format!("{EDITOR_SECTION_ORDER} = {}\n", names.join(", ")));
    }
    let items: Vec<(EditorItem, bool)> = EditorSection::ALL
        .into_iter()
        .flat_map(|section| layout.items(section))
        .collect();
    let default_items: Vec<EditorItem> = EditorSection::ALL
        .into_iter()
        .flat_map(EditorItem::defaults)
        .collect();
    if items.iter().map(|(item, _)| *item).ne(default_items) {
        let names: Vec<&str> = items.iter().map(|(item, _)| item.name()).collect();
        text.push_str(&format!("{EDITOR_ITEM_ORDER} = {}\n", names.join(", ")));
    }
    let hidden_sections: Vec<&str> = sections
        .iter()
        .filter(|(_, shown)| !*shown)
        .map(|(section, _)| section_name(*section))
        .collect();
    if !hidden_sections.is_empty() {
        text.push_str(&format!(
            "{EDITOR_HIDDEN_SECTIONS} = {}\n",
            hidden_sections.join(", ")
        ));
    }
    let hidden_items: Vec<&str> = items
        .iter()
        .filter(|(_, shown)| !*shown)
        .map(|(item, _)| item.name())
        .collect();
    if !hidden_items.is_empty() {
        text.push_str(&format!(
            "{EDITOR_HIDDEN_ITEMS} = {}\n",
            hidden_items.join(", ")
        ));
    }
    text
}

/// The entries of a layout line (T277), separated by commas and trimmed, an empty entry left
/// out: those `from_name` knows in their order, and the names it does not know.
fn layout_names<T>(value: &str, from_name: impl Fn(&str) -> Option<T>) -> (Vec<T>, Vec<String>) {
    let mut known = Vec::new();
    let mut unknown = Vec::new();
    for name in value
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        match from_name(name) {
            Some(entry) => known.push(entry),
            None => unknown.push(name.to_string()),
        }
    }
    (known, unknown)
}

/// The problem of an unknown name on a layout line (T277).
fn unknown_name(path: &Path, number: usize, key: &str, name: &str) -> String {
    format!(
        "settings file {}, line {number}: unknown name \"{name}\" for {key}, name skipped",
        path.display()
    )
}

/// The companion suffixes by default: `dop`, `pp3`, `on1` (U9-Q10).
fn default_companion_suffixes() -> Vec<String> {
    DEFAULT_COMPANION_SUFFIXES
        .iter()
        .map(|suffix| (*suffix).to_string())
        .collect()
}

/// The suffixes of a `companion_suffixes` line, separated by commas: each trimmed and in lower
/// case; an empty entry, or one holding `.`, `/`, `\`, `:` or a space, is dropped. A line with no
/// valid entry gives the default. The Settings window's field Companion File Suffixes is read the
/// same way (ADR 0017 U8-Q10, T281).
pub fn parse_companion_suffixes(value: &str) -> Vec<String> {
    let suffixes: Vec<String> = value
        .split(',')
        .map(|entry| entry.trim().to_lowercase())
        .filter(|entry| !entry.is_empty() && !entry.contains(['.', '/', '\\', ':', ' ']))
        .collect();
    if suffixes.is_empty() {
        default_companion_suffixes()
    } else {
        suffixes
    }
}

/// The `favourite` and `recent` lines, each list in its order; a path that [`parse_folder`] would
/// not give back as it is, is left out.
fn library_lines(library: &SavedLibrary) -> String {
    let mut text = String::new();
    for (key, folders) in [(FAVOURITE, &library.favourites), (RECENT, &library.recent)] {
        for folder in folders {
            if let Some(value) = folder.to_str()
                && parse_folder(value).as_deref() == Some(folder.as_path())
            {
                text.push_str(&format!("{key} = {value}\n"));
            }
        }
    }
    text
}

/// The `external_program` lines in the list's order (T200), `<name> | <path>`, with
/// ` | <edit file rule> | <export rule>` added for an active profile (ADR 0029 §2.1.1, T410). A
/// program that
/// [`parse_external_program`] would not give back as it is, is left out; of those left, the first
/// [`MAX_EXTERNAL_PROGRAMS`] are written.
fn external_program_lines(programs: &[ExternalProgram]) -> String {
    let mut text = String::new();
    for line_value in programs
        .iter()
        .filter_map(|program| {
            let path = program.path.to_str()?;
            let mut line_value = format!("{} | {path}", program.name);
            if program.profile.is_active() {
                let rule_text =
                    |rule: Option<&NamePattern>| rule.map(NamePattern::to_text).unwrap_or_default();
                let edit = rule_text(program.profile.edit_file.as_ref());
                let export = rule_text(program.profile.export.as_ref());
                line_value.push_str(&format!(" | {edit} | {export}"));
            }
            let (parsed, refused) = parse_external_program(&line_value)?;
            (refused.is_empty() && parsed == *program).then_some(line_value)
        })
        .take(MAX_EXTERNAL_PROGRAMS)
    {
        text.push_str(&format!("{EXTERNAL_PROGRAM} = {line_value}\n"));
    }
    text
}

/// The program of an `external_program` line, `<name> | <path>` (T200) or
/// `<name> | <path> | <edit file rule> | <export rule>` (ADR 0029 §2.1.1, T410): exactly two or
/// four fields, each trimmed; the name not empty and without a line break, the path a full path
/// ([`parse_folder`]). The file need not exist. An empty rule is absent; a rule
/// [`NamePattern::parse`] refuses is absent and returned with its kind, the program kept.
fn parse_external_program(value: &str) -> Option<(ExternalProgram, Vec<(&'static str, String)>)> {
    let fields: Vec<_> = value.split('|').map(str::trim).collect();
    let (name, path, edit, export) = match *fields.as_slice() {
        [name, path] => (name, path, "", ""),
        [name, path, edit, export] => (name, path, edit, export),
        _ => return None,
    };
    if name.is_empty() || name.contains(['\n', '\r']) {
        return None;
    }
    let path = parse_folder(path)?;
    let mut refused = Vec::new();
    let mut parse_rule = |kind, rule: &str| {
        if rule.is_empty() {
            return None;
        }
        match NamePattern::parse(rule) {
            Ok(pattern) => Some(pattern),
            Err(_) => {
                refused.push((kind, rule.to_string()));
                None
            }
        }
    };
    let profile = EditorProfile {
        edit_file: parse_rule("edit file", edit),
        export: parse_rule("export", export),
    };
    Some((
        ExternalProgram {
            name: name.to_string(),
            path,
            profile,
        },
        refused,
    ))
}

/// Appends missing companion suffixes from the edit file rules in
/// `<name> | <path> | <edit file rule> | <export rule>` lines, in program order
/// (ADR 0029 §2.1.1, P-Q15, T410).
pub fn add_profile_suffixes(settings: &mut Settings) {
    let suffixes = &mut settings.shell.companion_suffixes;
    for program in &settings.external_programs {
        if let Some(suffix) = program.profile.companion_suffix()
            && !suffixes.contains(&suffix)
        {
            suffixes.push(suffix);
        }
    }
}

/// Validates every profile row before applying any (ADR 0029 §2.1.2, P-Q16, T411).
/// Call before tidying program rows, then add the companion suffixes separately.
pub fn apply_profile_texts(
    programs: &mut [ExternalProgram],
    texts: &[ProfileTexts],
) -> Result<(), PatternError> {
    let profiles = texts
        .iter()
        .map(ProfileTexts::profile)
        .collect::<Result<Vec<_>, _>>()?;
    for (program, profile) in programs.iter_mut().zip(profiles) {
        program.profile = profile;
    }
    Ok(())
}

/// The list the Settings window saves (T200): each name without `|` and line breaks and trimmed;
/// an empty name becomes the file name of its path without the extension, and a program with no
/// such name either is dropped; at most [`MAX_EXTERNAL_PROGRAMS`] are kept. The paths are not
/// changed. Profiles from `<name> | <path> | <edit file rule> | <export rule>` lines are kept
/// with their program (ADR 0029 §2.1.1, T410).
pub fn tidied_programs(programs: &[ExternalProgram]) -> Vec<ExternalProgram> {
    let cleaned = |name: &str| {
        name.chars()
            .filter(|c| !matches!(c, '|' | '\n' | '\r'))
            .collect::<String>()
            .trim()
            .to_string()
    };
    programs
        .iter()
        .filter_map(|program| {
            let mut name = cleaned(&program.name);
            if name.is_empty() {
                name = program
                    .path
                    .file_stem()
                    .map(|stem| cleaned(&stem.to_string_lossy()))
                    .unwrap_or_default();
            }
            (!name.is_empty()).then(|| ExternalProgram {
                name,
                path: program.path.clone(),
                profile: program.profile.clone(),
            })
        })
        .take(MAX_EXTERNAL_PROGRAMS)
        .collect()
}

/// The folder of a `favourite` or `recent` line, or the file of the `import_template` line
/// (T295): a full path without a line break or spaces at
/// either end (they would be lost when the line is read).
fn parse_folder(value: &str) -> Option<PathBuf> {
    let folder = Path::new(value);
    let readable = !value.is_empty()
        && value.trim() == value
        && !value.contains(['\n', '\r'])
        && folder.is_absolute();
    readable.then(|| folder.to_path_buf())
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn theme_value(theme: Theme) -> &'static str {
    match theme {
        Theme::Dark => "dark",
        Theme::Light => "light",
    }
}

fn parse_theme(value: &str) -> Option<Theme> {
    match value {
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        _ => None,
    }
}

fn mark_colour_value(colour: MarkColour) -> &'static str {
    match colour {
        MarkColour::Red => "red",
        MarkColour::Orange => "orange",
        MarkColour::Yellow => "yellow",
        MarkColour::Green => "green",
        MarkColour::Cyan => "cyan",
        MarkColour::Blue => "blue",
        MarkColour::Magenta => "magenta",
        MarkColour::White => "white",
    }
}

fn parse_mark_colour(value: &str) -> Option<MarkColour> {
    MarkColour::ALL
        .into_iter()
        .find(|&colour| mark_colour_value(colour) == value)
}

fn sort_key_value(key: SortKey) -> &'static str {
    match key {
        SortKey::Name => "name",
        SortKey::Capture => "capture",
        SortKey::Modified => "modified",
        SortKey::Type => "type",
        SortKey::Rating => "rating",
    }
}

fn parse_sort_key(value: &str) -> Option<SortKey> {
    match value {
        "name" => Some(SortKey::Name),
        "capture" => Some(SortKey::Capture),
        "modified" => Some(SortKey::Modified),
        "type" => Some(SortKey::Type),
        "rating" => Some(SortKey::Rating),
        _ => None,
    }
}

fn column_value(state: ColumnState) -> &'static str {
    match state {
        ColumnState::Open => "open",
        ColumnState::Collapsed => "collapsed",
    }
}

fn parse_column(value: &str) -> Option<ColumnState> {
    match value {
        "open" => Some(ColumnState::Open),
        "collapsed" => Some(ColumnState::Collapsed),
        _ => None,
    }
}

/// `x,y,width,height,scale`: whole points and a positive, finite scale.
fn parse_window(value: &str) -> Option<WindowRect> {
    let parts: Vec<&str> = value.split(',').map(str::trim).collect();
    let [x, y, width, height, scale] = parts.as_slice() else {
        return None;
    };
    let scale: f32 = scale.parse().ok()?;
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    Some(WindowRect {
        x: x.parse().ok()?,
        y: y.parse().ok()?,
        width: width.parse().ok()?,
        height: height.parse().ok()?,
        scale,
    })
}

/// The file value of an encoding.
fn fallback_value(fallback: Fallback) -> &'static str {
    match fallback {
        Fallback::Windows1252 => WINDOWS_1252,
        Fallback::Latin1 => ISO_8859_1,
    }
}

/// The encoding of a file value; `None` for an unknown value.
fn parse_fallback(value: &str) -> Option<Fallback> {
    match value {
        WINDOWS_1252 => Some(Fallback::Windows1252),
        ISO_8859_1 => Some(Fallback::Latin1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use rawstride_metadata::SidecarWriter;
    use rawstride_metadata::edit::EditOptions;
    use rawstride_metadata::iim::Fallback;
    use rawstride_metadata::write_plan::WriteSettings;
    use rawstride_viewcore::{FocusMap, Levels, Sharpening};

    use super::{
        ExternalProgram, MAX_EXTERNAL_PROGRAMS, MapSource, SavedLibrary, Settings, ShellSettings,
        TileSource, WindowRect, add_profile_suffixes, apply_profile_texts, load_settings,
        load_settings_and_library, save_settings, save_settings_with_library, settings_path,
        tidied_programs,
    };
    use crate::clipping::{MarkColour, MarkColours};
    use crate::editor::EditorSection;
    use crate::editor_layout::{EditorItem, EditorLayout};
    use crate::editor_profile::{
        EditorProfile, NamePattern, PatternError, ProfileTexts, dxo_photolab_profile,
    };
    use crate::histogram::HistogramScale;
    use crate::shell::{ColumnState, Theme};
    use crate::sort::{SORT_KEYS, SortKey, SortOrder};
    use crate::tabs::LibraryMode;

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

    /// A new temporary folder (not created), removed with its contents when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("rawstride-settings-{}-{id}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            Self(path)
        }

        /// Creates the folder and writes `settings.txt` in it.
        fn with_file(text: &str) -> (Self, PathBuf) {
            let dir = Self::new();
            std::fs::create_dir_all(&dir.0).unwrap();
            let path = dir.0.join("settings.txt");
            std::fs::write(&path, text).unwrap();
            (dir, path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn file_names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// Asserts exactly one problem, naming the line.
    fn assert_one_problem_on_line(problems: &[String], line: usize) {
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains(&format!("line {line}:")),
            "{:?} does not name line {line}",
            problems[0]
        );
    }

    /// The way back to ExifTool's writing (T728, T731): read in any letter case, written back at every
    /// save only when it was there, and without it RawStride writes.
    #[test]
    fn the_sidecar_writer_line_is_kept_only_when_it_was_there() {
        let line = "sidecar_writer = exiftool";
        let save = |path: &Path, settings: &Settings| {
            save_settings_with_library(path, settings, &SavedLibrary::default()).unwrap();
            std::fs::read_to_string(path).unwrap()
        };
        for value in ["exiftool", "ExifTool", "EXIFTOOL"] {
            let (_dir, path) =
                TempDir::with_file(&format!("# RawStride\nsidecar_writer = {value}\n"));
            for theme in [Theme::Light, Theme::Dark] {
                let (mut settings, problems) = load_settings(&path);
                assert!(problems.is_empty(), "{problems:?}");
                assert!(settings.exiftool_writes_sidecars);
                assert_eq!(settings.edit_options().writer, SidecarWriter::ExifTool);
                settings.shell.theme = theme;
                let text = save(&path, &settings);
                assert_eq!(
                    text.lines().filter(|saved| *saved == line).count(),
                    1,
                    "{text}"
                );
            }
        }

        let (_dir, path) = TempDir::with_file("# RawStride\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!settings.exiftool_writes_sidecars);
        assert_eq!(settings.edit_options().writer, SidecarWriter::RawStride);
        assert!(!save(&path, &settings).contains("sidecar_writer"));
    }

    #[test]
    fn another_sidecar_writer_is_a_problem_and_gone_after_a_save() {
        for value in ["rawstride", "exif tool", ""] {
            let (_dir, path) =
                TempDir::with_file(&format!("create_iim = true\nsidecar_writer = {value}\n"));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 2);
            assert!(problems[0].contains("expected exiftool"), "{problems:?}");
            assert!(settings.create_iim && !settings.exiftool_writes_sidecars);
            assert_eq!(settings.edit_options().writer, SidecarWriter::RawStride);
            save_settings_with_library(&path, &settings, &SavedLibrary::default()).unwrap();
            assert!(
                !std::fs::read_to_string(&path)
                    .unwrap()
                    .contains("sidecar_writer")
            );
            assert!(load_settings(&path).1.is_empty());
        }
    }

    #[test]
    fn startup_update_checks_default_to_off_with_or_without_a_settings_file() {
        assert!(!Settings::default().check_updates_at_startup);
        let (_dir, path) = TempDir::with_file("# RawStride\nfallback_encoding = iso-8859-1\n");
        let (settings, problems) = load_settings(&path);
        assert!(!settings.check_updates_at_startup);
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn startup_update_check_opt_in_is_saved_after_the_encoding_and_false_is_omitted() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let mut settings = Settings {
            check_updates_at_startup: true,
            fallback: Fallback::Latin1,
            ..Settings::default()
        };
        save_settings_with_library(&path, &settings, &SavedLibrary::default()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("\nfallback_encoding = iso-8859-1\ncheck_updates_at_startup = true\n")
        );
        let (loaded, problems) = load_settings(&path);
        assert!(loaded.check_updates_at_startup);
        assert!(problems.is_empty(), "{problems:?}");

        settings.check_updates_at_startup = false;
        save_settings_with_library(&path, &settings, &SavedLibrary::default()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("check_updates_at_startup"));
    }

    #[test]
    fn an_invalid_startup_update_setting_keeps_it_off_and_reports_the_key() {
        let (_dir, path) = TempDir::with_file("# RawStride\ncheck_updates_at_startup = yes\n");
        let (settings, problems) = load_settings(&path);
        assert!(!settings.check_updates_at_startup);
        assert_one_problem_on_line(&problems, 2);
        assert!(problems[0].contains("check_updates_at_startup"));
    }

    /// The four settings of the page Map (ADR 0028 L9, T589) are saved and read back; the
    /// defaults write no line.
    #[test]
    fn the_map_settings_are_saved_and_read_and_the_defaults_write_no_line() {
        let defaults = Settings::default();
        assert_eq!(defaults.map_source, MapSource::BuiltIn);
        assert_eq!(
            defaults.map_tile_address,
            "https://tile.openstreetmap.org/{z}/{x}/{y}.png"
        );
        assert_eq!(defaults.map_attribution, "© OpenStreetMap contributors");
        assert_eq!(defaults.map_cache_mb, 500);

        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        save_settings(&path, &defaults).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("map_"), "{text}");

        let settings = Settings {
            map_source: MapSource::Street,
            map_tile_address: "https://tiles.example.com/{z}/{x}/{y}.png?key=a".to_owned(),
            map_attribution: "© Example".to_owned(),
            map_cache_mb: 1234,
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        for line in [
            "\nmap_source = street\n",
            "\nmap_tile_address = https://tiles.example.com/{z}/{x}/{y}.png?key=a\n",
            "\nmap_attribution = © Example\n",
            "\nmap_cache_mb = 1234\n",
        ] {
            assert!(text.contains(line), "{line:?} not in {text}");
        }
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded, settings);

        let (_dir, path) = TempDir::with_file("# RawStride\nmap_source = built-in\n");
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded.map_source, MapSource::BuiltIn);
    }

    #[test]
    fn a_bad_map_source_or_disk_space_keeps_the_default_and_reports_the_key() {
        let (_dir, path) = TempDir::with_file("# RawStride\nmap_source = satellite\n");
        let (settings, problems) = load_settings(&path);
        assert_eq!(settings.map_source, MapSource::BuiltIn);
        assert_one_problem_on_line(&problems, 2);
        assert!(problems[0].contains("map_source"), "{problems:?}");

        let (_dir, path) = TempDir::with_file("# RawStride\n\nmap_cache_mb = x\n");
        let (settings, problems) = load_settings(&path);
        assert_eq!(settings.map_cache_mb, 500);
        assert_one_problem_on_line(&problems, 3);
        assert!(problems[0].contains("map_cache_mb"), "{problems:?}");
    }

    /// A disk space outside 50–20,000 MB is clamped without a problem (L9-Q7).
    #[test]
    fn a_map_disk_space_outside_the_range_is_clamped_without_a_problem() {
        for (value, expected) in [
            ("10", 50),
            ("99999", 20_000),
            ("-3", 50),
            ("99999999999999999999", 20_000),
            ("50", 50),
            ("20000", 20_000),
        ] {
            let (_dir, path) = TempDir::with_file(&format!("map_cache_mb = {value}\n"));
            let (settings, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{value}: {problems:?}");
            assert_eq!(settings.map_cache_mb, expected, "{value}");
        }
    }

    /// The tile source of the settings (L9-Q1): the default, a valid other address, and an
    /// address without `{y}`, which gives OpenStreetMap's with its own attribution.
    #[test]
    fn the_tile_source_comes_from_the_address_or_falls_back_to_openstreetmap() {
        let default = Settings::default().tile_source();
        assert_eq!(default, TileSource::openstreetmap());
        assert_eq!(
            default.template(),
            "https://tile.openstreetmap.org/{z}/{x}/{y}.png"
        );
        assert_eq!(default.attribution(), "© OpenStreetMap contributors");
        assert_eq!(default.max_zoom(), 19);

        let other = Settings {
            map_tile_address: "https://tiles.example.com/{z}/{x}/{y}.png".to_owned(),
            map_attribution: "© Example".to_owned(),
            ..Settings::default()
        }
        .tile_source();
        assert_eq!(
            other.template(),
            "https://tiles.example.com/{z}/{x}/{y}.png"
        );
        assert_eq!(other.attribution(), "© Example");
        assert_eq!(other.max_zoom(), 19);

        let without_y = Settings {
            map_tile_address: "https://tiles.example.com/{z}/{x}.png".to_owned(),
            map_attribution: "© Example".to_owned(),
            ..Settings::default()
        }
        .tile_source();
        assert_eq!(without_y, TileSource::openstreetmap());
        assert_eq!(without_y.attribution(), "© OpenStreetMap contributors");
    }

    /// Restore Defaults of the page Map sets the four map settings back and nothing else.
    #[test]
    fn restore_map_defaults_sets_only_the_map_settings_back() {
        let mut settings = Settings {
            map_source: MapSource::Street,
            map_tile_address: "https://tiles.example.com/{z}/{x}/{y}.png".to_owned(),
            map_attribution: "© Example".to_owned(),
            map_cache_mb: 60,
            catalog: true,
            create_iim: true,
            ..Settings::default()
        };
        settings.restore_map_defaults();
        assert_eq!(
            settings,
            Settings {
                catalog: true,
                create_iim: true,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn the_catalog_is_off_by_default_and_only_written_when_enabled() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let mut settings = Settings::default();
        assert!(!settings.catalog);
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.lines().any(|line| line.starts_with("catalog = ")));
        assert!(text.lines().any(|line| line == "library_catalog = open"));
        let (loaded, problems) = load_settings(&path);
        assert!(!loaded.catalog);
        assert!(problems.is_empty(), "{problems:?}");

        settings.catalog = true;
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.lines().any(|line| line == "catalog = true"));
        let (loaded, problems) = load_settings(&path);
        assert!(loaded.catalog);
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn an_invalid_catalog_setting_keeps_it_off_and_reports_the_key() {
        let (_dir, path) = TempDir::with_file("# RawStride\ncatalog = yes\n");
        let (settings, problems) = load_settings(&path);
        assert!(!settings.catalog);
        assert_one_problem_on_line(&problems, 2);
        assert!(problems[0].contains("catalog"));
    }

    #[test]
    fn defaults_are_no_iim_and_windows_1252() {
        let settings = Settings::default();
        assert!(!settings.create_iim);
        assert_eq!(settings.fallback, Fallback::Windows1252);
    }

    #[test]
    fn missing_file_gives_defaults_and_no_problem() {
        let dir = TempDir::new();
        let (settings, problems) = load_settings(&dir.0.join("settings.txt"));
        assert_eq!(settings, Settings::default());
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn save_then_load_gives_the_same_settings_for_all_four_combinations() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        // The same file each time: every save after the first replaces an existing file.
        for create_iim in [false, true] {
            for fallback in [Fallback::Windows1252, Fallback::Latin1] {
                let settings = Settings {
                    create_iim,
                    fallback,
                    ..Settings::default()
                };
                save_settings(&path, &settings).unwrap();
                let (loaded, problems) = load_settings(&path);
                assert_eq!(loaded, settings);
                assert!(problems.is_empty(), "{problems:?}");
            }
        }
    }

    #[test]
    fn saved_file_has_the_comment_line_and_every_key() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let settings = Settings {
            create_iim: true,
            fallback: Fallback::Latin1,
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# RawStride\ncreate_iim = true\nfallback_encoding = iso-8859-1\ntheme = dark\n\
             window_maximized = false\nfullscreen = false\nleft_column_width = 240\n\
             right_column_width = 300\nleft_column = open\nright_column = collapsed\n\
             columns_hidden = false\ninspector_info = open\ninspector_edits = open\ninspector_metadata = open\n\
             preview_column = open\npreview_column_width = 300\npreview_info = open\n\
             preview_zoom = open\nfilmstrip = shown\nfilmstrip_marked = all\n\
             preview_hidden = false\nkey_action_width = 220\neditor_content = open\n\
             editor_creator_rights = open\n\
             editor_time_place = open\neditor_assignment = open\n\
             editor_rating_label = open\neditor_licence = open\nlibrary_mode = folders\n\
             library_catalog = open\nlibrary_collections = open\nlibrary_folders = open\n\
             library_favourites = open\nlibrary_recent = open\nlibrary_tasks = open\n\
             sort = name\n\
             sort_descending = false\npreview_histogram = open\ninspector_histogram = open\n\
             clip_highlights = false\nclip_shadows = false\nfocus_marking = false\nfocus_point = false\nshow_crop = false\n\
             preview_clipping = open\n\
             inspector_camera_data = collapsed\npreview_camera_data = collapsed\n\
             inspector_location = collapsed\npreview_location = collapsed\n\
             compare_above_below = false\ncompare_locked = true\n\
             import_folder = {year}/{date} {job}\nimport_name = {name}\n\
             import_incremental = true\n\
             move_to_subfolders = false\ncompanion_suffixes = dop, pp3, on1\n\
             thumbnail_buttons = true\n\
             edit_marks = true\n\
             exports_as_images = false\n\
             exports_on_thumbnails = true\n\
             sharpen_amount = 80\nsharpen_radius = 0.8\nsharpen_threshold = 2\nshadows_amount = 50\n\
             auto_exposure_at_start = true\nclip_level = 100\ndeep_shadow_ev = 8\nfocus_threshold = 160\n\
             highlight_colour = red\nshadow_colour = blue\nfocus_colour = green\nfocus_point_colour = red\n\
             histogram_scale = standard\n"
        );
    }

    #[test]
    fn comments_empty_lines_and_spaces_are_allowed() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\r\n\r\n   \n  # another comment\n\tcreate_iim\t=   true  \n\n  \
             fallback_encoding=iso-8859-1\n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            settings,
            Settings {
                create_iim: true,
                fallback: Fallback::Latin1,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn unknown_key_gives_one_problem_and_the_other_keys_are_read() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\ncreate_iim = true\ncolour = blue\nfallback_encoding = iso-8859-1\n",
        );
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 3);
        assert!(problems[0].contains("colour"), "{problems:?}");
        assert_eq!(
            settings,
            Settings {
                create_iim: true,
                fallback: Fallback::Latin1,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn bad_create_iim_value_keeps_its_default_and_the_other_key_is_read() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\ncreate_iim = yes\nfallback_encoding = iso-8859-1\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 2);
        assert!(problems[0].contains("yes"), "{problems:?}");
        assert!(!settings.create_iim);
        assert_eq!(settings.fallback, Fallback::Latin1);
    }

    #[test]
    fn bad_fallback_value_keeps_its_default_and_the_other_key_is_read() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\n\ncreate_iim = true\nfallback_encoding = utf-16\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 4);
        assert!(problems[0].contains("utf-16"), "{problems:?}");
        assert!(settings.create_iim);
        assert_eq!(settings.fallback, Fallback::Windows1252);
    }

    #[test]
    fn line_without_equals_gives_one_problem_and_the_other_key_is_read() {
        let (_dir, path) = TempDir::with_file("create_iim true\nfallback_encoding = iso-8859-1\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 1);
        assert!(!settings.create_iim);
        assert_eq!(settings.fallback, Fallback::Latin1);
    }

    #[test]
    fn byte_order_mark_is_not_part_of_the_first_key() {
        let (_dir, path) = TempDir::with_file("\u{feff}create_iim = true\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.create_iim);
    }

    #[test]
    fn file_that_cannot_be_read_gives_defaults_and_one_problem() {
        // A folder where the file should be: it exists but cannot be read as text.
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        std::fs::create_dir_all(&path).unwrap();
        let (settings, problems) = load_settings(&path);
        assert_eq!(settings, Settings::default());
        assert_eq!(problems.len(), 1, "{problems:?}");
    }

    #[test]
    fn save_creates_a_missing_folder() {
        let dir = TempDir::new();
        let path = dir.0.join("RawStride").join("settings.txt");
        assert!(!dir.0.exists());
        save_settings(&path, &Settings::default()).unwrap();
        assert!(path.is_file());
        assert_eq!(load_settings(&path), (Settings::default(), Vec::new()));
    }

    #[test]
    fn save_leaves_no_temporary_file() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        save_settings(&path, &Settings::default()).unwrap();
        save_settings(
            &path,
            &Settings {
                create_iim: true,
                fallback: Fallback::Latin1,
                ..Settings::default()
            },
        )
        .unwrap();
        assert_eq!(file_names(&dir.0), vec!["settings.txt".to_string()]);
    }

    #[test]
    fn edit_options_carry_both_settings() {
        let rawstride = EditOptions {
            writer: SidecarWriter::RawStride,
            ..EditOptions::default()
        };
        assert_eq!(Settings::default().edit_options(), rawstride);
        let settings = Settings {
            create_iim: true,
            fallback: Fallback::Latin1,
            ..Settings::default()
        };
        assert_eq!(
            settings.edit_options(),
            EditOptions {
                settings: WriteSettings { create_iim: true },
                fallback: Fallback::Latin1,
                writer: SidecarWriter::RawStride,
            }
        );
    }

    #[test]
    fn settings_path_is_in_the_rawstride_folder_of_local_app_data() {
        // Read only: the environment is not changed (other tests run at the same time).
        match std::env::var_os("LOCALAPPDATA").filter(|data| !data.is_empty()) {
            Some(data) => assert_eq!(
                settings_path(),
                Some(PathBuf::from(data).join("RawStride").join("settings.txt"))
            ),
            None => assert_eq!(settings_path(), None),
        }
    }

    fn changed_shell() -> ShellSettings {
        ShellSettings {
            theme: Theme::Light,
            window: Some(WindowRect {
                x: -8,
                y: 40,
                width: 1600,
                height: 900,
                scale: 1.25,
            }),
            window_maximized: true,
            fullscreen: true,
            left_column_width: 210,
            right_column_width: 355,
            left_column: ColumnState::Collapsed,
            right_column: ColumnState::Collapsed,
            columns_hidden: true,
            inspector_info: ColumnState::Collapsed,
            inspector_edits: ColumnState::Collapsed,
            inspector_metadata: ColumnState::Collapsed,
            preview_column: ColumnState::Collapsed,
            preview_column_width: 420,
            preview_info: ColumnState::Collapsed,
            preview_zoom: ColumnState::Collapsed,
            filmstrip: false,
            filmstrip_marked: true,
            preview_hidden: true,
            key_action_width: 300,
            editor_content: ColumnState::Collapsed,
            editor_creator_rights: ColumnState::Collapsed,
            editor_time_place: ColumnState::Collapsed,
            editor_assignment: ColumnState::Collapsed,
            editor_rating_label: ColumnState::Collapsed,
            editor_licence: ColumnState::Collapsed,
            library_mode: LibraryMode::Catalog,
            library_catalog: ColumnState::Collapsed,
            library_collections: ColumnState::Collapsed,
            library_folders: ColumnState::Collapsed,
            library_favourites: ColumnState::Collapsed,
            library_recent: ColumnState::Collapsed,
            unfolded_groups: ["3", "12", "18446744073709551615"]
                .into_iter()
                .filter_map(crate::GroupId::parse)
                .collect(),
            library_tasks: ColumnState::Collapsed,
            sort: SortOrder {
                key: SortKey::Capture,
                descending: true,
            },
            preview_histogram: ColumnState::Collapsed,
            inspector_histogram: ColumnState::Collapsed,
            clip_highlights: true,
            clip_shadows: true,
            focus_marking: true,
            focus_point: true,
            show_crop: true,
            preview_clipping: ColumnState::Collapsed,
            inspector_camera_data: ColumnState::Open,
            preview_camera_data: ColumnState::Open,
            inspector_location: ColumnState::Open,
            preview_location: ColumnState::Open,
            compare_above_below: true,
            compare_locked: false,
            import_folder: "{year}/Sports {job}".to_string(),
            import_name: "{invalid}".to_string(),
            import_incremental: false,
            import_template: Some(PathBuf::from(r"C:\Templates\News.xmp")),
            move_to_subfolders: true,
            companion_suffixes: vec!["xmp2".to_string(), "dop".to_string()],
            thumbnail_buttons: false,
            edit_marks: false,
            exports_as_images: true,
            exports_on_thumbnails: false,
            sharpening: Sharpening {
                amount: 150,
                radius_tenths: 13,
                threshold: 7,
            },
            shadows_amount: 35,
            auto_exposure_at_start: false,
            levels: Levels {
                clip_percent: 95,
                shadow_ev: 6,
            },
            focus_threshold: 220,
            mark_colours: MarkColours {
                highlights: MarkColour::Orange,
                shadows: MarkColour::Cyan,
                focus: MarkColour::Magenta,
                focus_point: MarkColour::Yellow,
            },
            histogram_scale: HistogramScale::Ev,
        }
    }

    #[test]
    fn shell_defaults_are_dark_left_column_open_and_right_collapsed() {
        let shell = Settings::default().shell;
        assert_eq!(shell.theme, Theme::Dark);
        assert_eq!(shell.window, None);
        assert!(!shell.window_maximized);
        assert!(!shell.fullscreen);
        assert_eq!(shell.left_column_width, 240);
        assert_eq!(shell.right_column_width, 300);
        assert_eq!(shell.left_column, ColumnState::Open);
        assert_eq!(shell.right_column, ColumnState::Collapsed);
        assert!(!shell.columns_hidden);
        assert_eq!(shell.inspector_info, ColumnState::Open);
        assert_eq!(shell.inspector_metadata, ColumnState::Open);
    }

    #[test]
    fn the_inspector_sections_round_trip_one_at_a_time() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for (info, metadata) in [
            (ColumnState::Collapsed, ColumnState::Open),
            (ColumnState::Open, ColumnState::Collapsed),
        ] {
            let settings = Settings {
                shell: ShellSettings {
                    inspector_info: info,
                    inspector_metadata: metadata,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn a_file_without_the_inspector_keys_gives_both_sections_open_and_no_problem() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\ncreate_iim = false\ntheme = light\nright_column = open\n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.inspector_info, ColumnState::Open);
        assert_eq!(settings.shell.inspector_metadata, ColumnState::Open);
        assert_eq!(settings.shell.right_column, ColumnState::Open);
    }

    #[test]
    fn a_bad_inspector_value_keeps_open_and_names_the_line() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\ninspector_info = collapsed\ninspector_metadata = closed\n",
        );
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 3);
        assert!(problems[0].contains("inspector_metadata"), "{problems:?}");
        assert_eq!(settings.shell.inspector_info, ColumnState::Collapsed);
        assert_eq!(settings.shell.inspector_metadata, ColumnState::Open);
    }

    #[test]
    fn the_inspector_edits_section_defaults_to_open() {
        assert_eq!(ShellSettings::default().inspector_edits, ColumnState::Open);
    }

    #[test]
    fn the_inspector_edits_section_round_trips_both_states() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for (state, value) in [
            (ColumnState::Open, "open"),
            (ColumnState::Collapsed, "collapsed"),
        ] {
            let settings = Settings {
                shell: ShellSettings {
                    inspector_edits: state,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains(&format!("\ninspector_edits = {value}\n")),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn a_file_without_inspector_edits_keeps_it_open_without_a_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\ninspector_info = collapsed\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.inspector_edits, ColumnState::Open);
    }

    #[test]
    fn a_bad_inspector_edits_value_keeps_it_open_and_names_the_line() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\ninspector_info = collapsed\ninspector_edits = closed\n",
        );
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 3);
        assert!(problems[0].contains("inspector_edits"), "{problems:?}");
        assert_eq!(settings.shell.inspector_edits, ColumnState::Open);
    }

    #[test]
    fn every_shell_key_round_trips_through_save_and_load() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for shell in [ShellSettings::default(), changed_shell()] {
            let settings = Settings {
                create_iim: true,
                fallback: Fallback::Latin1,
                shell,
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("window = -8,40,1600,900,1.25\n")
        );
    }

    #[test]
    fn a_file_with_only_the_two_metadata_keys_gives_the_shell_defaults_and_no_problem() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\ncreate_iim = true\nfallback_encoding = iso-8859-1\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell, ShellSettings::default());
        assert!(settings.create_iim);
    }

    #[test]
    fn a_library_mode_round_trips_and_an_older_file_defaults_to_folders() {
        let (_dir, path) = TempDir::with_file("# RawStride\ncatalog = true\n");
        let (mut settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.library_mode, LibraryMode::Folders);
        for mode in [LibraryMode::Catalog, LibraryMode::Folders] {
            settings.shell.library_mode = mode;
            save_settings(&path, &settings).unwrap();
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded.shell.library_mode, mode);
        }
    }

    #[test]
    fn a_bad_value_of_each_shell_key_keeps_its_default_and_names_the_line() {
        let bad = [
            ("theme", "blue"),
            ("window", "1,2,3,4"),
            ("window", "1,2,3,4,0"),
            ("window", "1,2,-3,4,1"),
            ("window", "a,2,3,4,1"),
            ("window_maximized", "yes"),
            ("fullscreen", "1"),
            ("left_column_width", "-5"),
            ("right_column_width", "wide"),
            ("key_action_width", "wide"),
            ("key_action_width", "-5"),
            ("left_column", "hidden"),
            ("right_column", ""),
            ("columns_hidden", "no"),
            ("inspector_info", "shut"),
            ("inspector_metadata", "true"),
            ("library_mode", "other"),
        ];
        for (key, value) in bad {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncreate_iim = true\n{key} = {value}\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains(key), "{problems:?}");
            assert_eq!(settings.shell, ShellSettings::default(), "{key} = {value}");
            assert!(settings.create_iim, "{key} = {value}");
        }
    }

    #[test]
    fn the_preview_keys_default_to_an_open_column_and_a_shown_filmstrip_of_all() {
        let shell = ShellSettings::default();
        assert_eq!(shell.preview_column, ColumnState::Open);
        assert_eq!(shell.preview_column_width, 300);
        assert_eq!(shell.preview_info, ColumnState::Open);
        assert_eq!(shell.preview_zoom, ColumnState::Open);
        assert!(shell.filmstrip);
        assert!(!shell.filmstrip_marked);
        assert!(!shell.preview_hidden);
        // The main window's right column still starts collapsed; the two are apart.
        assert_eq!(shell.right_column, ColumnState::Collapsed);
    }

    #[test]
    fn the_preview_keys_round_trip_one_at_a_time() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let base = ShellSettings::default();
        for shell in [
            ShellSettings {
                preview_column: ColumnState::Collapsed,
                ..base.clone()
            },
            ShellSettings {
                preview_column_width: 512,
                ..base.clone()
            },
            ShellSettings {
                preview_info: ColumnState::Collapsed,
                ..base.clone()
            },
            ShellSettings {
                preview_zoom: ColumnState::Collapsed,
                ..base.clone()
            },
            ShellSettings {
                filmstrip: false,
                ..base.clone()
            },
            ShellSettings {
                filmstrip_marked: true,
                ..base.clone()
            },
            ShellSettings {
                preview_hidden: true,
                ..base.clone()
            },
        ] {
            let settings = Settings {
                shell,
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("preview_hidden = true\n"), "{text}");
        assert!(text.contains("filmstrip = shown\n"), "{text}");
        assert!(text.contains("filmstrip_marked = all\n"), "{text}");
    }

    #[test]
    fn the_preview_keys_are_read_from_their_file_values() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\npreview_column = collapsed\npreview_column_width = 260\n\
             preview_info = collapsed\npreview_zoom = collapsed\nfilmstrip = hidden\n\
             filmstrip_marked = marked\npreview_hidden = true\n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        let shell = settings.shell;
        assert_eq!(shell.preview_column, ColumnState::Collapsed);
        assert_eq!(shell.preview_column_width, 260);
        assert_eq!(shell.preview_info, ColumnState::Collapsed);
        assert_eq!(shell.preview_zoom, ColumnState::Collapsed);
        assert!(!shell.filmstrip);
        assert!(shell.filmstrip_marked);
        assert!(shell.preview_hidden);
    }

    /// The Action column's width on the page Keyboard Shortcuts (ADR 0017 U8-Q15, T286): read
    /// from its line; 220 without one.
    #[test]
    fn the_key_action_width_is_read_and_is_220_without_a_line() {
        let (_dir, path) = TempDir::with_file("# RawStride\nkey_action_width = 300\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.key_action_width, 300);

        let (_dir, path) = TempDir::with_file("# RawStride\ncreate_iim = true\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.key_action_width, 220);
    }

    #[test]
    fn a_file_without_the_preview_keys_gives_their_defaults_and_no_problem() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\ncreate_iim = true\ntheme = light\nright_column = open\n\
             inspector_info = collapsed\n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        let defaults = ShellSettings::default();
        let shell = settings.shell;
        assert_eq!(shell.preview_column, defaults.preview_column);
        assert_eq!(shell.preview_column_width, defaults.preview_column_width);
        assert_eq!(shell.preview_info, defaults.preview_info);
        assert_eq!(shell.preview_zoom, defaults.preview_zoom);
        assert_eq!(shell.filmstrip, defaults.filmstrip);
        assert_eq!(shell.filmstrip_marked, defaults.filmstrip_marked);
        assert_eq!(shell.preview_hidden, defaults.preview_hidden);
    }

    #[test]
    fn a_bad_value_of_each_preview_key_keeps_its_default_and_names_the_line() {
        let bad = [
            ("preview_column", "hidden"),
            ("preview_column_width", "wide"),
            ("preview_column_width", "-1"),
            ("preview_info", "shut"),
            ("preview_zoom", "true"),
            ("filmstrip", "open"),
            ("filmstrip", "true"),
            ("filmstrip_marked", "some"),
            ("preview_hidden", "yes"),
        ];
        for (key, value) in bad {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncreate_iim = true\n{key} = {value}\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains(key), "{problems:?}");
            assert_eq!(settings.shell, ShellSettings::default(), "{key} = {value}");
            assert!(settings.create_iim, "{key} = {value}");
        }
    }

    // --- the metadata window's sections (T123, U10-Q6) ---

    #[test]
    fn the_editor_sections_are_open_by_default() {
        let shell = ShellSettings::default();
        for section in EditorSection::ALL {
            assert_eq!(
                shell.editor_section(section),
                ColumnState::Open,
                "{section:?}"
            );
        }
    }

    #[test]
    fn each_editor_section_toggles_alone_and_round_trips_through_its_key() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let keys = [
            (EditorSection::Content, "editor_content"),
            (EditorSection::CreatorRights, "editor_creator_rights"),
            (EditorSection::TimePlace, "editor_time_place"),
            (EditorSection::Assignment, "editor_assignment"),
            (EditorSection::Licence, "editor_licence"),
            (EditorSection::RatingLabel, "editor_rating_label"),
        ];
        for (section, key) in keys {
            let mut shell = ShellSettings::default();
            shell.toggle_editor_section(section);
            for other in EditorSection::ALL {
                let expected = if other == section {
                    ColumnState::Collapsed
                } else {
                    ColumnState::Open
                };
                assert_eq!(
                    shell.editor_section(other),
                    expected,
                    "{section:?}/{other:?}"
                );
            }
            let settings = Settings {
                shell: shell.clone(),
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains(&format!("{key} = collapsed\n")), "{text}");
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
            // Toggled again: open.
            shell.toggle_editor_section(section);
            assert_eq!(shell.editor_section(section), ColumnState::Open);
        }
    }

    #[test]
    fn the_editor_section_keys_are_read_and_a_missing_key_is_open() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\neditor_content = collapsed\neditor_time_place = collapsed\n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        let shell = settings.shell;
        assert_eq!(shell.editor_content, ColumnState::Collapsed);
        assert_eq!(shell.editor_creator_rights, ColumnState::Open);
        assert_eq!(shell.editor_time_place, ColumnState::Collapsed);
        assert_eq!(shell.editor_assignment, ColumnState::Open);
        assert_eq!(shell.editor_rating_label, ColumnState::Open);
        assert_eq!(shell.editor_licence, ColumnState::Open);
    }

    /// The Licence (PLUS) section's key (T128, U10d): read, written, and open when missing.
    #[test]
    fn the_licence_section_key_is_read_and_written_and_a_missing_key_is_open() {
        let (_dir, path) = TempDir::with_file("# RawStride\neditor_licence = collapsed\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            settings.shell.editor_section(EditorSection::Licence),
            ColumnState::Collapsed
        );
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("editor_licence = collapsed\n"), "{text}");
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded, settings);

        // A file from before T128, without the key: open.
        let (_dir, path) = TempDir::with_file("# RawStride\neditor_assignment = collapsed\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            settings.shell.editor_section(EditorSection::Licence),
            ColumnState::Open
        );
    }

    #[test]
    fn the_rating_and_label_section_key_is_read_and_written() {
        let (_dir, path) = TempDir::with_file("# RawStride\neditor_rating_label = collapsed\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            settings.shell.editor_section(EditorSection::RatingLabel),
            ColumnState::Collapsed
        );
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("editor_rating_label = collapsed\n"), "{text}");
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded, settings);
    }

    #[test]
    fn a_bad_value_of_each_editor_section_key_keeps_open_and_names_the_line() {
        for key in [
            "editor_content",
            "editor_creator_rights",
            "editor_time_place",
            "editor_assignment",
            "editor_rating_label",
            "editor_licence",
        ] {
            let (_dir, path) =
                TempDir::with_file(&format!("# RawStride\ncreate_iim = true\n{key} = closed\n"));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains(key), "{problems:?}");
            assert_eq!(settings.shell, ShellSettings::default(), "{key}");
        }
    }

    // --- The library (T135, U4-Q3, U4-Q4, U4-Q7) ---

    /// A full path that need not exist.
    fn full(name: &str) -> PathBuf {
        std::env::temp_dir().join("rawstride-library").join(name)
    }

    #[test]
    fn the_library_sections_are_open_by_default_and_round_trip_one_at_a_time() {
        let shell = ShellSettings::default();
        assert_eq!(shell.library_catalog, ColumnState::Open);
        assert_eq!(shell.library_folders, ColumnState::Open);
        assert_eq!(shell.library_favourites, ColumnState::Open);
        assert_eq!(shell.library_recent, ColumnState::Open);
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for (key, shell) in [
            (
                "library_catalog",
                ShellSettings {
                    library_catalog: ColumnState::Collapsed,
                    ..ShellSettings::default()
                },
            ),
            (
                "library_folders",
                ShellSettings {
                    library_folders: ColumnState::Collapsed,
                    ..ShellSettings::default()
                },
            ),
            (
                "library_favourites",
                ShellSettings {
                    library_favourites: ColumnState::Collapsed,
                    ..ShellSettings::default()
                },
            ),
            (
                "library_recent",
                ShellSettings {
                    library_recent: ColumnState::Collapsed,
                    ..ShellSettings::default()
                },
            ),
        ] {
            let settings = Settings {
                shell,
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains(&format!("{key} = collapsed\n")), "{text}");
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings, "{key}");
        }
    }

    #[test]
    fn a_bad_value_of_each_library_section_key_keeps_open_and_names_the_line() {
        for key in [
            "library_catalog",
            "library_folders",
            "library_favourites",
            "library_recent",
        ] {
            let (_dir, path) =
                TempDir::with_file(&format!("# RawStride\ncreate_iim = true\n{key} = closed\n"));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains(key), "{problems:?}");
            assert_eq!(settings.shell, ShellSettings::default(), "{key}");
        }
    }

    #[test]
    fn the_unfolded_groups_are_one_line_and_a_bad_identity_is_skipped() {
        let group = |id| crate::GroupId::parse(id).unwrap();
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let mut settings = Settings::default();
        for (ids, line) in [
            (vec![], None),
            (vec!["12", "3"], Some("unfolded_collection_groups = 3, 12")),
        ] {
            settings.shell.unfolded_groups = ids.into_iter().map(group).collect();
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            let mut lines = text.lines();
            let found = lines.find(|line| line.starts_with("unfolded_collection_groups"));
            assert_eq!(found, line);
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }

        let (_dir, path) = TempDir::with_file(
            "# RawStride\ncreate_iim = true\n\
             unfolded_collection_groups = 7, 0, Birds, 07, -1, 2\n",
        );
        let (loaded, problems) = load_settings(&path);
        assert_eq!(
            loaded.shell.unfolded_groups,
            [group("2"), group("7")].into()
        );
        assert!(loaded.create_iim);
        assert_eq!(problems.len(), 4, "{problems:?}");
        for (problem, bad) in problems.iter().zip(["0", "Birds", "07", "-1"]) {
            assert!(problem.contains("line 3") && problem.contains(&format!("\"{bad}\"")));
        }
    }

    #[test]
    fn the_collections_section_is_open_by_default_and_its_state_is_saved_and_loaded() {
        assert_eq!(
            ShellSettings::default().library_collections,
            ColumnState::Open
        );
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let settings = Settings {
            shell: ShellSettings {
                library_collections: ColumnState::Collapsed,
                ..ShellSettings::default()
            },
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("library_collections = collapsed\n"), "{text}");
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded, settings);

        let (_dir, path) =
            TempDir::with_file("# RawStride\ncreate_iim = true\nlibrary_collections = closed\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 3);
        assert!(problems[0].contains("library_collections"), "{problems:?}");
        assert_eq!(settings.shell, ShellSettings::default());
    }

    #[test]
    fn the_tasks_section_is_open_by_default_and_its_state_is_saved_and_loaded() {
        assert_eq!(ShellSettings::default().library_tasks, ColumnState::Open);
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let settings = Settings {
            shell: ShellSettings {
                library_tasks: ColumnState::Collapsed,
                ..ShellSettings::default()
            },
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("library_tasks = collapsed\n"), "{text}");
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded, settings);
    }

    #[test]
    fn an_unknown_value_of_the_tasks_section_is_warned_and_ignored() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\ncreate_iim = true\nlibrary_tasks = hidden\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 3);
        assert!(problems[0].contains("library_tasks"), "{problems:?}");
        assert_eq!(settings.shell.library_tasks, ColumnState::Open);
        assert_eq!(settings.shell, ShellSettings::default());
    }

    #[test]
    fn favourites_and_recent_folders_are_saved_and_loaded_in_their_order() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let library = SavedLibrary {
            favourites: vec![full("Zebra"), full("alpha"), full("Mitt arkiv 2026")],
            recent: vec![full("Last"), full("Zebra"), full("First")],
        };
        let settings = Settings {
            create_iim: true,
            ..Settings::default()
        };
        save_settings_with_library(&path, &settings, &library).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let expected_lines = format!(
            "favourite = {}\nfavourite = {}\nfavourite = {}\nrecent = {}\nrecent = {}\n\
             recent = {}\n",
            full("Zebra").display(),
            full("alpha").display(),
            full("Mitt arkiv 2026").display(),
            full("Last").display(),
            full("Zebra").display(),
            full("First").display()
        );
        assert!(text.ends_with(&expected_lines), "{text}");
        let (loaded, loaded_library, problems) = load_settings_and_library(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded, settings);
        assert_eq!(loaded_library, library);
        // `load_settings` reads the same file and leaves the lists out.
        let (only_settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(only_settings, settings);
    }

    #[test]
    fn a_file_without_library_lines_gives_empty_lists_and_save_settings_writes_none() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        save_settings(&path, &Settings::default()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            !text
                .lines()
                .any(|line| line.starts_with("favourite =") || line.starts_with("recent =")),
            "{text}"
        );
        let (_, library, problems) = load_settings_and_library(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(library, SavedLibrary::default());
    }

    #[test]
    fn an_unreadable_favourite_or_recent_line_is_skipped_with_a_problem_naming_the_line() {
        let good = full("Good");
        let (_dir, path) = TempDir::with_file(&format!(
            "# RawStride\nfavourite = {}\nfavourite = relative\\folder\nfavourite =\n\
             recent = not full\nrecent = {}\n",
            good.display(),
            good.display()
        ));
        let (settings, library, problems) = load_settings_and_library(&path);
        assert_eq!(problems.len(), 3, "{problems:?}");
        for (problem, line) in problems.iter().zip([3, 4, 5]) {
            assert!(problem.contains(&format!("line {line}:")), "{problem}");
            assert!(problem.contains("line ignored"), "{problem}");
        }
        assert!(problems[0].contains("favourite"), "{problems:?}");
        assert!(problems[2].contains("recent"), "{problems:?}");
        assert_eq!(library.favourites, vec![good.clone()]);
        assert_eq!(library.recent, vec![good]);
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn a_path_that_could_not_be_read_back_is_left_out_when_saving() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let kept = full("Kept");
        let library = SavedLibrary {
            favourites: vec![
                full("line\nbreak"),
                kept.clone(),
                PathBuf::from("relative"),
                // A space inside a name is kept; only one at the end of the line would be lost.
                full("with space inside"),
            ],
            recent: vec![full("trailing space ")],
        };
        save_settings_with_library(&path, &Settings::default(), &library).unwrap();
        let (_, loaded, problems) = load_settings_and_library(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded.favourites, vec![kept, full("with space inside")]);
        assert!(loaded.recent.is_empty(), "{:?}", loaded.recent);
    }

    #[test]
    fn the_sort_order_is_file_name_ascending_by_default_and_round_trips_for_every_key() {
        assert_eq!(
            Settings::default().shell.sort,
            SortOrder {
                key: SortKey::Name,
                descending: false
            }
        );
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for (key, value) in SORT_KEYS
            .into_iter()
            .zip(["name", "capture", "modified", "type", "rating"])
        {
            for descending in [false, true] {
                let settings = Settings {
                    shell: ShellSettings {
                        sort: SortOrder { key, descending },
                        ..ShellSettings::default()
                    },
                    ..Settings::default()
                };
                save_settings(&path, &settings).unwrap();
                let text = std::fs::read_to_string(&path).unwrap();
                assert!(text.contains(&format!("\nsort = {value}\n")), "{text}");
                assert!(
                    text.contains(&format!("\nsort_descending = {descending}\n")),
                    "{text}"
                );
                let (loaded, problems) = load_settings(&path);
                assert!(problems.is_empty(), "{problems:?}");
                assert_eq!(loaded, settings);
            }
        }
    }

    #[test]
    fn the_sort_keys_are_read_and_a_file_without_them_gives_the_default() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\nsort = rating\nsort_descending = true\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            settings.shell.sort,
            SortOrder {
                key: SortKey::Rating,
                descending: true
            }
        );
        let (_dir, path) = TempDir::with_file("# RawStride\ntheme = light\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.sort, SortOrder::default());
    }

    #[test]
    fn an_unknown_sort_value_is_warned_about_and_ignored() {
        let (_dir, path) = TempDir::with_file("# RawStride\nsort = date\nsort_descending = true\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 2);
        assert!(problems[0].contains("\"date\" for sort"), "{problems:?}");
        assert_eq!(settings.shell.sort.key, SortKey::Name);
        assert!(settings.shell.sort.descending);

        let (_dir, path) = TempDir::with_file("# RawStride\nsort = type\nsort_descending = yes\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 3);
        assert!(problems[0].contains("sort_descending"), "{problems:?}");
        assert_eq!(
            settings.shell.sort,
            SortOrder {
                key: SortKey::Type,
                descending: false
            }
        );
    }

    // ---------- the Histogram sections (ADR 0017 §2.6, U7-Q7, T142) ----------

    #[test]
    fn the_histogram_sections_default_to_open() {
        let shell = ShellSettings::default();
        assert_eq!(shell.preview_histogram, ColumnState::Open);
        assert_eq!(shell.inspector_histogram, ColumnState::Open);
    }

    #[test]
    fn the_histogram_sections_round_trip_one_at_a_time() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let base = ShellSettings::default();
        for (shell, preview, inspector) in [
            (
                ShellSettings {
                    preview_histogram: ColumnState::Collapsed,
                    ..base.clone()
                },
                "collapsed",
                "open",
            ),
            (
                ShellSettings {
                    inspector_histogram: ColumnState::Collapsed,
                    ..base.clone()
                },
                "open",
                "collapsed",
            ),
            (base, "open", "open"),
        ] {
            let settings = Settings {
                shell,
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains(&format!("\npreview_histogram = {preview}\n")),
                "{text}"
            );
            assert!(
                text.contains(&format!("\ninspector_histogram = {inspector}\n")),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn the_histogram_sections_are_read_from_their_file_values() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\npreview_histogram = collapsed\ninspector_histogram = collapsed\n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.preview_histogram, ColumnState::Collapsed);
        assert_eq!(settings.shell.inspector_histogram, ColumnState::Collapsed);
        // only the two sections changed
        assert_eq!(
            ShellSettings {
                preview_histogram: ColumnState::Open,
                inspector_histogram: ColumnState::Open,
                ..settings.shell
            },
            ShellSettings::default()
        );
    }

    #[test]
    fn a_file_without_the_histogram_sections_gives_their_defaults_and_no_problem() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\ncreate_iim = true\npreview_info = collapsed\ninspector_info = collapsed\n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.preview_histogram, ColumnState::Open);
        assert_eq!(settings.shell.inspector_histogram, ColumnState::Open);
    }

    #[test]
    fn a_bad_value_of_a_histogram_section_keeps_its_default_and_names_the_line() {
        for (key, value) in [
            ("preview_histogram", "hidden"),
            ("preview_histogram", "true"),
            ("inspector_histogram", "shut"),
            ("inspector_histogram", ""),
        ] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncreate_iim = true\n{key} = {value}\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains(key), "{problems:?}");
            assert_eq!(settings.shell, ShellSettings::default(), "{key} = {value}");
            assert!(settings.create_iim, "{key} = {value}");
        }
    }

    // ---------- the clipping overlays and the Clipping section (ADR 0017 §2.6, U7b, T148) ----------

    #[test]
    fn the_clipping_overlays_default_to_off_and_the_clipping_section_to_open() {
        let shell = ShellSettings::default();
        assert!(!shell.clip_highlights);
        assert!(!shell.clip_shadows);
        assert_eq!(shell.preview_clipping, ColumnState::Open);
    }

    #[test]
    fn the_clipping_keys_round_trip_one_at_a_time() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let base = ShellSettings::default();
        for (shell, highlights, shadows, section) in [
            (
                ShellSettings {
                    clip_highlights: true,
                    ..base.clone()
                },
                "true",
                "false",
                "open",
            ),
            (
                ShellSettings {
                    clip_shadows: true,
                    ..base.clone()
                },
                "false",
                "true",
                "open",
            ),
            (
                ShellSettings {
                    preview_clipping: ColumnState::Collapsed,
                    ..base.clone()
                },
                "false",
                "false",
                "collapsed",
            ),
            (base, "false", "false", "open"),
        ] {
            let settings = Settings {
                shell,
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains(&format!("\nclip_highlights = {highlights}\n")),
                "{text}"
            );
            assert!(
                text.contains(&format!("\nclip_shadows = {shadows}\n")),
                "{text}"
            );
            assert!(
                text.contains(&format!("\npreview_clipping = {section}\n")),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn the_clipping_keys_are_read_from_their_file_values() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\nclip_highlights = true\nclip_shadows = true\n\
             preview_clipping = collapsed\n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.shell.clip_highlights);
        assert!(settings.shell.clip_shadows);
        assert_eq!(settings.shell.preview_clipping, ColumnState::Collapsed);
        // only the three changed
        assert_eq!(
            ShellSettings {
                clip_highlights: false,
                clip_shadows: false,
                preview_clipping: ColumnState::Open,
                ..settings.shell
            },
            ShellSettings::default()
        );
    }

    #[test]
    fn a_file_without_the_clipping_keys_gives_their_defaults_and_no_problem() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\ncreate_iim = true\npreview_histogram = collapsed\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!settings.shell.clip_highlights);
        assert!(!settings.shell.clip_shadows);
        assert_eq!(settings.shell.preview_clipping, ColumnState::Open);
    }

    #[test]
    fn a_bad_value_of_a_clipping_key_keeps_its_default_and_names_the_line() {
        for (key, value) in [
            ("clip_highlights", "on"),
            ("clip_highlights", "open"),
            ("clip_shadows", "1"),
            ("clip_shadows", ""),
            ("preview_clipping", "true"),
            ("preview_clipping", "hidden"),
        ] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncreate_iim = true\n{key} = {value}\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains(key), "{problems:?}");
            assert_eq!(settings.shell, ShellSettings::default(), "{key} = {value}");
            assert!(settings.create_iim, "{key} = {value}");
        }
    }

    #[test]
    fn camera_data_sections_default_to_collapsed_when_missing_from_the_file() {
        let (_dir, path) = TempDir::with_file("# RawStride\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.inspector_camera_data, ColumnState::Collapsed);
        assert_eq!(settings.shell.preview_camera_data, ColumnState::Collapsed);
    }

    #[test]
    fn camera_data_sections_round_trip_independently() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for (inspector, inspector_text, preview, preview_text) in [
            (
                ColumnState::Open,
                "open",
                ColumnState::Collapsed,
                "collapsed",
            ),
            (
                ColumnState::Collapsed,
                "collapsed",
                ColumnState::Open,
                "open",
            ),
        ] {
            let settings = Settings {
                shell: ShellSettings {
                    inspector_camera_data: inspector,
                    preview_camera_data: preview,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains(&format!(
                    "\npreview_clipping = open\ninspector_camera_data = {inspector_text}\npreview_camera_data = {preview_text}\n"
                )),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn bad_camera_data_section_values_keep_the_default_and_name_the_line() {
        for key in ["inspector_camera_data", "preview_camera_data"] {
            let (_dir, path) = TempDir::with_file(&format!("# RawStride\n{key} = hidden\n"));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 2);
            assert!(problems[0].contains(key), "{problems:?}");
            assert!(problems[0].contains("open or collapsed"), "{problems:?}");
            assert_eq!(settings.shell.inspector_camera_data, ColumnState::Collapsed);
            assert_eq!(settings.shell.preview_camera_data, ColumnState::Collapsed);
        }
    }

    // ---------- the inspector's Location section (ADR 0028 L4-Q1, T583) ----------

    #[test]
    fn preview_location_defaults_to_collapsed_without_a_line() {
        let (_dir, path) = TempDir::with_file("# RawStride\ninspector_location = open\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.preview_location, ColumnState::Collapsed);
    }

    #[test]
    fn preview_and_inspector_location_round_trip_independently() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for (preview, text) in [
            (ColumnState::Open, "open"),
            (ColumnState::Collapsed, "collapsed"),
        ] {
            let settings = Settings {
                shell: ShellSettings {
                    preview_location: preview,
                    inspector_location: preview.toggled(),
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let saved = std::fs::read_to_string(&path).unwrap();
            assert!(saved.contains(&format!("\npreview_location = {text}\n")));
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn the_location_section_defaults_to_collapsed_when_missing_from_the_file() {
        assert_eq!(
            ShellSettings::default().inspector_location,
            ColumnState::Collapsed
        );
        let (_dir, path) = TempDir::with_file("# RawStride\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.inspector_location, ColumnState::Collapsed);
    }

    #[test]
    fn the_location_section_round_trips_both_states() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for (state, text) in [
            (ColumnState::Open, "open"),
            (ColumnState::Collapsed, "collapsed"),
        ] {
            let settings = Settings {
                shell: ShellSettings {
                    inspector_location: state,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let saved = std::fs::read_to_string(&path).unwrap();
            assert!(
                saved.contains(&format!("\ninspector_location = {text}\n")),
                "{saved}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn a_bad_location_section_value_keeps_the_default_and_names_the_line() {
        let (_dir, path) = TempDir::with_file("# RawStride\ninspector_location = hidden\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 2);
        assert!(problems[0].contains("inspector_location"), "{problems:?}");
        assert!(problems[0].contains("open or collapsed"), "{problems:?}");
        assert_eq!(settings.shell.inspector_location, ColumnState::Collapsed);
    }

    // ---------- the focus marking (ADR 0017 §2.6, U9-Q1, T168) ----------

    #[test]
    fn the_focus_marking_defaults_to_off() {
        assert!(!ShellSettings::default().focus_marking);
    }

    #[test]
    fn show_crop_defaults_to_off_and_round_trips() {
        assert!(!ShellSettings::default().show_crop);
        for show_crop in [true, false] {
            let (_dir, path) = TempDir::with_file("# RawStride\nfocus_point = true\n");
            let (mut settings, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert!(!settings.shell.show_crop);
            assert!(settings.shell.focus_point);
            settings.shell.show_crop = show_crop;
            save_settings(&path, &settings).unwrap();
            let written = std::fs::read_to_string(&path).unwrap();
            assert!(written.contains(&format!("\nshow_crop = {show_crop}\n")));
            let (read, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(read.shell, settings.shell);
        }
    }

    #[test]
    fn the_focus_point_defaults_to_off_with_red_colour() {
        let defaults = ShellSettings::default();
        assert!(!defaults.focus_point);
        assert_eq!(defaults.mark_colours.focus_point, MarkColour::Red);
    }

    #[test]
    fn the_focus_point_is_written_after_focus_marking_and_read_back() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for focus_point in [false, true] {
            let settings = Settings {
                shell: ShellSettings {
                    focus_marking: true,
                    focus_point,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains(&format!(
                    "\nfocus_marking = true\nfocus_point = {focus_point}\n"
                )),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded.shell, settings.shell);
        }
    }

    #[test]
    fn a_file_without_the_focus_point_keeps_its_defaults_without_problems() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\nfocus_marking = true\nfocus_colour = blue\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!settings.shell.focus_point);
        assert_eq!(settings.shell.mark_colours.focus_point, MarkColour::Red);
    }

    #[test]
    fn a_bad_value_of_the_focus_point_keeps_off_and_names_the_line() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\nfocus_marking = true\nfocus_point = on\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 3);
        assert!(problems[0].contains("focus_point"), "{problems:?}");
        assert!(!settings.shell.focus_point);
        assert!(settings.shell.focus_marking);
    }

    #[test]
    fn the_focus_marking_is_written_and_read() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for on in [true, false] {
            let settings = Settings {
                shell: ShellSettings {
                    focus_marking: on,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains(&format!("\nfocus_marking = {on}\n")),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
        // read from the file's value; nothing else changes
        let (_dir, path) = TempDir::with_file("# RawStride\nfocus_marking = true\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            settings.shell,
            ShellSettings {
                focus_marking: true,
                ..ShellSettings::default()
            }
        );
    }

    #[test]
    fn a_file_without_the_focus_marking_gives_off_and_no_problem() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\ncreate_iim = true\nclip_highlights = true\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!settings.shell.focus_marking);
    }

    #[test]
    fn a_bad_value_of_the_focus_marking_keeps_off_and_names_the_line() {
        for value in ["on", "open", "1", ""] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncreate_iim = true\nfocus_marking = {value}\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains("focus_marking"), "{problems:?}");
            assert_eq!(settings.shell, ShellSettings::default(), "{value}");
            assert!(settings.create_iim, "{value}");
        }
    }

    // ---------- the buttons on a thumbnail (ADR 0017 §2.8, U15-Q7, T245) ----------

    #[test]
    fn the_thumbnail_buttons_default_to_on() {
        assert!(ShellSettings::default().thumbnail_buttons);
    }

    #[test]
    fn the_thumbnail_buttons_are_written_and_read() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for on in [true, false] {
            let settings = Settings {
                shell: ShellSettings {
                    thumbnail_buttons: on,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.ends_with(&format!(
                    "\nthumbnail_buttons = {on}\n\
                     edit_marks = true\n\
                     exports_as_images = false\n\
                     exports_on_thumbnails = true\n\
                     sharpen_amount = 80\nsharpen_radius = 0.8\nsharpen_threshold = 2\n\
                     shadows_amount = 50\nauto_exposure_at_start = true\n\
                     clip_level = 100\ndeep_shadow_ev = 8\nfocus_threshold = 160\n\
                     highlight_colour = red\nshadow_colour = blue\nfocus_colour = green\nfocus_point_colour = red\n\
                     histogram_scale = standard\n"
                )),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
        // read from the file's value; nothing else changes
        let (_dir, path) = TempDir::with_file("# RawStride\nthumbnail_buttons = false\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            settings.shell,
            ShellSettings {
                thumbnail_buttons: false,
                ..ShellSettings::default()
            }
        );
    }

    #[test]
    fn a_file_without_the_thumbnail_buttons_gives_on_and_no_problem() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\ncreate_iim = true\nfocus_marking = true\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.shell.thumbnail_buttons);
    }

    #[test]
    fn a_bad_value_of_the_thumbnail_buttons_keeps_on_and_names_the_line() {
        for value in ["on", "off", "shown", "0", ""] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncreate_iim = true\nthumbnail_buttons = {value}\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains("thumbnail_buttons"), "{problems:?}");
            assert!(settings.shell.thumbnail_buttons, "{value}");
            assert_eq!(settings.shell, ShellSettings::default(), "{value}");
            assert!(settings.create_iim, "{value}");
        }
    }

    #[test]
    fn exports_on_thumbnails_defaults_to_on() {
        assert!(ShellSettings::default().exports_on_thumbnails);
    }

    #[test]
    fn exports_on_thumbnails_is_written_after_exports_as_images_and_read() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for on in [true, false] {
            let settings = Settings {
                shell: ShellSettings {
                    exports_on_thumbnails: on,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains(&format!(
                "\nexports_as_images = false\nexports_on_thumbnails = {on}\n"
            )));
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn a_file_without_exports_on_thumbnails_gives_on_and_no_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\nedit_marks = false\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.shell.exports_on_thumbnails);
        assert!(!settings.shell.edit_marks);
    }

    #[test]
    fn a_bad_value_of_exports_on_thumbnails_keeps_on_and_names_the_line() {
        for value in ["on", "off", "shown", "0", ""] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncreate_iim = true\nexports_on_thumbnails = {value}\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(
                problems[0].contains("exports_on_thumbnails"),
                "{problems:?}"
            );
            assert_eq!(settings.shell, ShellSettings::default(), "{value}");
            assert!(settings.create_iim, "{value}");
        }
    }

    #[test]
    fn exports_as_images_defaults_to_off() {
        assert!(!ShellSettings::default().exports_as_images);
    }

    #[test]
    fn exports_as_images_is_written_after_edit_marks_and_read() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for on in [true, false] {
            let settings = Settings {
                shell: ShellSettings {
                    exports_as_images: on,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains(&format!("\nedit_marks = true\nexports_as_images = {on}\n")));
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn a_file_without_exports_as_images_gives_off_and_no_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\nedit_marks = false\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!settings.shell.exports_as_images);
        assert!(!settings.shell.edit_marks);
    }

    #[test]
    fn a_bad_value_of_exports_as_images_keeps_off_and_names_the_line() {
        for value in ["on", "off", "shown", "0", ""] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncreate_iim = true\nexports_as_images = {value}\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains("exports_as_images"), "{problems:?}");
            assert_eq!(settings.shell, ShellSettings::default(), "{value}");
            assert!(settings.create_iim, "{value}");
        }
    }

    #[test]
    fn edit_marks_default_to_on() {
        assert!(ShellSettings::default().edit_marks);
    }

    #[test]
    fn edit_marks_are_written_after_thumbnail_buttons_and_read() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for on in [true, false] {
            let settings = Settings {
                shell: ShellSettings {
                    edit_marks: on,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains(&format!("\nthumbnail_buttons = true\nedit_marks = {on}\n")));
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn a_file_without_edit_marks_gives_on_and_no_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\nthumbnail_buttons = false\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.shell.edit_marks);
    }

    #[test]
    fn a_bad_value_of_edit_marks_keeps_on_and_names_the_line() {
        for value in ["on", "off", "shown", "0", ""] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncreate_iim = true\nedit_marks = {value}\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains("edit_marks"), "{problems:?}");
            assert_eq!(settings.shell, ShellSettings::default(), "{value}");
            assert!(settings.create_iim, "{value}");
        }
    }

    // ---------- the sharpening's values (ADR 0027 §3.3, W3-Q7, T317) ----------

    #[test]
    fn the_default_file_holds_the_sharpening_lines() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        save_settings(&path, &Settings::default()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\nsharpen_amount = 80\n"), "{text}");
        assert!(text.contains("\nsharpen_radius = 0.8\n"), "{text}");
        assert!(text.contains("\nsharpen_threshold = 2\n"), "{text}");
        assert_eq!(ShellSettings::default().sharpening, Sharpening::DEFAULT);
    }

    #[test]
    fn a_changed_sharpening_is_written_and_read_back() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let sharpening = Sharpening {
            amount: 150,
            radius_tenths: 13,
            threshold: 7,
        };
        let settings = Settings {
            shell: ShellSettings {
                sharpening,
                ..ShellSettings::default()
            },
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("\nsharpen_amount = 150\nsharpen_radius = 1.3\nsharpen_threshold = 7\n"),
            "{text}"
        );
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded.shell.sharpening, sharpening);
        assert_eq!(loaded, settings);
    }

    #[test]
    fn a_bad_sharpening_value_keeps_its_default_and_gives_one_problem() {
        for (line, expected) in [
            ("sharpen_amount = 5", "a whole number from 10 to 300"),
            ("sharpen_amount = 301", "a whole number from 10 to 300"),
            ("sharpen_amount = sixty", "a whole number from 10 to 300"),
            ("sharpen_radius = 0.2", "a number from 0.3 to 2.0"),
            ("sharpen_radius = 2.1", "a number from 0.3 to 2.0"),
            ("sharpen_radius = wide", "a number from 0.3 to 2.0"),
            ("sharpen_radius = inf", "a number from 0.3 to 2.0"),
            ("sharpen_radius = NaN", "a number from 0.3 to 2.0"),
            ("sharpen_threshold = 21", "a whole number from 0 to 20"),
            ("sharpen_threshold = -1", "a whole number from 0 to 20"),
        ] {
            let (_dir, path) =
                TempDir::with_file(&format!("# RawStride\ncreate_iim = true\n{line}\n"));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains(expected), "{line}: {problems:?}");
            assert_eq!(settings.shell.sharpening, Sharpening::DEFAULT, "{line}");
            assert!(settings.create_iim, "{line}");
        }
    }

    #[test]
    fn a_bad_sharpening_value_keeps_only_its_own_default() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\nsharpen_amount = 150\nsharpen_radius = 9\nsharpen_threshold = 7\n",
        );
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 3);
        assert_eq!(
            settings.shell.sharpening,
            Sharpening {
                amount: 150,
                radius_tenths: Sharpening::DEFAULT.radius_tenths,
                threshold: 7,
            }
        );
    }

    #[test]
    fn a_file_without_the_sharpening_lines_gives_the_defaults_and_no_problem() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\ncreate_iim = true\nthumbnail_buttons = false\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.sharpening, Sharpening::DEFAULT);
    }

    #[test]
    fn the_sharpening_radius_is_rounded_to_tenths() {
        for (value, tenths) in [("0.64", 6), ("0.66", 7), ("0.25", 3), ("2", 20), ("0.3", 3)] {
            let (_dir, path) =
                TempDir::with_file(&format!("# RawStride\nsharpen_radius = {value}\n"));
            let (settings, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{value}: {problems:?}");
            assert_eq!(settings.shell.sharpening.radius_tenths, tenths, "{value}");
        }
    }

    // ---------- the shadows' amount (ADR 0027 §3.4, W5-Q6, T334) ----------

    #[test]
    fn the_shadows_amount_is_written_and_read_back() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for shadows_amount in [0, 35, 100] {
            let settings = Settings {
                shell: ShellSettings {
                    shadows_amount,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.ends_with(&format!(
                    "\nsharpen_threshold = 2\nshadows_amount = {shadows_amount}\n\
                     auto_exposure_at_start = true\nclip_level = 100\ndeep_shadow_ev = 8\nfocus_threshold = 160\n\
                     highlight_colour = red\nshadow_colour = blue\nfocus_colour = green\nfocus_point_colour = red\n\
                     histogram_scale = standard\n"
                )),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{shadows_amount}: {problems:?}");
            assert_eq!(loaded.shell.shadows_amount, shadows_amount);
        }
    }

    #[test]
    fn a_bad_shadows_amount_keeps_the_default_and_gives_one_problem() {
        for value in ["101", "-1", "half"] {
            let (_dir, path) =
                TempDir::with_file(&format!("# RawStride\nshadows_amount = {value}\n"));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 2);
            assert!(
                problems[0].contains("expected a whole number from 0 to 100"),
                "{value}: {problems:?}"
            );
            assert_eq!(settings.shell.shadows_amount, 50, "{value}");
        }
    }

    #[test]
    fn a_file_without_the_shadows_amount_gives_the_default_and_no_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\nsharpen_threshold = 7\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.shadows_amount, 50);
    }

    // ---------- auto exposure at start (ADR 0027 §4.4, T340) ----------

    #[test]
    fn auto_exposure_at_start_is_written_and_read_back() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for auto_exposure_at_start in [true, false] {
            let settings = Settings {
                shell: ShellSettings {
                    auto_exposure_at_start,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.ends_with(&format!(
                "\nshadows_amount = 50\nauto_exposure_at_start = {auto_exposure_at_start}\n\
                 clip_level = 100\ndeep_shadow_ev = 8\nfocus_threshold = 160\n\
                 highlight_colour = red\nshadow_colour = blue\nfocus_colour = green\nfocus_point_colour = red\n\
                 histogram_scale = standard\n"
            )));
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded.shell.auto_exposure_at_start, auto_exposure_at_start);
        }
    }

    #[test]
    fn bad_auto_exposure_at_start_keeps_the_default_and_gives_one_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\nauto_exposure_at_start = yes\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 2);
        assert!(
            problems[0].contains("expected true or false"),
            "{problems:?}"
        );
        assert!(settings.shell.auto_exposure_at_start);
    }

    #[test]
    fn a_file_without_auto_exposure_at_start_gives_the_default_and_no_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\nshadows_amount = 35\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.shell.auto_exposure_at_start);
    }

    #[test]
    fn marks_settings_are_written_and_read_back() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for (clip_percent, shadow_ev, focus_threshold) in
            [(90, 5, 40), (100, 12, 400), (95, 6, 165)]
        {
            let levels = Levels {
                clip_percent,
                shadow_ev,
            };
            let settings = Settings {
                shell: ShellSettings {
                    levels,
                    focus_threshold,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.ends_with(&format!(
                "\nauto_exposure_at_start = true\nclip_level = {clip_percent}\n\
                 deep_shadow_ev = {shadow_ev}\nfocus_threshold = {focus_threshold}\n\
                 highlight_colour = red\nshadow_colour = blue\nfocus_colour = green\nfocus_point_colour = red\n\
                 histogram_scale = standard\n"
            )));
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded.shell.levels, levels);
            assert_eq!(loaded.shell.focus_threshold, focus_threshold);
        }
    }

    #[test]
    fn a_bad_marks_value_gives_one_problem_and_keeps_the_defaults() {
        for (key, outside, range) in [
            ("clip_level", ["89", "101"], "90 to 100"),
            ("deep_shadow_ev", ["4", "13"], "5 to 12"),
            ("focus_threshold", ["39", "401"], "40 to 400"),
        ] {
            for value in ["half", "95.5"].into_iter().chain(outside) {
                let (_dir, path) = TempDir::with_file(&format!("# RawStride\n{key} = {value}\n"));
                let (settings, problems) = load_settings(&path);
                assert_one_problem_on_line(&problems, 2);
                assert!(
                    problems[0].contains(&format!("expected a whole number from {range}")),
                    "{key} = {value}: {problems:?}"
                );
                assert_eq!(settings.shell.levels, Levels::DEFAULT);
                assert_eq!(settings.shell.focus_threshold, FocusMap::FOCUS_THRESHOLD);
            }
        }
    }

    #[test]
    fn a_file_without_marks_settings_gives_the_defaults_and_no_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\nauto_exposure_at_start = false\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.levels, Levels::DEFAULT);
        assert_eq!(settings.shell.focus_threshold, FocusMap::FOCUS_THRESHOLD);
    }

    #[test]
    fn every_mark_colour_is_written_and_read_back_for_each_key() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let values = [
            "red", "orange", "yellow", "green", "cyan", "blue", "magenta", "white",
        ];
        for (colour, value) in MarkColour::ALL.into_iter().zip(values) {
            let mark_colours = MarkColours {
                highlights: colour,
                shadows: colour,
                focus: colour,
                focus_point: colour,
            };
            let settings = Settings {
                shell: ShellSettings {
                    mark_colours,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.ends_with(&format!(
                "focus_threshold = 160\nhighlight_colour = {value}\n\
                 shadow_colour = {value}\nfocus_colour = {value}\nfocus_point_colour = {value}\n\
                 histogram_scale = standard\n"
            )));
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded.shell.mark_colours, mark_colours);
        }
    }

    #[test]
    fn each_invalid_mark_colour_gives_one_problem_and_keeps_its_default() {
        for key in [
            "highlight_colour",
            "shadow_colour",
            "focus_colour",
            "focus_point_colour",
        ] {
            let (_dir, path) = TempDir::with_file(&format!("# RawStride\n{key} = purple\n"));
            let (loaded, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 2);
            assert!(
                problems[0]
                    .contains("expected red, orange, yellow, green, cyan, blue, magenta or white")
            );
            assert_eq!(loaded.shell.mark_colours, MarkColours::DEFAULT);
        }
    }

    #[test]
    fn missing_mark_colour_keys_keep_the_defaults_without_problems() {
        let (_dir, path) = TempDir::with_file("# RawStride\nfocus_threshold = 160\n");
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded.shell.mark_colours, MarkColours::DEFAULT);
    }

    #[test]
    fn each_histogram_scale_is_written_after_the_focus_point_colour_and_read_back() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for (histogram_scale, value) in [
            (HistogramScale::Standard, "standard"),
            (HistogramScale::Ev, "ev"),
        ] {
            let settings = Settings {
                shell: ShellSettings {
                    histogram_scale,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.ends_with(&format!(
                "\nfocus_colour = green\nfocus_point_colour = red\nhistogram_scale = {value}\n"
            )));
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded.shell.histogram_scale, histogram_scale);
        }
    }

    #[test]
    fn a_bad_histogram_scale_gives_one_problem_and_keeps_standard() {
        let (_dir, path) = TempDir::with_file("# RawStride\nhistogram_scale = log\n");
        let (loaded, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 2);
        assert!(
            problems[0].contains("expected standard or ev"),
            "{problems:?}"
        );
        assert_eq!(loaded.shell.histogram_scale, HistogramScale::Standard);
    }

    #[test]
    fn a_file_without_a_histogram_scale_uses_standard_without_a_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\nfocus_colour = blue\n");
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded.shell.histogram_scale, HistogramScale::Standard);
    }

    // ---------- the compare's layout and lock (ADR 0017 §2.2, U6-Q7, U6-Q8, T151) ----------

    #[test]
    fn the_compare_defaults_to_side_by_side_and_locked() {
        let shell = ShellSettings::default();
        assert!(!shell.compare_above_below);
        assert!(shell.compare_locked);
    }

    #[test]
    fn the_compare_keys_round_trip_one_at_a_time() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let base = ShellSettings::default();
        for (shell, above_below, locked) in [
            (
                ShellSettings {
                    compare_above_below: true,
                    ..base.clone()
                },
                "true",
                "true",
            ),
            (
                ShellSettings {
                    compare_locked: false,
                    ..base.clone()
                },
                "false",
                "false",
            ),
            (base, "false", "true"),
        ] {
            let settings = Settings {
                shell,
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains(&format!("\ncompare_above_below = {above_below}\n")),
                "{text}"
            );
            assert!(
                text.contains(&format!("\ncompare_locked = {locked}\n")),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn the_compare_keys_are_read_from_their_file_values() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\ncompare_above_below = true\ncompare_locked = false\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.shell.compare_above_below);
        assert!(!settings.shell.compare_locked);
        // only the two changed
        assert_eq!(
            ShellSettings {
                compare_above_below: false,
                compare_locked: true,
                ..settings.shell
            },
            ShellSettings::default()
        );
    }

    #[test]
    fn a_file_without_the_compare_keys_gives_their_defaults_and_no_problem() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\ncreate_iim = true\nclip_highlights = true\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!settings.shell.compare_above_below);
        assert!(settings.shell.compare_locked);
    }

    #[test]
    fn a_bad_value_of_a_compare_key_keeps_its_default_and_names_the_line() {
        for (key, value) in [
            ("compare_above_below", "yes"),
            ("compare_above_below", "above"),
            ("compare_locked", "0"),
            ("compare_locked", ""),
            ("compare_locked", "unlocked"),
        ] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncreate_iim = true\n{key} = {value}\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 3);
            assert!(problems[0].contains(key), "{problems:?}");
            assert!(problems[0].contains("true or false"), "{problems:?}");
            assert_eq!(settings.shell, ShellSettings::default(), "{key} = {value}");
            assert!(settings.create_iim, "{key} = {value}");
        }
    }

    // ---------- the import's "copy new images only" (ADR 0005 choice 6, T158) ----------

    #[test]
    fn import_folder_and_name_have_the_import_form_defaults() {
        let shell = ShellSettings::default();
        assert_eq!(shell.import_folder, "{year}/{date} {job}");
        assert_eq!(shell.import_name, "{name}");
    }

    #[test]
    fn import_folder_and_name_are_written_and_read_without_template_validation() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let settings = Settings {
            shell: ShellSettings {
                import_folder: "{year}/Sports {job}".to_string(),
                import_name: "{invalid}".to_string(),
                ..ShellSettings::default()
            },
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\nimport_folder = {year}/Sports {job}\nimport_name = {invalid}\n"));
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded.shell.import_folder, settings.shell.import_folder);
        assert_eq!(loaded.shell.import_name, settings.shell.import_name);
    }

    #[test]
    fn a_file_without_import_folder_and_name_gives_defaults_and_no_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\nimport_incremental = false\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.import_folder, "{year}/{date} {job}");
        assert_eq!(settings.shell.import_name, "{name}");
    }

    #[test]
    fn empty_import_folder_and_name_values_are_kept() {
        let (_dir, path) = TempDir::with_file("# RawStride\nimport_folder = \nimport_name =\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.shell.import_folder.is_empty());
        assert!(settings.shell.import_name.is_empty());
    }

    #[test]
    fn import_incremental_defaults_to_on() {
        assert!(ShellSettings::default().import_incremental);
    }

    #[test]
    fn import_incremental_is_written_and_read() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for on in [false, true] {
            let settings = Settings {
                shell: ShellSettings {
                    import_incremental: on,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains(&format!("\nimport_incremental = {on}\n")),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
        let (_dir, path) = TempDir::with_file("# RawStride\nimport_incremental = false\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!settings.shell.import_incremental);
    }

    #[test]
    fn a_file_without_import_incremental_gives_true_and_no_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\ncreate_iim = true\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.shell.import_incremental);
    }

    // ---------- the import's metadata template (ADR 0017 U13, part U13c, T295) ----------

    #[test]
    fn import_template_is_written_and_read() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let template = PathBuf::from(r"C:\Templates\Sport news.xmp");
        let settings = Settings {
            shell: ShellSettings {
                import_template: Some(template.clone()),
                ..ShellSettings::default()
            },
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("\nimport_template = C:\\Templates\\Sport news.xmp\n"),
            "{text}"
        );
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded.shell.import_template, Some(template));
        assert_eq!(loaded, settings);
    }

    #[test]
    fn a_file_without_import_template_gives_no_template_and_no_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\nimport_incremental = false\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.import_template, None);
    }

    #[test]
    fn an_empty_import_template_gives_no_template() {
        let (_dir, path) = TempDir::with_file("# RawStride\nimport_template =\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(settings.shell.import_template, None);
    }

    #[test]
    fn a_relative_import_template_gives_one_problem_and_no_template() {
        let (_dir, path) = TempDir::with_file("# RawStride\nimport_template = News.xmp\n");
        let (settings, problems) = load_settings(&path);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("import_template"), "{problems:?}");
        assert!(problems[0].contains("line 2"), "{problems:?}");
        assert_eq!(settings.shell.import_template, None);
        assert_eq!(settings.shell, ShellSettings::default());
    }

    #[test]
    fn the_default_settings_write_no_import_template_line() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        save_settings(&path, &Settings::default()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("import_template"), "{text}");
    }

    fn default_suffixes() -> Vec<String> {
        vec!["dop".to_string(), "pp3".to_string(), "on1".to_string()]
    }

    #[test]
    fn the_move_settings_default_to_off_and_dop_pp3_on1() {
        let shell = ShellSettings::default();
        assert!(!shell.move_to_subfolders);
        assert_eq!(shell.companion_suffixes, default_suffixes());
    }

    #[test]
    fn the_move_settings_are_written_and_read() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for (on, suffixes, line) in [
            (
                false,
                default_suffixes(),
                "companion_suffixes = dop, pp3, on1",
            ),
            (true, vec!["xmp2".to_string()], "companion_suffixes = xmp2"),
            (
                true,
                vec!["on1".to_string(), "dop".to_string()],
                "companion_suffixes = on1, dop",
            ),
        ] {
            let settings = Settings {
                shell: ShellSettings {
                    move_to_subfolders: on,
                    companion_suffixes: suffixes,
                    ..ShellSettings::default()
                },
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            // The two lines are next to each other, `move_to_subfolders` first.
            assert!(
                text.ends_with(&format!(
                    "\nimport_incremental = true\nmove_to_subfolders = {on}\n{line}\n\
                     thumbnail_buttons = true\n\
                     edit_marks = true\n\
                     exports_as_images = false\n\
                     exports_on_thumbnails = true\n\
                     sharpen_amount = 80\nsharpen_radius = 0.8\nsharpen_threshold = 2\n\
                     shadows_amount = 50\nauto_exposure_at_start = true\n\
                     clip_level = 100\ndeep_shadow_ev = 8\nfocus_threshold = 160\n\
                     highlight_colour = red\nshadow_colour = blue\nfocus_colour = green\nfocus_point_colour = red\n\
                     histogram_scale = standard\n"
                )),
                "{text}"
            );
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn the_move_settings_are_read_from_a_written_file() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\nmove_to_subfolders = true\ncompanion_suffixes =  DOP ,Xmp2,on1  \n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.shell.move_to_subfolders);
        assert_eq!(
            settings.shell.companion_suffixes,
            vec!["dop".to_string(), "xmp2".to_string(), "on1".to_string()]
        );
    }

    #[test]
    fn a_file_without_the_move_keys_gives_the_defaults_and_no_problem() {
        let (_dir, path) = TempDir::with_file("# RawStride\ncreate_iim = true\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!settings.shell.move_to_subfolders);
        assert_eq!(settings.shell.companion_suffixes, default_suffixes());
    }

    #[test]
    fn a_bad_move_to_subfolders_value_keeps_its_default_with_one_problem() {
        let (_dir, path) =
            TempDir::with_file("# RawStride\nmove_to_subfolders = yes\ncreate_iim = true\n");
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 2);
        assert!(problems[0].contains("yes"), "{problems:?}");
        assert!(!settings.shell.move_to_subfolders);
        assert!(settings.create_iim);
    }

    #[test]
    fn bad_companion_suffix_entries_are_dropped_without_a_problem() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\ncompanion_suffixes = dop, , .xmp, a/b, a\\b, c:d, two words, PP3,\n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            settings.shell.companion_suffixes,
            vec!["dop".to_string(), "pp3".to_string()]
        );
    }

    #[test]
    fn a_companion_suffixes_line_without_a_valid_entry_gives_the_default() {
        for value in ["", " , ", ".dop", "a/b, c:d, x y, a\\b"] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\ncompanion_suffixes = {value}\nmove_to_subfolders = true\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{value:?}: {problems:?}");
            assert_eq!(
                settings.shell.companion_suffixes,
                default_suffixes(),
                "{value:?}"
            );
            assert!(settings.shell.move_to_subfolders, "{value:?}");
        }
    }

    // --- The external programs (ADR 0019 E1, E-Q1, E-Q2, T200) ---

    /// A program with this name and `path`.
    fn program(name: &str, path: &str) -> ExternalProgram {
        ExternalProgram {
            name: name.to_string(),
            path: PathBuf::from(path),
            profile: EditorProfile::default(),
        }
    }

    #[test]
    fn applying_profile_texts_sets_and_clears_profiles() {
        let mut programs = programs_for_profile_texts();
        let texts = [ProfileTexts::dxo_photolab(), ProfileTexts::default()];
        assert_eq!(apply_profile_texts(&mut programs, &texts), Ok(()));
        assert_eq!(programs[0].profile, dxo_photolab_profile());
        assert_eq!(programs[1].profile, EditorProfile::default());
    }

    #[test]
    fn applying_profile_texts_leaves_programs_without_texts_alone() {
        let mut programs = programs_for_profile_texts();
        let original_second = programs[1].clone();
        assert_eq!(
            apply_profile_texts(&mut programs, &[ProfileTexts::dxo_photolab()]),
            Ok(())
        );
        assert_eq!(programs[0].profile, dxo_photolab_profile());
        assert_eq!(programs[1], original_second);
    }

    #[test]
    fn applying_profile_texts_rejects_invalid_rows_even_without_programs() {
        let bad = ProfileTexts {
            edit_file: "{name}.dop".into(),
            ..ProfileTexts::default()
        };
        let original = programs_for_profile_texts();
        for texts in [
            vec![ProfileTexts::dxo_photolab(), bad.clone()],
            vec![ProfileTexts::dxo_photolab(), ProfileTexts::default(), bad],
        ] {
            let mut programs = original.clone();
            assert_eq!(
                apply_profile_texts(&mut programs, &texts),
                Err(PatternError::BadPlaceholder)
            );
            assert_eq!(programs, original);
        }
    }

    fn programs_for_profile_texts() -> [ExternalProgram; 2] {
        let first = program("Editor One", "one.exe");
        let mut second = program("Editor Two", "two.exe");
        second.profile = dxo_photolab_profile();
        [first, second]
    }

    /// Five programs with spaces inside their names and paths.
    fn five_programs() -> Vec<ExternalProgram> {
        vec![
            program(
                "Capture One",
                r"C:\Program Files\Capture One\CaptureOne.exe",
            ),
            program(
                "Photo Editor 2",
                r"C:\Program Files\Photo Editor\editor.exe",
            ),
            program("Raw Developer", r"D:\Apps\Raw Developer 8\RawDeveloper.exe"),
            program("Viewer", r"C:\Tools\viewer.exe"),
            program("Last one", r"E:\Portable apps\last one.exe"),
        ]
    }

    #[test]
    fn the_external_programs_are_empty_by_default_and_without_lines() {
        assert!(Settings::default().external_programs.is_empty());
        let (_dir, path) = TempDir::with_file("# RawStride\ncreate_iim = true\n");
        let (settings, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(settings.external_programs.is_empty());
    }

    #[test]
    fn external_program_profile_rules_load_independently() {
        let dxo = dxo_photolab_profile();
        for (rules, expected) in [
            ("{file}.dop | {base}_DxO.jpg", dxo.clone()),
            (
                " | {base}_DxO.jpg",
                EditorProfile {
                    export: dxo.export.clone(),
                    ..EditorProfile::default()
                },
            ),
            (
                "{file}.dop | ",
                EditorProfile {
                    edit_file: dxo.edit_file.clone(),
                    ..EditorProfile::default()
                },
            ),
            (" | ", EditorProfile::default()),
        ] {
            let line = r"external_program = Editor | C:\Programs\Editor\editor.exe";
            let (_dir, path) = TempDir::with_file(&format!("{line} | {rules}\n"));
            let (settings, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(settings.external_programs.len(), 1);
            assert_eq!(settings.external_programs[0].profile, expected);
            if !expected.is_active() {
                save_settings(&path, &settings).unwrap();
                let saved = std::fs::read_to_string(&path).unwrap();
                assert_eq!(
                    saved
                        .lines()
                        .find(|line| line.starts_with("external_program")),
                    Some(line)
                );
            }
        }
    }

    #[test]
    fn refused_rules_leave_the_program_and_any_valid_rule() {
        for (export, count) in [("{base}_DxO.jpg", 1), ("{name}.jpg", 2)] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\nexternal_program = Editor | C:\\editor.exe | {{name}}.dop | {export}\n"
            ));
            let (settings, problems) = load_settings(&path);
            let mut expected = program("Editor", r"C:\editor.exe");
            expected.profile.export = NamePattern::parse(export).ok();
            assert_eq!(settings.external_programs, [expected]);
            assert_eq!(problems.len(), count, "{problems:?}");
            assert_eq!(
                problems[0],
                format!(
                    "settings file {}, line 2: bad edit file rule \"{{name}}.dop\" for external_program, rule ignored",
                    path.display()
                )
            );
            if count == 2 {
                assert_eq!(
                    problems[1],
                    format!(
                        "settings file {}, line 2: bad export rule \"{export}\" for external_program, rule ignored",
                        path.display()
                    )
                );
            }
        }
    }

    #[test]
    fn wrong_field_counts_and_bad_programs_each_give_one_problem() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\nexternal_program = Editor | C:\\editor.exe | {file}.dop\n\
             external_program = Editor | C:\\editor.exe | {file}.dop | {base}.jpg | extra\n\
             external_program = | C:\\editor.exe | {name}.dop | {name}.jpg\n\
             external_program = Editor | editor.exe | {name}.dop | {name}.jpg\n",
        );
        let (settings, problems) = load_settings(&path);
        assert!(settings.external_programs.is_empty());
        assert_eq!(problems.len(), 4, "{problems:?}");
        for (number, problem) in (2..=5).zip(problems) {
            assert!(
                problem.contains(&format!("line {number}: bad value")),
                "{problem}"
            );
        }
    }

    #[test]
    fn external_program_profiles_round_trip_with_two_or_four_fields() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let line = r"external_program = Editor | C:\Programs\Editor\editor.exe";
        for (profile, fields) in [
            (EditorProfile::default(), ""),
            (dxo_photolab_profile(), " | {file}.dop | {base}_DxO.jpg"),
            (
                EditorProfile {
                    export: Some(NamePattern::parse(r"Exports\{base}.jpg").unwrap()),
                    ..EditorProfile::default()
                },
                r" |  | Exports\{base}.jpg",
            ),
        ] {
            let mut editor = program("Editor", r"C:\Programs\Editor\editor.exe");
            editor.profile = profile;
            let settings = Settings {
                external_programs: vec![editor],
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let saved = std::fs::read_to_string(&path).unwrap();
            let lines: Vec<_> = saved
                .lines()
                .filter(|line| line.starts_with("external_program"))
                .collect();
            assert_eq!(lines, [format!("{line}{fields}")]);
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded.external_programs, settings.external_programs);
        }
    }

    #[test]
    fn only_five_programs_with_profiles_are_loaded() {
        let line = "external_program = Editor | C:\\editor.exe | {file}.dop | {base}_DxO.jpg\n";
        let (_dir, path) = TempDir::with_file(&format!(
            "{}external_program = Sixth | C:\\sixth.exe | {{name}}.dop | {{base}}.jpg\n",
            line.repeat(5)
        ));
        let (settings, problems) = load_settings(&path);
        let mut editor = program("Editor", r"C:\editor.exe");
        editor.profile = dxo_photolab_profile();
        assert_eq!(settings.external_programs, vec![editor; 5]);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("line 6: more than 5"), "{problems:?}");
    }

    #[test]
    fn tidying_keeps_the_profile_with_its_program() {
        let profile = dxo_photolab_profile();
        let mut kept = program(" | Editor ", r"C:\editor.exe");
        kept.profile = profile.clone();
        let mut dropped = program("", "");
        dropped.profile = profile;
        let mut expected = kept.clone();
        expected.name = "Editor".to_string();
        assert_eq!(tidied_programs(&[kept, dropped]), [expected]);
    }

    #[test]
    fn profile_companion_suffixes_are_appended_once_after_loading() {
        let dxo = "external_program = Editor | C:\\editor.exe | {file}.dop | {base}_DxO.jpg\n";
        let export_only = "external_program = Editor | C:\\editor.exe | | {base}.jpg\n";
        let subfolder = "external_program = Editor | C:\\editor.exe | Edits\\{file}.dop |\n";
        for (file, expected) in [
            (
                format!("{dxo}companion_suffixes = pp3\n"),
                vec!["pp3", "dop"],
            ),
            (
                format!("companion_suffixes = dop, pp3\n{dxo}"),
                vec!["dop", "pp3"],
            ),
            (
                format!("companion_suffixes = pp3\n{export_only}"),
                vec!["pp3"],
            ),
            (
                format!("companion_suffixes = pp3\n{subfolder}"),
                vec!["pp3"],
            ),
            (
                format!("companion_suffixes = pp3\n{dxo}{dxo}"),
                vec!["pp3", "dop"],
            ),
            (dxo.to_string(), vec!["dop", "pp3", "on1"]),
        ] {
            let (_dir, path) = TempDir::with_file(&file);
            let (mut settings, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(settings.shell.companion_suffixes, expected);
            add_profile_suffixes(&mut settings);
            assert_eq!(settings.shell.companion_suffixes, expected);
        }
    }

    #[test]
    fn one_and_five_external_programs_round_trip_in_their_order() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        for programs in [five_programs()[..1].to_vec(), five_programs()] {
            let settings = Settings {
                external_programs: programs.clone(),
                ..Settings::default()
            };
            save_settings(&path, &settings).unwrap();
            let (loaded, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(loaded.external_programs, programs);
            assert_eq!(loaded, settings);
        }
    }

    #[test]
    fn the_external_program_line_is_after_the_shell_lines_and_before_the_library() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let settings = Settings {
            external_programs: five_programs()[..1].to_vec(),
            ..Settings::default()
        };
        let library = SavedLibrary {
            favourites: vec![full("Favourite")],
            recent: Vec::new(),
        };
        save_settings_with_library(&path, &settings, &library).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let expected = format!(
            "companion_suffixes = dop, pp3, on1\nthumbnail_buttons = true\n\
             edit_marks = true\n\
             exports_as_images = false\n\
             exports_on_thumbnails = true\n\
             sharpen_amount = 80\nsharpen_radius = 0.8\nsharpen_threshold = 2\n\
             shadows_amount = 50\n\
             auto_exposure_at_start = true\n\
             clip_level = 100\ndeep_shadow_ev = 8\nfocus_threshold = 160\n\
             highlight_colour = red\nshadow_colour = blue\nfocus_colour = green\nfocus_point_colour = red\n\
             histogram_scale = standard\n\
             external_program = Capture One | C:\\Program Files\\Capture One\\CaptureOne.exe\n\
             favourite = {}\n",
            full("Favourite").display()
        );
        assert!(text.ends_with(&expected), "{text}");
    }

    #[test]
    fn a_bad_external_program_line_gives_one_problem_and_a_good_line_after_it_is_read() {
        for bad in [
            "Capture One C:\\CaptureOne.exe",
            "Capture | One | C:\\CaptureOne.exe",
            " | C:\\CaptureOne.exe",
            "Capture One |",
            "Capture One | Programs\\CaptureOne.exe",
        ] {
            let (_dir, path) = TempDir::with_file(&format!(
                "# RawStride\nexternal_program = {bad}\n\
                 external_program = Viewer | C:\\Tools\\viewer.exe\n"
            ));
            let (settings, problems) = load_settings(&path);
            assert_one_problem_on_line(&problems, 2);
            assert!(
                problems[0].contains(
                    "for external_program (expected a name, '|' and a full path to a program), \
                     line ignored"
                ),
                "{bad:?}: {problems:?}"
            );
            assert_eq!(
                settings.external_programs,
                vec![program("Viewer", r"C:\Tools\viewer.exe")],
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_sixth_external_program_gives_one_problem_and_the_first_five_are_kept() {
        let mut text = String::from("# RawStride\n");
        for program in five_programs() {
            text.push_str(&format!(
                "external_program = {} | {}\n",
                program.name,
                program.path.display()
            ));
        }
        text.push_str("external_program = Sixth | C:\\Tools\\sixth.exe\n");
        let (_dir, path) = TempDir::with_file(&text);
        let (settings, problems) = load_settings(&path);
        assert_one_problem_on_line(&problems, 7);
        assert!(
            problems[0].contains("more than 5 external programs, line ignored"),
            "{problems:?}"
        );
        assert_eq!(settings.external_programs, five_programs());
    }

    #[test]
    fn an_external_program_that_could_not_be_read_back_is_left_out_when_saving() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        let kept = program("Kept", r"C:\Tools\kept.exe");
        let also_kept = program("Also kept", r"C:\Tools\also kept.exe");
        let settings = Settings {
            external_programs: vec![
                program("A | B", r"C:\Tools\ab.exe"),
                kept.clone(),
                program("Trailing ", r"C:\Tools\trailing.exe"),
                also_kept.clone(),
            ],
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded.external_programs, vec![kept, also_kept]);
    }

    /// The item named `name`.
    fn item(name: &str) -> EditorItem {
        EditorItem::from_name(name).unwrap()
    }

    #[test]
    fn a_changed_editor_layout_saves_and_loads_back_equal() {
        let mut layout = EditorLayout::default();
        layout.move_section_up(EditorSection::Licence);
        layout.move_item_up(item("contact_info"));
        layout.set_section_shown(EditorSection::Assignment, false);
        layout.set_item_shown(item("city"), false);
        let settings = Settings {
            editor_layout: layout.clone(),
            ..Settings::default()
        };
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(
                "editor_section_order = content, creator_rights, time_place, licence, \
                 assignment, rating_label\n"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "\neditor_item_order = title, headline, description, alt_text, ext_description, \
                 description_writer, keywords, person_shown, person_details, product_shown, \
                 artwork, organisation_name, organisation_code, event, creator, contact_info, \
                 creator_jobtitle, copyright,"
            ),
            "{text}"
        );
        assert!(
            text.contains("editor_hidden_sections = assignment\n"),
            "{text}"
        );
        assert!(text.contains("editor_hidden_items = city\n"), "{text}");
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded.editor_layout, layout);
        assert_eq!(loaded, settings);
    }

    #[test]
    fn the_default_editor_layout_writes_none_of_its_keys() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.txt");
        save_settings(&path, &Settings::default()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        for key in [
            "editor_section_order",
            "editor_item_order",
            "editor_hidden_sections",
            "editor_hidden_items",
        ] {
            assert!(!text.contains(key), "{key}: {text}");
        }
        // Only hidden items: the order lines stay out.
        let mut layout = EditorLayout::default();
        layout.set_item_shown(item("event"), false);
        let settings = Settings {
            editor_layout: layout,
            ..Settings::default()
        };
        save_settings(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("editor_hidden_items = event\n"), "{text}");
        for key in [
            "editor_section_order",
            "editor_item_order",
            "editor_hidden_sections",
        ] {
            assert!(!text.contains(key), "{key}: {text}");
        }
        // A file without the lines gives the default layout.
        let (_dir, path) = TempDir::with_file("# RawStride\ncreate_iim = true\n");
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(loaded.editor_layout.is_default());
    }

    #[test]
    fn an_unknown_layout_name_gives_one_problem_and_the_rest_of_the_line_is_used() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\neditor_hidden_items = city, rating, event, nope\n\
             editor_section_order = licence, middle\n",
        );
        let (loaded, problems) = load_settings(&path);
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[0].contains("line 2"), "{problems:?}");
        assert!(problems[0].contains("\"rating\""), "{problems:?}");
        assert!(problems[0].contains("editor_hidden_items"), "{problems:?}");
        assert!(problems[1].contains("line 2"), "{problems:?}");
        assert!(problems[1].contains("\"nope\""), "{problems:?}");
        assert!(problems[2].contains("line 3"), "{problems:?}");
        assert!(problems[2].contains("\"middle\""), "{problems:?}");
        let mut expected = EditorLayout::default();
        expected.set_item_shown(item("city"), false);
        expected.set_item_shown(item("event"), false);
        expected.set_section_order(&[EditorSection::Licence]);
        assert_eq!(loaded.editor_layout, expected);
    }

    #[test]
    fn an_item_order_line_leaving_out_an_item_gives_it_its_default_place() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\neditor_item_order = sublocation, date_created, state, country, \
             country_code, location_created, location_shown\n",
        );
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        let order: Vec<&str> = loaded
            .editor_layout
            .items(EditorSection::TimePlace)
            .iter()
            .map(|(item, _)| item.name())
            .collect();
        // City comes back right after Sublocation, the field before it by default.
        assert_eq!(
            order,
            [
                "sublocation",
                "city",
                "date_created",
                "state",
                "country",
                "country_code",
                "location_created",
                "location_shown",
            ]
        );
    }

    #[test]
    fn a_hidden_line_before_an_order_line_gives_the_same_layout_as_after_it() {
        let hidden = "editor_hidden_items = city, genre\neditor_hidden_sections = licence\n";
        let order = "editor_item_order = genre, instructions, job_id, subject_code, scene_code, \
                     about_cv_term, urgency, category, supplemental_categories, registry_entry, \
                     city, sublocation\n\
                     editor_section_order = licence, content, creator_rights, time_place, \
                     assignment, rating_label\n";
        let (_before_dir, before) = TempDir::with_file(&format!("# RawStride\n{hidden}{order}"));
        let (_after_dir, after) = TempDir::with_file(&format!("# RawStride\n{order}{hidden}"));
        let (from_before, problems) = load_settings(&before);
        assert!(problems.is_empty(), "{problems:?}");
        let (from_after, problems) = load_settings(&after);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(from_before.editor_layout, from_after.editor_layout);
        let layout = &from_before.editor_layout;
        assert!(!layout.is_shown(item("city")));
        assert!(!layout.is_shown(item("genre")));
        assert!(!layout.is_shown(item("image_creator")));
        assert_eq!(
            layout.sections().first(),
            Some(&(EditorSection::Licence, false))
        );
        assert_eq!(
            layout.items(EditorSection::Assignment).first(),
            Some(&(item("genre"), false))
        );
    }

    #[test]
    fn an_empty_layout_value_gives_the_default_and_the_last_line_wins() {
        let (_dir, path) = TempDir::with_file(
            "# RawStride\neditor_hidden_items =\neditor_hidden_sections =\n\
             editor_item_order =\neditor_section_order =\n",
        );
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(loaded.editor_layout.is_default());

        // A key given twice: the last line wins.
        let (_dir, path) = TempDir::with_file(
            "# RawStride\neditor_hidden_items = city\neditor_hidden_items = event\n\
             editor_section_order = licence\neditor_section_order =\n",
        );
        let (loaded, problems) = load_settings(&path);
        assert!(problems.is_empty(), "{problems:?}");
        let mut expected = EditorLayout::default();
        expected.set_item_shown(item("event"), false);
        assert_eq!(loaded.editor_layout, expected);
    }

    #[test]
    fn tidied_programs_clean_the_names_and_keep_at_most_five() {
        let tidied = tidied_programs(&[
            program(
                "  Capture | One  ",
                r"C:\Program Files\Capture One\CaptureOne.exe",
            ),
            program(" | ", r"C:\Tools\My Viewer.exe"),
            program("", r"C:\"),
        ]);
        assert_eq!(
            tidied,
            vec![
                program(
                    "Capture  One",
                    r"C:\Program Files\Capture One\CaptureOne.exe"
                ),
                program("My Viewer", r"C:\Tools\My Viewer.exe"),
            ]
        );
        let seven: Vec<ExternalProgram> = (1..=7)
            .map(|n| program(&format!("Program {n}"), &format!(r"C:\Tools\p{n}.exe")))
            .collect();
        let tidied = tidied_programs(&seven);
        assert_eq!(tidied.len(), MAX_EXTERNAL_PROGRAMS);
        assert_eq!(tidied, seven[..5].to_vec());
    }
}
