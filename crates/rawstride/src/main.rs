//! RawStride (ADR 0012): the egui program, with the loupe (ADR 0009), folder tabs and the import
//! (ADR 0010) and the contact sheet (ADR 0011).
//!
//! eframe with glow (GUI_REQUIREMENTS §7) hosts one image area. `rawstride-viewcore` decides what to show
//! and prepares it on its workers; `rawstride-render` uploads and draws. Metadata reads and writes are
//! queued to a separate worker; the UI only polls completed results (G2).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant, SystemTime};

use camera_data::{CameraAnswer, CameraDataView, copy_text, shown_groups};
use camera_data_text::{CameraDataText, camera_data_text};
use eframe::egui;
use inspector::{ExifInspector, ExifReader, ExifShown, exif_state_text};
use inspector_text::{InspectorText, exif_label, file_time_text, inspector_text};
use metadata::{
    BatchSummary, CaptureAnswer, CaptureBatchDone, DeleteAnswer, EditorEvent, InspectorState,
    MetadataCache, MetadataSubmit, MoveAnswer, StatusLine,
};
use rawstride::clipping::{ClipChoice, MarkColour, MarkColours, OverlayCache, overlay_uv};
use rawstride::file_stamp;
use rawstride::filter_text::{
    BetweenPart, FilterText, between_parts, condition_text, field_label, filter_button_text,
    filter_text, group_label, missing_text, value_count_text, value_hint,
};
use rawstride::filter_values::SearchCounts;
use rawstride::filter_window::{DraftRow, FilterDraft, list_entries};
use rawstride::focus::FocusCache;
use rawstride::icons::{LibraryIcon, icon_colour, icon_of_drive, icon_shapes};
use rawstride::library::{
    FolderList, Library, TreeRowKind, folder_key, read_drives, suppress_no_disk_dialogs,
};
use rawstride::library_text::{LibraryText, library_text, refresh_hover_text};
use rawstride::meta_filter::{
    ConditionKind, FILE_TYPES, Field as FilterField, Filter as MetaFilter, Group, Row,
};
use rawstride::update_check::{
    CheckOutcome, UpdateChecks, UpdateWindow, last_check_path, load_last_check, open_release_page,
    save_last_check, start_check, startup_check_time, unix_now,
};
use rawstride::{
    AUTHORS, AboutText, COMMIT, REPOSITORY, UpdateText, VERSION, about_text, update_error_text,
    update_text, update_window_title, version_text,
};
use rawstride::{
    Action, AddedFiles, CardRefresh, CellState, CopiedFields, DEFAULT_THUMBNAIL_SIZE, DialogKey,
    DialogRequest, EditorField, EditorForm, EditorItem, EditorKeyAction, EditorLayout,
    EditorSection, EditorText, Field, Filter, ImportDialog, ImportDialogState, ImportEvent,
    ImportForm, ImportWorker, LABEL_CHOICES, LabelFilter, Language, LoupeMove, MAX_THUMBNAIL_SIZE,
    MIN_THUMBNAIL_SIZE, MonitorProfile, Navigation, Options, PanelText, READING_RATINGS_TEXT,
    RatingButton, RatingRefused, STAR_CONDITIONS, STAR_FILTERS, Settings, StarFilter, SubmitError,
    Tab, TabAction, Tabs, ThumbGrid, UNSUPPORTED_TEXT, ViewMode, WINDOW_TITLE, apply_confirmation,
    carried_map, clamp_thumbnail_size, color_image, columns, dialog_key_action, done_lines,
    editor_key_action, editor_rating_key, editor_text, ejecting_progress_text, export_shown_text,
    files_gone, indicator_text, info_panel, label_choice_text, label_filter_text, label_name,
    list_folder, load_monitor_profile, load_settings_and_library, marked_text, metadata_neighbour,
    metadata_steps, more_lines, no_export_text, no_match_text, notice_text, other_values,
    panel_text, parse_args, position_text, preview_line, preview_summary,
    primary_monitor_profile_path, progress_text, property_label, request_cell,
    save_settings_with_library, settings_path, star_condition_text, star_filter_text, star_glyphs,
    status_line, status_text, step_allowed, step_thumbnail_size, take_wheel_steps, visible_range,
    wheel_factor, window_title,
};
use rawstride::{AdjustmentMark, adjustment_marks};
use rawstride::{
    Batch, MoveKind, MovedImage, UndoMoves, move_failed_text, move_running_text, moved_to_folders,
    moves_failed_text, nothing_to_undo_text, same_folder, target_folder, undo_failed_text,
    undone_text, worker_stopped_text,
};
use rawstride::{
    ButtonFacts, THUMB_BUTTONS, ThumbButton, button_at, button_rect, menu_items,
    preview_only_marked, thumb_button_hover_text,
};
use rawstride::{
    COLLAPSED_WIDTH, ColumnState, Command, EditorProfile, ExternalProgram, MAX_EXTERNAL_PROGRAMS,
    MENUS, MenuEntry, MenuItem, Palette, ProfileTexts, RatingKey, STATUS_TEXT_SIZE, SettingsPage,
    SettingsText, ShellAction, ShellSettings, ShellText, StartWindow, SubmenuKind, THEMES, Theme,
    Where, WindowRect, apply_profile_texts, apply_text_sizes, band_title_font, clamp_column_width,
    column_width_range, command_text, exiftool_message, external_program_limit_text, fallback_text,
    font_definitions, image_area, image_context_entries, key_action_width, key_text,
    label_column_width, mark_colour_name, menu_text, no_images_text, open_error_text, palette,
    path_resolution_error_text, pattern_error_text, prune_error_text, recovery_text,
    rect_on_a_screen, settings_save_error_text, settings_text, shell_text, start_window,
    status_line_text, submenu_text, theme_text, tidied_programs, visuals, watched_suffixes,
};
use rawstride::{
    CaptureLeftOut, CaptureSummaryText, CaptureWindow, CaptureWindowText, ReadyShift,
    SHIFT_LIST_LIMIT, ShiftImage, camera_group_text, capture_summary_text, capture_window_text,
    capturing_text, date_created_rule_text, image_files_changed_text, known_time_block_text,
    known_time_error_text, more_rows_text, no_time_count_text, out_of_range_text, parse_known_time,
    parse_shift_field, parse_zone, reading_capture_times_text, shared_sidecar_text,
    shift_count_text, shift_field_error_text, shift_parts, shift_row_text, shift_text,
    unchosen_partners_text, unsupported_count_text, zone_error_text,
};
use rawstride::{
    CaptureRead, CaptureReader, SORT_KEYS, SortFollow, SortKey, SortOrder, modified_time,
    read_order, sort_button_text, sort_direction_hover, sort_direction_text, sort_key_text,
    sorting_text,
};
use rawstride::{CaptureTime, SavedLibrary};
use rawstride::{ClippingText, clipping_state_text, clipping_text};
use rawstride::{
    ClockTime, ImportRow, ImportStep, PendingWrite, Tasks, TasksText, error_entry_text,
    errors_heading_text, import_done_text, import_route_text, importing_text, pending_write_text,
    pending_writes, tasks_text,
};
use rawstride::{Compare, Layout, compare_side_text, follow, open_indexes, sides};
use rawstride::{
    DeleteBatch, DeleteStep, delete_button_text, delete_cancel_text, delete_confirm_text,
    delete_failed_text, delete_partly_failed_text, delete_partners_text, delete_refused_text,
    delete_running_text, delete_title_text, delete_while_moving_text, deleted_text,
    deletes_failed_text, image_partners, no_rejected_text, plan_delete, ratings_not_ready_text,
    refuse_unrejected_partners, rejected_images, same_path,
};
use rawstride::{
    EditMarks, EditorFiles, Preserved, ProfileMatch, confirmed_matches, edit_marks,
    edit_marks_hover_text, first_export, hidden_exports, image_matches, read_editor_files,
    same_absolute_folder,
};
use rawstride::{EmbeddedOrientationReader, ROTATION_UNSUPPORTED_TEXT, ReaderStopped};
use rawstride::{
    ExposureButton, ExposureKeys, FixedKey, KeyAction, KeyChord, KeyMap, KeyView,
    clipping_text_with_key, error_text_with_key, exposure_button_hover, exposure_button_label,
    fixed_key, keys_path, load_key_map, menu_key, mode_label_with_key, preview_text_with_key,
    sharpen_button_label, sharpening_values_text,
};
use rawstride::{
    FILMSTRIP_CELL_WIDTH, FILMSTRIP_IMAGE_HEIGHT, FILMSTRIP_LABEL_HEIGHT, FILMSTRIP_MARGIN,
    FILMSTRIP_SPACING, PreviewText, Restore, ThumbGate, WindowBefore, clamp_offset,
    filmstrip_range, focus_point_failed_text, focus_point_none_text, hit_test, pick_line,
    preview_info_shown, preview_parts, preview_text, scroll_target, thumbnail_gate,
    toggle_preview_column, toggle_preview_hidden, zoom_value_text,
};
use rawstride::{
    FieldValues, ValueChoice, ValueList, field_values_path, load_field_values, save_field_values,
    value_choices,
};
use rawstride::{FolderWatcher, WatchEvent};
use rawstride::{
    HISTOGRAM_BINS, HistogramPanel, HistogramScale, HistogramText, histogram_panel, histogram_text,
};
use rawstride::{HistogramInspector, HistogramReader, HistogramReads};
use rawstride::{ImportPosition, ImportTabs, PlacedInFolder, with_placed};
use rawstride::{
    ImportText, failed_cell_text, hidden_done_text, hidden_progress_text, import_text,
    no_preview_text, template_changed_for_import_text, template_empty_text,
    template_not_found_text, template_read_error_text, template_reader_stopped_text,
    template_variables_text,
};
use rawstride::{
    KeyPress, KeyRefusal, KeySlot, SETTINGS_WINDOW_MIN, add_profile_suffixes,
    companion_suffixes_field, key_page_groups, key_refusal_text, keys_save_error_text,
    parse_companion_suffixes, restore_marks_defaults, restore_preview_defaults, save_key_map,
    settings_card, settings_menu_width, settings_window_size, take_key_press,
};
use rawstride::{LabValues, apply_shapes};
use rawstride::{
    OpenPlan, OpenRequest, OpenStep, StartError, explorer_failed_text, explorer_missing_text,
    image_gone_text, nothing_to_open_text, open_button_text, open_cancel_text,
    open_in_another_text, open_in_text, open_many_question_text, opened_text, plan_open,
    program_missing_text, show_in_explorer, start_failed_text, start_program, too_long_text,
    waiting_for_writes_text,
};
use rawstride::{
    Relisted, anchored_offset, folder_changed_text, folder_gone_text, inside_lexically,
    removed_by_another_program_text, top_position,
};
use rawstride::{
    SaveError, TEMPLATE_COLUMN_MIN_WIDTH, TEMPLATE_WINDOW_MIN, TemplateEvent, TemplateFieldError,
    TemplateForm, TemplateIo, TemplateItem, TemplateRefused, TemplateRow, TemplateText,
    apply_variables_text, left_column_sections, load_failed_text, metadata_window_size,
    not_loaded_lines, refused_text, save_failed_text, template_files, template_name, template_rows,
    template_text, template_window_size, templates_folder, window_template, with_xmp_extension,
};
use rawstride::{current as style_lab_current, image_area_from};
use rawstride::{reading_metadata_text, unreadable_images_text};
#[cfg(debug_assertions)]
use rawstride::{set as set_style_lab, values_text};
use rawstride_imagecheck::RawImageCheck;
use rawstride_metadata::edit::{Edit, EditOptions};
use rawstride_metadata::iim::Fallback;
use rawstride_metadata::journal::Journal;
use rawstride_metadata::read::MetadataRead;
use rawstride_metadata::template_file::{TemplateFile, TemplateFileError, TemplateRead};
use rawstride_metadata::{
    BackendFactory, DeleteError, DeleteRefusal, ExifToolFactory, MetadataWorker, PreparedDelete,
    Rating, WriteSetup, supports_rating,
};
use rawstride_render::{Textures, view_px};
use rawstride_thumbcache::{ThumbWorker, ThumbnailRequest};
use rawstride_viewcore::native::NativeBackend;
use rawstride_viewcore::{
    Channel, ClippingState, Config, ExposureMode, FocusMap, FocusState, Frame, ImageStatistics,
    Levels, PickResult, PickState, Sharpening, Source, Status, ViewCore, WbMode, WbPreset,
    WhiteBalanceState, Zoom, shadows,
};

mod camera_data;
mod camera_data_text;
mod capture_summary;
mod focus_point;
mod inspector;
mod inspector_text;
mod metadata;

use capture_summary::{
    CaptureEnd, CaptureSummary, apply_to_marked_enabled, capture_end, summary_waits_for_delete,
};
use focus_point::{FocusAnswer, FocusShape, focus_shape};

/// Width of the narrow star-condition list ("≥", "=", "≤", ADR 0014 §5.2, amendment 1).
const CONDITION_COMBO_WIDTH: f32 = 40.0;
const GRID_SPACING: f32 = 8.0;
const GRID_LABEL_HEIGHT: f32 = 18.0;
/// The compare's frames of the held and the current image (ADR 0014 §5.1: the label blue, which
/// is also the dark theme's accent, ADR 0017 §2.5). A cell's frames and fill come from
/// `image_area_from` (T378).
const MARKED_BLUE: egui::Color32 = image_area::MARKED;
/// The folder dialog's starting folder as text when there is none (not shown; `pick_folder` then
/// starts in the open tab's folder).
const NO_FOLDER_TEXT: &str = "";
/// How long the image check waits for the view core to close the RAW sessions of a file (T91).
const RELEASE_TIMEOUT: Duration = Duration::from_secs(5);
/// The number of ExifTool write processes of the metadata worker and of the import's template
/// (ADR 0007 §9.6 point 2, Q18): four, fixed by the owner on 2026-11-22 after T267's measurement
/// (T268).
const WRITE_PROCESSES: usize = 4;
/// How often a frame is asked for while the metadata worker has not yet tried to start ExifTool,
/// so the message about it is not left waiting for the next input (T101).
const EXIFTOOL_CHECK_INTERVAL: Duration = Duration::from_millis(200);
/// The space between two rows of the metadata window.
const PANEL_ROW_SPACING: f32 = 6.0;
/// The space above and below the metadata window's buttons.
const WINDOW_BUTTON_SPACING: f32 = 4.0;
/// How dark the program behind the metadata window is drawn while the window holds it (D16).
const BACKDROP: egui::Color32 = egui::Color32::from_black_alpha(60);
/// How often a frame is asked for while the metadata window waits for the worker.
const WINDOW_POLL_INTERVAL: Duration = Duration::from_millis(100);
/// How often a frame is requested while an update check is running (T432).
const UPDATE_POLL_INTERVAL: Duration = Duration::from_millis(250);
/// The fixed width of the About and Check for Updates windows, where long sentences wrap.
const ABOUT_WINDOW_WIDTH: f32 = 440.0;
/// How often a frame is asked for while a batch of moves or an undo runs (ADR 0017 U9b, T174).
const MOVE_POLL_INTERVAL: Duration = Duration::from_millis(50);
/// The widest the confirmation of a delete to the Recycle Bin grows; its texts wrap within it
/// (ADR 0018 B4, T189).
const DELETE_WINDOW_WIDTH: f32 = 420.0;
/// The widest the question of "Open in {name}" above 100 images grows; its text wraps within it
/// (ADR 0019 §2.5, T202).
const OPEN_WINDOW_WIDTH: f32 = 420.0;
/// How often a frame is asked for while capture times are being read for the sort (T138).
const CAPTURE_POLL_INTERVAL: Duration = Duration::from_millis(50);
/// How long an import with "Eject" waits for the watches on the card's drive to end before it
/// starts anyway (ADR 0026 §3.2, T248); the window is blocked meanwhile, once per import.
const EJECT_WATCH_WAIT: Duration = Duration::from_secs(2);
/// The space around the line at the top of a side of the compare, and the plate behind it (T153).
const SIDE_TEXT_MARGIN: f32 = 6.0;
const SIDE_TEXT_PLATE: egui::Color32 = egui::Color32::from_black_alpha(170);
const FOCUS_POINT_STROKE_PX: f32 = 2.0;
/// The side of the square drawn for a focus point without a size, in screen points (ADR 0027
/// W9-Q4, changed at W9a's hand check, 2026-11-29).
const FOCUS_SPOT_SIDE: f32 = 24.0;
/// The dashed frame of the held image's cell in the filmstrip (U6-Q10, T153): how far inside the
/// cell it is drawn (inside the current cell's frame), and its dashes and gaps.
const HELD_FRAME_INSET: f32 = 4.0;
const HELD_FRAME_DASH: f32 = 6.0;
const HELD_FRAME_GAP: f32 = 4.0;
/// How many frames the window state is not taken after the preview closed, at most, while the
/// system has not yet reported the window out of the preview's full screen (T111).
const WINDOW_SETTLE_FRAMES: u32 = 30;

/// The image the metadata window opens for (ADR 0007 I10n, D16, T107), as the metadata cache keys
/// it (`cwd` resolves a relative path): the active tab's current image when it is shown. With two
/// or more images marked, in the contact sheet or the preview (ADR 0017 U12c-Q1, T126), the
/// current image when it is marked, else the first marked image in the shown order.
fn metadata_subject(tab: Option<&Tab>, cwd: Option<&Path>) -> Option<PathBuf> {
    let tab = tab?;
    let marked = tab.selection.marked_in(&tab.visible);
    let index = if marked.len() > 1 && !marked.contains(&tab.current) {
        *marked.first()?
    } else {
        tab.position().map(|_| tab.current)?
    };
    let path = tab.files.get(index)?;
    Some(match cwd {
        Some(cwd) => resolve_path(cwd, path),
        None => path.clone(),
    })
}

/// The marked images of the active tab in the shown order, as the metadata cache keys them, when
/// two or more are marked (ADR 0017 U12c-Q1, T126); empty otherwise. Kinds without metadata
/// support are included: "Apply to All Marked" names them as skipped.
fn marked_subjects(tab: Option<&Tab>, cwd: Option<&Path>) -> Vec<PathBuf> {
    let Some(tab) = tab else {
        return Vec::new();
    };
    let marked = tab.selection.marked_in(&tab.visible);
    if marked.len() < 2 {
        return Vec::new();
    }
    marked
        .iter()
        .filter_map(|&index| tab.files.get(index))
        .map(|path| match cwd {
            Some(cwd) => resolve_path(cwd, path),
            None => path.clone(),
        })
        .collect()
}

/// Whether "Apply to {n} Marked" can be used for the form of the window on `path` (U12c-Q2,
/// T126, review): two or more images marked, the window's image one of them (Previous / Next can
/// move the window to an image that is not marked), no field error, and something to write to
/// the other images: a changed field, or a list field's added or removed entries as an
/// `Edit::Entries` (U12d-Q1, T180); not only a chosen conflict value, an emptied copyright field
/// or removed Creator entries, which stay on the window's image (U12d-Q2), nor a list field
/// whose entries were only reordered; the other images would otherwise get a write without
/// edits.
fn apply_allowed(form: &EditorForm, path: &Path, marked: &[PathBuf]) -> bool {
    marked.len() > 1
        && marked.iter().any(|image| image.as_path() == path)
        && form
            .batch_edits()
            .is_ok_and(|batch| !batch.others.is_empty())
}

/// "Apply to All Marked" as the confirmation asked it (U12c-Q3, U12c-Q4, T126): the edits of the
/// window's image, the other marked images with metadata support and their edits, and the lines
/// of the question.
struct ApplyPlan {
    this_image: Vec<Edit>,
    others: Vec<(PathBuf, Vec<Edit>)>,
    lines: Vec<String>,
}

impl ApplyPlan {
    /// The plan for the form of the window on `path` with `marked` (the marked images, shown
    /// order); every other marked image with metadata support gets the changed fields (a list
    /// field as an `Edit::Entries` of its added and removed entries, U12d-Q1, T180), the kinds
    /// without support are counted as skipped. The field errors when a field has one.
    fn new(
        form: &EditorForm,
        path: &Path,
        marked: &[PathBuf],
    ) -> Result<ApplyPlan, Vec<(EditorField, String)>> {
        let batch = form.batch_edits()?;
        let others: Vec<(PathBuf, Vec<Edit>)> = marked
            .iter()
            .filter(|other| other.as_path() != path && supports_rating(other))
            .map(|other| (other.clone(), batch.others.clone()))
            .collect();
        let skipped = marked
            .iter()
            .filter(|other| !supports_rating(other))
            .count();
        let lines = apply_confirmation(&batch, others.len() + 1, skipped);
        Ok(ApplyPlan {
            this_image: batch.this_image,
            others,
            lines,
        })
    }
}

/// The inspector's image (ADR 0017 §2.1, §2.2, T110): the active tab's current image when it is
/// shown, as the metadata cache keys it (`cwd` resolves a relative path). In the contact sheet it
/// is the current cell also when several images are marked.
fn inspector_subject(tab: Option<&Tab>, cwd: Option<&Path>) -> Option<PathBuf> {
    let tab = tab?;
    let path = tab.position().and_then(|_| tab.files.get(tab.current))?;
    Some(match cwd {
        Some(cwd) => resolve_path(cwd, path),
        None => path.clone(),
    })
}

/// The status bar's content (ADR 0017 §2.1, T109): made while the central area is drawn, shown
/// by the bottom panel. A change asks for one more frame, so the bar is never left a frame behind.
#[derive(Clone, Debug, Default, PartialEq)]
struct StatusBar {
    line: String,
    /// The RAW/JPEG control's text in the loupe (G4: a key and a control), with the key map's
    /// key (T280).
    mode: Option<String>,
    /// The button "USM" beside it (ADR 0027 W3-Q5, T323).
    sharpen: Option<SharpenButton>,
    exposure: Option<ExposureButtons>,
}

/// The button that turns sharpening on and off (ADR 0027 W3-Q5, T323).
#[derive(Clone, Debug, PartialEq)]
struct SharpenButton {
    text: String,
    /// Sharpening is on: the button is drawn selected.
    on: bool,
    hover: String,
}

/// The exposure controls after USM in the loupe (ADR 0027 W5, T339).
#[derive(Clone, Debug, PartialEq)]
struct ExposureButtons {
    auto_on: bool,
    enabled: bool,
    hovers: [String; 3],
}

fn exposure_buttons(
    mode: ExposureMode,
    enabled: bool,
    [darker, auto, brighter]: [Option<KeyChord>; 3],
) -> ExposureButtons {
    ExposureButtons {
        auto_on: mode == ExposureMode::Auto,
        enabled,
        hovers: [
            exposure_button_hover(ExposureButton::Darker, darker),
            exposure_button_hover(ExposureButton::Auto, auto),
            exposure_button_hover(ExposureButton::Brighter, brighter),
        ],
    }
}

/// What a key of the key map changed that the key loop goes on with (T280).
#[derive(Debug, Default)]
struct KeyDone {
    /// The contact sheet's scroll target, when the key set one.
    scroll_to: Option<Option<usize>>,
    /// The import dialog was opened: it takes the frame's remaining keys.
    import_opened: bool,
}

/// `fixed_key`, but none while a text field has the keyboard or in the frame the search box
/// gave it up on Enter or Escape (ADR 0022 S3, T342 point 2).
fn fixed_image_key(chord: KeyChord, view: KeyView, keyboard_taken: bool) -> Option<FixedKey> {
    if keyboard_taken {
        return None;
    }
    fixed_key(chord, view)
}

/// The pause after the last change in the search box before its text is applied (S3-Q1).
const SEARCH_DELAY: Duration = Duration::from_millis(300);

/// Whether the search box's text is applied now: at once on Enter or Escape, otherwise once
/// `SEARCH_DELAY` has passed since the last change.
fn search_apply_due(edited_at: Option<Instant>, now: Instant, took_key: bool) -> bool {
    took_key || edited_at.is_some_and(|edited_at| now.duration_since(edited_at) >= SEARCH_DELAY)
}

/// What the search box shows: the active tab's index and folder, the number of tabs and the
/// search last applied or loaded. A difference makes the box load the tab's search (T342).
struct SearchTab {
    index: usize,
    folder: Option<PathBuf>,
    count: usize,
    applied: String,
}

/// Sets the active tab's search. Returns false, changing nothing, when it already is `text`.
fn set_tab_search(tabs: &mut Tabs, text: &str) -> bool {
    let Some(tab) = tabs
        .active_mut()
        .filter(|tab| tab.meta_filter.search() != text)
    else {
        return false;
    };
    tab.meta_filter.set_search(text);
    true
}

/// Sets the active tab's filter rows (ADR 0022 S4-Q1), keeping its search; false, changing
/// nothing, without a tab or when the rows are already these. The caller refilters.
fn set_tab_rows(tabs: &mut Tabs, rows: Vec<Row>) -> bool {
    let Some(tab) = tabs
        .active_mut()
        .filter(|tab| tab.meta_filter.rows() != rows)
    else {
        return false;
    };
    tab.meta_filter.set_rows(rows);
    true
}

/// The open "Filter…" window (ADR 0022 S4, T344): the rows being edited, the index and folder of
/// the tab it was opened for, and Escape seen by the key loop (closes as Cancel).
struct FilterWindowState {
    draft: FilterDraft,
    index: usize,
    folder: Option<PathBuf>,
    escape: bool,
}

struct CaptureDialog {
    window: CaptureWindow,
    index: usize,
    folder: Option<PathBuf>,
    focus_cancel: bool,
    escape: bool,
}

impl CaptureDialog {
    fn tab_matches(&self, tabs: &Tabs) -> bool {
        tabs.active_index() == self.index
            && tabs.active().is_some_and(|tab| tab.folder == self.folder)
    }

    fn refresh(&mut self, tab: &Tab) {
        let listed: HashSet<_> = tab.files.iter().map(PathBuf::as_path).collect();
        self.window.refresh(&tab.files, |path| {
            if !listed.contains(path) {
                return None;
            }
            let camera = tab.filter_values.camera(path);
            let (make, model, serial_number) = camera.unwrap_or_default();
            Some(ShiftImage {
                path: path.to_owned(),
                // The camera can be gone while the embedded time is kept (Reload Folder).
                read: tab.capture.is_read(path) && camera.is_some(),
                time: tab.capture.get(path).cloned(),
                make: make.map(str::to_owned),
                model: model.map(str::to_owned),
                serial_number: serial_number.map(str::to_owned),
            })
        });
    }
}

/// The images of `chosen` to ask the capture reader for when the capture-time window opens: the
/// embedded time not read or the camera not kept, except those in flight (T388).
fn capture_window_requests(
    tab: &Tab,
    chosen: &[PathBuf],
    in_flight: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    chosen
        .iter()
        .filter(|path| {
            !in_flight.contains(*path)
                && (!tab.capture.embedded_read(path) || tab.filter_values.camera(path).is_none())
        })
        .cloned()
        .collect()
}

/// Whether the filter window opens (an active tab, no dialog), and whether the preview goes back
/// to the contact sheet first, as `focus_search` (S4-Q2).
fn filter_window_opening(active: bool, dialog: bool, preview: bool) -> (bool, bool) {
    let open = active && !dialog;
    (open, open && preview)
}

/// Whether the active tab is still the one the filter window was opened for (same index and
/// folder); otherwise the window closes as Cancel and OK changes nothing.
fn filter_window_tab_matches(window: &FilterWindowState, tabs: &Tabs) -> bool {
    tabs.active_index() == window.index
        && tabs.active().is_some_and(|tab| tab.folder == window.folder)
}

/// A click on the status bar's update notice, acted on after the bar is drawn (T432).
enum NoticeClick {
    /// Release Page: open the release page.
    OpenPage,
    /// ×: hide the notice until the next check.
    Hide,
}

/// A choice in View ▸ Filter: a star or label filter, Show All, which also empties the search
/// (S3-Q9) and removes the rows (S4-Q11), or "Filter…", which opens the filter window (S4-Q2).
enum FilterMenuChoice {
    Filter(Filter),
    ShowAll,
    Window,
}

impl FilterMenuChoice {
    /// The filter to apply, and the search to apply after it (`Some("")` for Show All).
    fn filter_and_search(self, current: Filter) -> (Filter, Option<&'static str>) {
        match self {
            Self::Filter(filter) => (filter, None),
            Self::Window => (current, None),
            Self::ShowAll => (
                Filter {
                    stars: StarFilter::All,
                    label: LabelFilter::all(),
                    ..current
                },
                Some(""),
            ),
        }
    }
}

/// The view action of a fixed key of the preview (U8-Q1): the steps and `=`. `None` for the
/// contact sheet's fixed keys, closing the preview and `Taken`.
fn fixed_view_action(fixed: FixedKey) -> Option<Action> {
    match fixed {
        FixedKey::NextImage => Some(Action::Next),
        FixedKey::PreviousImage => Some(Action::Previous),
        FixedKey::FirstImage => Some(Action::First),
        FixedKey::LastImage => Some(Action::Last),
        FixedKey::ZoomIn => Some(Action::ZoomStep(1)),
        FixedKey::Navigate(_)
        | FixedKey::Extend(_)
        | FixedKey::OpenPreview
        | FixedKey::ClearMarking
        | FixedKey::NextTab
        | FixedKey::PreviousTab
        | FixedKey::ClosePreview
        | FixedKey::Taken => None,
    }
}

/// egui's theme for one of RawStride's.
fn egui_theme(theme: Theme) -> egui::Theme {
    match theme {
        Theme::Dark => egui::Theme::Dark,
        Theme::Light => egui::Theme::Light,
    }
}

/// The Style Lab (ADR 0017 §6.8, U18, T378), in a debug build only: `Ctrl+Shift+F12` opens and
/// closes it. Its controls change the look while the program runs; nothing is saved. Its labels
/// are not user texts (rule 13 does not apply, owner 2026-11-29): the window is never in a
/// release build.
#[cfg(debug_assertions)]
fn draw_style_lab(ctx: &egui::Context) {
    let open_id = egui::Id::unique("style-lab-open");
    let pressed = ctx.input_mut(|input| {
        input.consume_key(
            egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
            egui::Key::F12,
        )
    });
    let was_open = ctx
        .data(|data| data.get_temp::<bool>(open_id))
        .unwrap_or(false);
    let mut open = was_open != pressed;
    if !open {
        if was_open {
            ctx.data_mut(|data| data.insert_temp(open_id, false));
        }
        return;
    }
    let mut values = style_lab_current().unwrap_or_default();
    let before = values;
    let mut reset = false;
    egui::Window::new("Style Lab")
        .open(&mut open)
        .resizable(true)
        .vscroll(true)
        .default_height(600.0)
        .show(ctx, |ui| {
            for (section, palette) in [("Dark", &mut values.dark), ("Light", &mut values.light)] {
                ui.heading(section);
                let Palette {
                    panel,
                    card,
                    extreme,
                    inactive,
                    hovered,
                    active,
                    text,
                    weak_text,
                    border,
                    field_border,
                    folder_icon,
                    accent,
                    selection,
                    selection_text,
                    warning,
                    error,
                } = palette;
                let fields = [
                    ("panel", panel),
                    ("card", card),
                    ("extreme", extreme),
                    ("inactive", inactive),
                    ("hovered", hovered),
                    ("active", active),
                    ("text", text),
                    ("weak_text", weak_text),
                    ("border", border),
                    ("field_border", field_border),
                    ("folder_icon", folder_icon),
                    ("accent", accent),
                    ("selection", selection),
                    ("selection_text", selection_text),
                    ("warning", warning),
                    ("error", error),
                ];
                style_lab_colours(ui, section, fields);
            }
            ui.heading("Image area");
            let image_area::ImageAreaColours {
                background,
                cell,
                cell_hovered,
                marked,
                marked_fill,
            } = &mut values.image;
            style_lab_colours(
                ui,
                "Image area",
                [
                    ("background", background),
                    ("cell", cell),
                    ("cell_hovered", cell_hovered),
                    ("marked", marked),
                    ("marked_fill", marked_fill),
                ],
            );
            ui.heading("Shapes");
            ui.add(egui::Slider::new(&mut values.corner_radius, 0..=12).text("corner_radius"));
            ui.add(egui::Slider::new(&mut values.border_width, 0.0..=2.0).text("border_width"));
            ui.add(egui::Slider::new(&mut values.marked_width, 1.0..=6.0).text("marked_width"));
            ui.heading("Spacing");
            ui.add(
                egui::Slider::new(&mut values.item_spacing.x, 0.0..=16.0).text("item_spacing.x"),
            );
            ui.add(
                egui::Slider::new(&mut values.item_spacing.y, 0.0..=16.0).text("item_spacing.y"),
            );
            ui.add(
                egui::Slider::new(&mut values.button_padding.x, 0.0..=16.0)
                    .text("button_padding.x"),
            );
            ui.add(
                egui::Slider::new(&mut values.button_padding.y, 0.0..=16.0)
                    .text("button_padding.y"),
            );
            ui.separator();
            // Named here, not passed straight to `button(`: the window's labels are literals of
            // this function only (T378 point 8), and the check of the drawing code stays as it is.
            let (copy_values, reset_label) = ("Copy Values", "Reset");
            ui.horizontal(|ui| {
                if ui.button(copy_values).clicked() {
                    ui.ctx().copy_text(values_text(&values));
                }
                if ui.button(reset_label).clicked() {
                    reset = true;
                }
            });
        });
    ctx.data_mut(|data| data.insert_temp(open_id, open));
    if reset {
        set_style_lab(None);
        restyle_for_lab(ctx, &LabValues::default());
    } else if values != before {
        set_style_lab(Some(values));
        restyle_for_lab(ctx, &values);
    }
}

/// One colour button per `(name, colour)`, labelled with the name, in a grid of two columns.
#[cfg(debug_assertions)]
fn style_lab_colours<'a>(
    ui: &mut egui::Ui,
    grid: &str,
    fields: impl IntoIterator<Item = (&'static str, &'a mut egui::Color32)>,
) {
    egui::Grid::new(("style-lab", grid))
        .num_columns(2)
        .show(ui, |ui| {
            for (name, colour) in fields {
                ui.label(name);
                ui.color_edit_button_srgba(colour);
                ui.end_row();
            }
        });
}

/// Both themes' visuals built again (through `palette`, which reads the lab), then the text sizes
/// and `lab`'s shapes and spacing, after `set_visuals_of` replaced the visuals (T378).
#[cfg(debug_assertions)]
fn restyle_for_lab(ctx: &egui::Context, lab: &LabValues) {
    ctx.set_visuals_of(egui::Theme::Dark, visuals(Theme::Dark));
    ctx.set_visuals_of(egui::Theme::Light, visuals(Theme::Light));
    ctx.all_styles_mut(|style| {
        apply_text_sizes(style);
        apply_shapes(style, lab);
    });
    ctx.request_repaint();
}

/// What the metadata window says above its buttons (T105, T107).
#[derive(Debug, PartialEq)]
enum EditorStatus {
    Idle,
    /// "Sparat." and the notice texts of the write.
    Saved(Vec<String>),
    /// The summary of "Apply to All Marked" (U12c-Q6, T126), each line as
    /// `BatchSummary::status_lines` gives it, and a failed read after the batch; the lines marked
    /// as errors are drawn in the error colour (T290).
    Batch(Vec<StatusLine>),
    /// A failed write, or a failed read after a write; the whole text.
    Failed(String),
    /// Load Template… or Save as Template… (ADR 0017 U13-Q22, T301): the lines of the load's or
    /// the save's answer, or of a refused save, each in the error colour when it is an error.
    Template(Vec<StatusLine>),
}

/// The status when OK, Save and Next, Save or "Apply to {n} Marked" wrote nothing because of
/// field errors (U11c-Q9, T181): the fields of `errors` in their order and the structure lists
/// `lists` that have an error.
fn not_saved_status(errors: &[(EditorField, String)], lists: Vec<&'static str>) -> EditorStatus {
    let fields = errors.iter().map(|(field, _)| *field).collect();
    EditorStatus::Failed(editor_text(&EditorText::NotSaved { fields, lists }))
}

/// The read the form was filled from and the form.
struct FormState {
    /// The warnings are checked against it, and the read-only sections show it.
    read: MetadataRead,
    form: EditorForm,
}

/// What the metadata window holds.
enum WindowBody {
    /// The read is not back yet.
    Loading,
    /// The read failed; holds the reason.
    ReadError(String),
    Form(Box<FormState>),
}

/// What takes the metadata window away from its image (ADR 0017 §2.3.1, T112).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowLeave {
    /// "Föregående" (`forward` false) or "Nästa" / "Spara och nästa" (`forward` true).
    Move { forward: bool },
    /// OK, Escape or the window's "Avbryt".
    Close,
}

/// The answer to "Spara ändringarna?" (U12-Q4), or what "Spara och nästa" and OK do (`Save`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SaveAnswer {
    Save,
    Discard,
    Cancel,
}

/// How the window's write of its edits ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WriteOutcome {
    /// Written without notices.
    Success,
    /// Written, with notices to show (§2.3.1, U12-Q5).
    Notices,
    /// The write failed or could not be sent.
    Failure,
    /// A field has an error: nothing was written.
    FieldErrors,
}

/// What the metadata window does about a move or a close (§2.3.1, U12-Q4, U12-Q5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LeaveDecision {
    /// The move or the close is done.
    Leave,
    /// The edits are written first; the decision follows from how the write ends.
    Write,
    /// The window stays on the image with the edits kept.
    StayWithEdits,
    /// The window stays on the image, refilled from the new read, showing "Sparat." and the
    /// notices; the next press of a move moves on.
    StayShowingNotices,
}

/// The decision of a move or a close of the metadata window (ADR 0017 §2.3.1, U12-Q4, U12-Q5,
/// T112): `has_edits` whether the form holds unsaved edits, `answer` the answer to "Spara
/// ändringarna?" (or `Save` for "Spara och nästa"), `outcome` how the write ended, `None` while
/// no write has been done. Without edits the move or the close is done at once.
fn leave_decision(
    has_edits: bool,
    answer: SaveAnswer,
    outcome: Option<WriteOutcome>,
) -> LeaveDecision {
    if !has_edits {
        return LeaveDecision::Leave;
    }
    match (answer, outcome) {
        (SaveAnswer::Discard, _) | (SaveAnswer::Save, Some(WriteOutcome::Success)) => {
            LeaveDecision::Leave
        }
        (SaveAnswer::Cancel, _)
        | (SaveAnswer::Save, Some(WriteOutcome::Failure | WriteOutcome::FieldErrors)) => {
            LeaveDecision::StayWithEdits
        }
        (SaveAnswer::Save, None) => LeaveDecision::Write,
        (SaveAnswer::Save, Some(WriteOutcome::Notices)) => LeaveDecision::StayShowingNotices,
    }
}

/// What the active tab does about ratings chosen in the metadata window (ADR 0017 U10c-Q4, T124).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowRefilter {
    /// Nothing is refiltered: nothing was rated in the window, or the window stays on its image.
    Nothing,
    /// The window moved to file `index`, found in the visible list as it was: the tab is
    /// refiltered keeping it.
    KeepNeighbour(usize),
    /// The window closed: the tab is refiltered as after a rating key in the contact sheet.
    AsAfterKey,
}

/// The top-left corner the metadata window opens at (T131): its centre on the centre of
/// `image_area` (the main window's central panel), then moved inside `screen` (the program
/// window) as far as it fits. A window larger than `screen` keeps its top-left corner inside, so
/// its title bar is never above the program window's top edge.
fn metadata_window_position(
    image_area: egui::Rect,
    window_size: egui::Vec2,
    screen: egui::Rect,
) -> egui::Pos2 {
    let centred = image_area.center() - window_size / 2.0;
    // The far edges first, then the near ones, so the near ones win when it does not fit.
    let x = centred
        .x
        .min(screen.max.x - window_size.x)
        .max(screen.min.x);
    let y = centred
        .y
        .min(screen.max.y - window_size.y)
        .max(screen.min.y);
    egui::pos2(x, y)
}

/// The refilter of the active tab when the metadata window leaves its image (ADR 0017 U10c-Q4,
/// T124). A rating chosen in the window does not refilter the tab at once, so the window's image
/// stays in the visible list and "Previous" / "Next" have something to start from. `rated`: a
/// rating or label was chosen in the window on its image; `leave`: the move or close done, `None`
/// while the window stays; `neighbour`: the file index the move found in the visible list before
/// any refilter, `None` when the move found nothing (the window stays).
fn window_refilter(
    rated: bool,
    leave: Option<WindowLeave>,
    neighbour: Option<usize>,
) -> WindowRefilter {
    match (rated, leave, neighbour) {
        (false, _, _) | (true, None, _) | (true, Some(WindowLeave::Move { .. }), None) => {
            WindowRefilter::Nothing
        }
        (true, Some(WindowLeave::Move { .. }), Some(index)) => WindowRefilter::KeepNeighbour(index),
        (true, Some(WindowLeave::Close), _) => WindowRefilter::AsAfterKey,
    }
}

/// The metadata window (ADR 0007 I10n, D16, T107): one image's metadata seen and edited in one
/// floating window. It replaces the info panel of T103 and the editor window of T105. Since T112
/// (ADR 0017 §2.3.1) it is not locked to its image: "Föregående", "Nästa" and "Spara och nästa"
/// move it over the shown images that have metadata support.
struct MetadataWindow {
    /// The image, as the metadata cache keys it.
    path: PathBuf,
    file: String,
    body: WindowBody,
    /// The field errors of the last write asked for.
    errors: Vec<(EditorField, String)>,
    status: EditorStatus,
    /// "Spara ändringarna?" is shown for this move or close (unsaved edits, U12-Q4).
    question: Option<WindowLeave>,
    /// The move or close done once the window's write has succeeded without notices (OK, "Spara"
    /// in the question, "Spara och nästa").
    after_save: Option<WindowLeave>,
    /// Escape was pressed this frame; the keys are read before the window is drawn.
    escape: bool,
    /// The window's write succeeded with notices: the read after it refills the form.
    expect_reload: bool,
    /// A rating or label was chosen in the window on this image (T124): the tab is refiltered
    /// when the window moves or closes (`window_refilter`).
    rated: bool,
    /// The marked images of the active tab when the window opened, two or more, in the shown
    /// order (U12c-Q1, T126); empty with one or none. The marking does not change while the
    /// window is open, so this is kept when it moves.
    marked: Vec<PathBuf>,
    /// The confirmation of "Apply to All Marked" is shown with this plan (U12c-Q4, T126).
    apply_question: Option<ApplyPlan>,
    /// The open "▼" list of recent and own values (ADR 0017 U12a-Q5, T141), if any.
    value_list: Option<ValueList>,
    /// Escape was pressed this frame while the "▼" list was open: it closes only the list.
    value_list_escape: bool,
    /// What the write sent (OK, "Save and Next", "Apply to All Marked") puts in the fields with a
    /// "▼" (U12a-Q2, T141); moved to `recorded` when it succeeds.
    written: Vec<(EditorField, Vec<String>)>,
    /// The values of a write that succeeded, not yet added to the recent values.
    recorded: Vec<(EditorField, Vec<String>)>,
    /// The id of the Load Template… or Save as Template… sent to the template thread whose answer
    /// is waited for (ADR 0017 U13-Q22, T301). While it is set the form and every button but
    /// Cancel are greyed and the window's keys do nothing; Cancel and Escape still close the
    /// window, and the late answer is then dropped.
    template_waiting: Option<u64>,
    /// Each shown section's height in points as drawn in the last frame, in one column or two:
    /// the split between the two columns follows it (ADR 0017 U10b-Q10, T304).
    section_heights: HashMap<EditorSection, f32>,
}

impl MetadataWindow {
    fn new(path: PathBuf, marked: Vec<PathBuf>) -> Self {
        let file = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        Self {
            path,
            file,
            body: WindowBody::Loading,
            errors: Vec::new(),
            status: EditorStatus::Idle,
            question: None,
            after_save: None,
            escape: false,
            expect_reload: false,
            rated: false,
            marked,
            apply_question: None,
            value_list: None,
            value_list_escape: false,
            written: Vec::new(),
            recorded: Vec::new(),
            template_waiting: None,
            section_heights: HashMap::new(),
        }
    }

    /// The template thread's answer `event` to the window's Load Template… or Save as Template…
    /// (ADR 0017 U13-Q7, U13-Q23, T301). An answer to another request is given back unchanged. A
    /// read file goes into the form as unsaved edits (`EditorForm::load_template` with `layout`)
    /// and the status names what was not loaded; a save does not change the form.
    fn template_answer(
        &mut self,
        event: TemplateEvent,
        layout: &EditorLayout,
    ) -> Option<TemplateEvent> {
        let id = match &event {
            TemplateEvent::Loaded { id, .. } | TemplateEvent::Saved { id, .. } => *id,
        };
        if self.template_waiting != Some(id) {
            return Some(event);
        }
        self.template_waiting = None;
        let lines = match &event {
            TemplateEvent::Loaded {
                path,
                result: Ok(read),
                ..
            } => match &mut self.body {
                WindowBody::Form(state) => {
                    let not_loaded = state.form.load_template(&read.template, layout);
                    window_load_status(path, read, &not_loaded)
                }
                // The form is always shown when Load Template… can be pressed.
                WindowBody::Loading | WindowBody::ReadError(_) => return None,
            },
            TemplateEvent::Loaded {
                path,
                result: Err(error),
                ..
            } => vec![error_line(load_failed_text(&file_name_text(path), error))],
            TemplateEvent::Saved { path, result, .. } => window_save_status(path, Some(result)),
        };
        self.status = EditorStatus::Template(lines);
        None
    }

    /// Save as Template… refused by `window_template` (U13-Q25, T301), shown as OK shows field
    /// errors: each field's error under it and the status naming the fields and lists; nothing to
    /// save and an unreadable variable as a line of their own in the error colour.
    fn template_refused(&mut self, refused: &TemplateRefused) {
        match refused {
            TemplateRefused::FieldErrors(errors) => {
                let (fields, lists) = refused_field_errors(errors);
                self.status = not_saved_status(&fields, lists);
                self.errors = fields;
            }
            TemplateRefused::Empty => {
                self.status = EditorStatus::Template(vec![error_line(editor_text(
                    &EditorText::TemplateEmpty,
                ))]);
            }
            TemplateRefused::Variables(reason) => {
                self.status = EditorStatus::Template(vec![error_line(editor_text(
                    &EditorText::TemplateVariables {
                        reason: reason.clone(),
                    },
                ))]);
            }
        }
    }

    /// Whether the form holds edits that are not saved (a field with an error counts).
    fn has_unsaved_edits(&self) -> bool {
        match &self.body {
            WindowBody::Form(state) => state.form.edits().map_or(true, |edits| !edits.is_empty()),
            WindowBody::Loading | WindowBody::ReadError(_) => false,
        }
    }

    /// Fills the form from `read`.
    fn fill(&mut self, read: MetadataRead) {
        self.body = WindowBody::Form(Box::new(FormState {
            form: EditorForm::from_read(&read),
            read,
        }));
        self.errors.clear();
    }

    /// A result of the window's read. The first one fills the form or shows the error. A later
    /// one (RawStride wrote to the image) refills the form only when it holds no edits and no
    /// write runs (`locked`); otherwise the form keeps the read its edits were made against.
    fn read_arrived(&mut self, result: Result<MetadataRead, String>, locked: bool) {
        let has_form = matches!(self.body, WindowBody::Form(_));
        match result {
            Ok(read) if !has_form || (!locked && !self.has_unsaved_edits()) => self.fill(read),
            Err(error) if !has_form => self.body = WindowBody::ReadError(error),
            Ok(_) | Err(_) => {}
        }
    }

    /// Applies what the metadata cache says about the window's write. The move or close to do
    /// when a write without notices succeeded (`after_save`; a close if none was asked for).
    fn apply(&mut self, event: EditorEvent) -> Option<WindowLeave> {
        match event {
            EditorEvent::Saved { path, notices } if path == self.path => {
                // The values written become recent values (U12a-Q2, T141), notices or not.
                self.recorded.append(&mut self.written);
                let outcome = if notices.is_empty() {
                    WriteOutcome::Success
                } else {
                    WriteOutcome::Notices
                };
                let then = self.after_save.take();
                match leave_decision(true, SaveAnswer::Save, Some(outcome)) {
                    LeaveDecision::Leave => return Some(then.unwrap_or(WindowLeave::Close)),
                    LeaveDecision::Write
                    | LeaveDecision::StayWithEdits
                    | LeaveDecision::StayShowingNotices => {}
                }
                // The asked-for move is not done; the next press of a move moves on (U12-Q5).
                self.status = EditorStatus::Saved(notices.iter().map(notice_text).collect());
                self.expect_reload = true;
            }
            EditorEvent::Failed { path, message } if path == self.path => {
                // The window stays on the image with the edits kept (§2.3.1).
                self.after_save = None;
                self.written.clear();
                self.status = EditorStatus::Failed(message);
            }
            EditorEvent::Reloaded { path, result } if path == self.path && self.expect_reload => {
                self.expect_reload = false;
                match result {
                    Ok(read) => self.fill(read),
                    // After a batch the summary stays, with the read's error under it.
                    Err(error) => match &mut self.status {
                        EditorStatus::Batch(lines) => {
                            lines.push(StatusLine {
                                text: panel_text(&PanelText::ReadError(error)),
                                error: true,
                            });
                        }
                        _ => {
                            self.status =
                                EditorStatus::Failed(panel_text(&PanelText::ReadError(error)));
                        }
                    },
                }
            }
            // Every write of "Apply to All Marked" answered (U12c-Q6, T126): the summary is
            // shown and the read of the window's image after it refills the form.
            EditorEvent::BatchDone(summary) => {
                // Every image got the changed fields: when any write succeeded, they were used
                // (U12a-Q2, T141).
                if summary.written > 0 {
                    self.recorded.append(&mut self.written);
                } else {
                    self.written.clear();
                }
                self.status = EditorStatus::Batch(summary.status_lines());
                self.expect_reload = true;
            }
            EditorEvent::Saved { .. }
            | EditorEvent::Failed { .. }
            | EditorEvent::Reloaded { .. } => {}
        }
        None
    }
}

/// What an answer of the template thread did to the template window (T293).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Answered {
    /// The file at the path was loaded into the form.
    Loaded(PathBuf),
    /// The template was saved at the path; in a window opened from the import dialog it becomes
    /// the import's template (`saved_sets_import_template`, T295).
    Saved(PathBuf),
    /// The load or the save failed; the status line says why.
    Failed,
}

/// The template window (ADR 0017 U13, part U13c, U13-Q2–U13-Q4, U13-Q12, U13-Q13, U13-Q15,
/// T293): a metadata template filled in, saved as an XMP file and loaded from one. Modal like the
/// metadata window; at most one.
struct TemplateWindow {
    /// The form with its check and + boxes (T291).
    form: TemplateForm,
    /// The file the form was loaded from or saved to last; `None` until then. Clear Form keeps it.
    file: Option<PathBuf>,
    /// The lines of the last load or save, or of a refused save, each drawn in the error colour
    /// when it is an error.
    status: Vec<StatusLine>,
    /// The checked items' errors of the last refused save, shown under them until the next Save…,
    /// Load or Clear Form.
    errors: Vec<TemplateFieldError>,
    /// The id of the load or save sent to the template thread whose answer is waited for; while it
    /// is set the form and the buttons are greyed.
    waiting: Option<u64>,
    /// The open "▼" list of recent and own values, as the metadata window's (U12a, T141).
    value_list: Option<ValueList>,
    /// Escape was pressed this frame while the "▼" list was open: it closes only the list.
    value_list_escape: bool,
    /// Escape was pressed this frame: the window's Close.
    escape: bool,
    /// Each section's height in points as drawn in the last frame, for the split into two
    /// columns (U13-Q13).
    section_heights: HashMap<EditorSection, f32>,
    /// Opened with the import dialog's Edit… (U13-Q17, T295): a successful save makes the saved
    /// file the import's template. False when opened from the File menu.
    from_import: bool,
}

impl TemplateWindow {
    fn new() -> Self {
        Self {
            form: TemplateForm::new(),
            file: None,
            status: Vec::new(),
            errors: Vec::new(),
            waiting: None,
            value_list: None,
            value_list_escape: false,
            escape: false,
            section_heights: HashMap::new(),
            from_import: false,
        }
    }

    /// The window's title, naming its file when it has one.
    fn title(&self) -> String {
        template_text(&TemplateText::Title {
            file: self.file.as_deref().map(file_name_text),
        })
    }

    /// A load or a save was sent with `id`: its answer is waited for.
    fn wait_for(&mut self, id: u64) {
        self.waiting = Some(id);
    }

    /// A load of `path` that could not be sent: the template thread has stopped or never started.
    fn load_stopped(&mut self, path: &Path) {
        self.status = vec![error_line(template_text(&TemplateText::LoadStopped {
            file: file_name_text(path),
        }))];
    }

    /// A save that could not be sent: the template thread has stopped or never started.
    fn save_stopped(&mut self) {
        self.status = vec![error_line(template_text(&TemplateText::NotSavedStopped))];
    }

    /// Save… refused by the form: its errors under their items and one status line.
    fn refused(&mut self, refused: &TemplateRefused) {
        self.errors = match refused {
            TemplateRefused::FieldErrors(errors) => errors.clone(),
            TemplateRefused::Variables(_) | TemplateRefused::Empty => Vec::new(),
        };
        self.status = vec![error_line(refused_text(refused))];
    }

    /// Clear Form: the form emptied, the errors of a refused save cleared; the file stays.
    fn clear_form(&mut self) {
        self.form.clear_form();
        self.errors.clear();
        self.value_list = None;
    }

    /// The template thread's answer `event`. An answer to anything but the request waited for
    /// changes nothing and gives `None`.
    fn answer(&mut self, event: TemplateEvent) -> Option<Answered> {
        let id = match &event {
            TemplateEvent::Loaded { id, .. } | TemplateEvent::Saved { id, .. } => *id,
        };
        if self.waiting != Some(id) {
            return None;
        }
        self.waiting = None;
        match event {
            TemplateEvent::Loaded {
                path,
                result: Ok(read),
                ..
            } => {
                let not_loaded = self.form.load(&read.template);
                self.errors.clear();
                self.value_list = None;
                self.status = vec![StatusLine {
                    text: template_text(&TemplateText::Loaded {
                        file: file_name_text(&path),
                    }),
                    error: false,
                }];
                self.status.extend(
                    not_loaded_lines(&read, &not_loaded)
                        .into_iter()
                        .map(error_line),
                );
                self.file = Some(path.clone());
                Some(Answered::Loaded(path))
            }
            TemplateEvent::Loaded {
                path,
                result: Err(error),
                ..
            } => {
                self.status = vec![error_line(load_failed_text(&file_name_text(&path), &error))];
                Some(Answered::Failed)
            }
            TemplateEvent::Saved {
                path,
                result: Ok(()),
                ..
            } => {
                self.form.mark_saved();
                self.status = vec![StatusLine {
                    text: template_text(&TemplateText::Saved {
                        file: file_name_text(&path),
                    }),
                    error: false,
                }];
                self.file = Some(path.clone());
                Some(Answered::Saved(path))
            }
            TemplateEvent::Saved {
                result: Err(error), ..
            } => {
                let text = match error {
                    SaveError::File(error) => save_failed_text(&error),
                    SaveError::NoConfig(reason) => {
                        template_text(&TemplateText::NotSavedNoConfig { reason })
                    }
                };
                self.status = vec![error_line(text)];
                Some(Answered::Failed)
            }
        }
    }
}

/// Opens the template window in `slot` when none is open, and gives the path to load into the new
/// window (T293 point 3). An open window is kept as it is and nothing is loaded into it: a path is
/// never loaded over an open form without the question of U13-Q15.
fn open_template(slot: &mut Option<TemplateWindow>, path: Option<PathBuf>) -> Option<PathBuf> {
    if slot.is_some() {
        return None;
    }
    *slot = Some(TemplateWindow::new());
    path
}

/// A file's name as the template window's texts show it, or the whole path when it has none.
fn file_name_text(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// A status line drawn in the error colour.
fn error_line(text: String) -> StatusLine {
    StatusLine { text, error: true }
}

/// The metadata window's status after Load Template… read `path` (ADR 0017 U13-Q23, T301):
/// `Loaded {file}.`, then in the error colour what the read and `EditorForm::load_template`
/// (`not_loaded`) left out and the values that could not be read (`not_loaded_lines`), as the
/// template window shows them after its Load.
fn window_load_status(path: &Path, read: &TemplateRead, not_loaded: &[String]) -> Vec<StatusLine> {
    let mut lines = vec![StatusLine {
        text: template_text(&TemplateText::Loaded {
            file: file_name_text(path),
        }),
        error: false,
    }];
    lines.extend(
        not_loaded_lines(read, not_loaded)
            .into_iter()
            .map(error_line),
    );
    lines
}

/// The metadata window's status after Save as Template… to `path` (T301): `result` the template
/// thread's answer, `None` when the save could not be sent (the thread has stopped). Saved, or in
/// the error colour why not, with the template window's texts.
fn window_save_status(path: &Path, result: Option<&Result<(), SaveError>>) -> Vec<StatusLine> {
    vec![match result {
        Some(Ok(())) => StatusLine {
            text: template_text(&TemplateText::Saved {
                file: file_name_text(path),
            }),
            error: false,
        },
        Some(Err(SaveError::File(error))) => error_line(save_failed_text(error)),
        Some(Err(SaveError::NoConfig(reason))) => {
            error_line(template_text(&TemplateText::NotSavedNoConfig {
                reason: reason.clone(),
            }))
        }
        None => error_line(template_text(&TemplateText::NotSavedStopped)),
    }]
}

/// The errors of Save as Template… refused in the metadata window (U13-Q25, T301), as OK's field
/// errors: each field's and contact field's error for `MetadataWindow::errors`, and the XMP ids
/// of the structure lists with an error, each once, in the order given (Location Created for its
/// sub-fields); the form shows a list's errors under its entries itself.
fn refused_field_errors(
    errors: &[TemplateFieldError],
) -> (Vec<(EditorField, String)>, Vec<&'static str>) {
    let mut fields = Vec::new();
    let mut lists: Vec<&'static str> = Vec::new();
    for error in errors {
        match error.item {
            TemplateItem::Field(field) | TemplateItem::ContactField(field) => {
                fields.push((field, error.text.clone()));
            }
            TemplateItem::LocationField(_) | TemplateItem::List(_) => {
                let list = error.item.property();
                if !lists.contains(&list) {
                    lists.push(list);
                }
            }
        }
    }
    (fields, lists)
}

/// The submit error of an import whose template file `path` is not there at Start (ADR 0017
/// U13-Q6, T295); `None` when it is a file.
fn missing_template_error(path: &Path) -> Option<String> {
    (!path.is_file()).then(|| template_not_found_text(&file_name_text(path)))
}

/// The import's read of its template file at Start (U13-Q6, U13-Q16, T295): the id of the load
/// sent to the template thread and the file read. While it is set the dialog's form and Start are
/// greyed; closing the dialog drops it, and a late answer is then ignored.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ImportTemplateWait {
    id: u64,
    path: PathBuf,
}

impl ImportTemplateWait {
    /// The template thread's answer `event`: `None` when it answers another request; otherwise
    /// the template to write, or the submit error that stops the import (the file could not be
    /// read, has no field, or has an unknown or unclosed variable). What the read skipped or
    /// dropped is not named here; Edit… shows it (U13-Q16).
    fn answer(&self, event: &TemplateEvent) -> Option<Result<TemplateFile, String>> {
        let TemplateEvent::Loaded { id, result, .. } = event else {
            return None;
        };
        if *id != self.id {
            return None;
        }
        let file = file_name_text(&self.path);
        Some(match result {
            Err(error) => Err(template_read_error_text(&file, error)),
            Ok(read) if read.template.fields.is_empty() => Err(template_empty_text(&file)),
            Ok(read) => match read.template.check_variables() {
                Err(error) => Err(template_variables_text(&file, &error)),
                Ok(()) => Ok(read.template.clone()),
            },
        })
    }
}

/// The right-click menu's Apply Template while its template file is read (ADR 0017 U13-Q27,
/// T303): the id of the load sent to the template thread, the file, the images taken when the
/// item was chosen and how many were left out. While it is set the submenu's items are greyed and
/// a repaint is asked for; the answer is held while the metadata window is open.
#[derive(Debug)]
struct ApplyTemplateWait {
    id: u64,
    path: PathBuf,
    /// The target images that can hold metadata, as the metadata cache keys them.
    targets: Vec<PathBuf>,
    /// How many target images were left out because their kind holds no metadata.
    left_out: usize,
    /// The template thread's answer, held until the metadata window is closed.
    answer: Option<Result<TemplateRead, TemplateFileError>>,
}

/// The images Apply Template writes (ADR 0017 U13-Q8, U13-Q27, T303): `paths` (the right-click
/// targets, as the tab names them) resolved against `cwd` as the metadata cache keys them, less
/// the files whose kind holds no metadata (`supports_rating`), which are counted.
fn template_targets(paths: &[PathBuf], cwd: Option<&Path>) -> (Vec<PathBuf>, usize) {
    let resolved = paths.iter().map(|path| match cwd {
        Some(cwd) => resolve_path(cwd, path),
        None => path.clone(),
    });
    let (targets, left_out): (Vec<PathBuf>, Vec<PathBuf>) =
        resolved.partition(|path| supports_rating(path));
    (targets, left_out.len())
}

/// How many lines of a template batch's summary its message box shows at most before "… and
/// {more} more" (T303).
const TEMPLATE_REPORT_LINES: usize = 20;

/// What the main window shows when a template batch has ended (ADR 0017 U13-Q27, T303).
#[derive(Debug, PartialEq, Eq)]
enum TemplateBatchReport {
    /// Nothing failed and no notice: only the status line's text.
    Applied(String),
    /// A failure or a notice: the message box's lines and the status line's text.
    Listed { lines: Vec<String>, message: String },
}

/// The report of the template batch that wrote the template `name` (T303): with nothing failed and
/// no notice, `Template {name} applied to {n} images.`; otherwise the summary's `status_lines`
/// (the written count, the failed files, the notices), at most `TEMPLATE_REPORT_LINES` and then
/// "… and {more} more", with the written-count line for the status line.
fn template_batch_report(name: &str, summary: &BatchSummary) -> TemplateBatchReport {
    if summary.failed.is_empty() && summary.kept.is_empty() && summary.notices.is_empty() {
        return TemplateBatchReport::Applied(template_text(&TemplateText::Applied {
            name: name.to_string(),
            images: summary.written,
        }));
    }
    let all: Vec<String> = summary
        .status_lines()
        .into_iter()
        .map(|line| line.text)
        .collect();
    let message = all.first().cloned().unwrap_or_default();
    let more = all.len().saturating_sub(TEMPLATE_REPORT_LINES);
    let mut lines: Vec<String> = all.into_iter().take(TEMPLATE_REPORT_LINES).collect();
    if more > 0 {
        lines.push(editor_text(&EditorText::MoreUnsaved { more }));
    }
    TemplateBatchReport::Listed { lines, message }
}

/// Whether a successful save of the template window makes the saved file the import's template
/// (U13-Q17, T295): only in a window opened from the import dialog (`from_import`), and only while
/// an import dialog is open and editing or previewing (`dialog`, its state), not while it runs or
/// shows its result.
fn saved_sets_import_template(from_import: bool, dialog: Option<&ImportDialogState>) -> bool {
    from_import
        && matches!(
            dialog,
            Some(ImportDialogState::Editing { .. } | ImportDialogState::Previewing)
        )
}

/// The template window's form handed to the open import with Use for This Import (ADR 0017
/// U13-Q21, T298), not saved to a file. Dropped by None, Choose…, a Save… that makes the saved
/// file the import's template, and the dialog's close; an import run keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ImportTemplateEdit {
    /// The import's template file when the button was pressed; `None` without one.
    file: Option<PathBuf>,
    /// The template the form made at the button, its checks made there.
    template: TemplateFile,
}

impl ImportTemplateEdit {
    /// Whether the edit counts for an import whose template file is `chosen`: only while that is
    /// still the file it was made with (`None` with `None`).
    fn applies(&self, chosen: Option<&Path>) -> bool {
        self.file.as_deref() == chosen
    }
}

/// The import dialog's metadata template row (T295, T298): its text and whether it is drawn in
/// the weak colour (no template). With an edit that applies to `chosen`, the file's name marked as
/// changed for this import, or "not saved" without a file; otherwise the file's name, or None.
fn template_row_text(chosen: Option<&Path>, edit: Option<&ImportTemplateEdit>) -> (String, bool) {
    let edited = edit.is_some_and(|edit| edit.applies(chosen));
    match (chosen, edited) {
        (Some(path), true) => (
            template_changed_for_import_text(&file_name_text(path)),
            false,
        ),
        (None, true) => (
            import_text(ImportText::NotSavedThisImport).to_string(),
            false,
        ),
        (Some(path), false) => (file_name_text(path), false),
        (None, false) => (import_text(ImportText::NoTemplate).to_string(), true),
    }
}

/// The open compare (ADR 0017 §2.2, U6, T153): the held image, where it was opened, and what the
/// second view core has been told.
struct CompareOpen {
    /// The held image, as the tab's list of files names it.
    compare: Compare,
    /// The active tab's index and folder when the compare opened; it closes when either differs
    /// (U6-Q11).
    tab: usize,
    folder: Option<PathBuf>,
    /// The held side has not yet been given the current side's zoom and centre: set when the
    /// compare opens and when the held image changes, done once at the next drawn frame.
    view_pending: bool,
    /// The display mode last given to the second view core (U6-Q9); `None` before the first.
    mode_sent: Option<Source>,
    /// The zoom and centre last given to the second view core while locked (U6-Q8, T154, T151's
    /// `follow`); `None` when forgotten: at open, when the held image changes, when the lock is
    /// turned on, and when the held side's image size first becomes known.
    view_sent: Option<(Zoom, [f64; 2])>,
    /// The held side's frame has given its image's size since the held image was last set
    /// (T154): the view sent before that is sent again once.
    held_size_known: bool,
    /// The resolved path last given to the second core, which may be an export (T421).
    held_shown_path: Option<PathBuf>,
    /// The modification time of the export last given to the second core (T424).
    held_shown_modified: Option<SystemTime>,
    /// The unresolved path in the last drawn held frame, for resetting the other side's steps.
    last_held_path: Option<PathBuf>,
    /// White balance mode in the held side's last drawn frame.
    last_white_balance_mode: WbMode,
}

/// Session adjustments shared by the current and held previews (ADR 0027 W4–W6).
#[derive(Default)]
struct PreviewExposure {
    /// The exposure's mode (B, Shift+B; A-Q12: one at a time), off at start unless the setting
    /// Auto exposure at start is on (T340), not saved.
    exposure_mode: ExposureMode,
    /// The shadows are on (O), off at start, not saved; the amount is the settings'.
    shadows: bool,
    /// The selected channel (N, Shift+N), full color at start and kept for the session.
    channel: Channel,
    /// The requested white balance (W or the menu), as shot at start.
    white_balance: WbMode,
    /// The last mode sent to each core, current first and held second.
    wb_sent: [Option<WbMode>; 2],
    /// Waiting for a click to measure white balance from gray (Shift+W).
    picking: bool,
    /// The preview was shown on the frame before, so leaving it resets the steps (A-Q2).
    was_in_preview: bool,
}

impl PreviewExposure {
    fn pick_at_click(
        &mut self,
        core: &ViewCore<NativeBackend>,
        response: &egui::Response,
        pick: PickState,
    ) -> PickState {
        if self.picking
            && response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let rect = response.rect;
            let ppp = response.ctx.pixels_per_point();
            let result = core.pick_grey(pointer_in_view(pos, rect, ppp), view_px(rect, ppp));
            self.pick_event(PickEvent::ImageClick);
            match result {
                PickResult::Outside => pick,
                PickResult::Unusable => PickState::Unusable,
                PickResult::Started => PickState::Measuring,
            }
        } else {
            pick
        }
    }

    fn at_start(auto: bool) -> Self {
        Self {
            exposure_mode: if auto {
                ExposureMode::Auto
            } else {
                ExposureMode::Off
            },
            ..Self::default()
        }
    }

    fn follow_setting(&mut self, old: bool, new: bool) {
        match (old, new) {
            (false, true) => self.exposure_mode = ExposureMode::Auto,
            (true, false) if self.exposure_mode == ExposureMode::Auto => {
                self.exposure_mode = ExposureMode::Off;
            }
            _ => {}
        }
    }

    fn toggle_mode(&mut self, mode: ExposureMode, repeat: bool) {
        if !repeat {
            self.exposure_mode = if self.exposure_mode == mode {
                ExposureMode::Off
            } else {
                mode
            };
        }
    }

    fn toggle_shadows(&mut self, repeat: bool) {
        if !repeat {
            self.shadows = !self.shadows;
        }
    }

    fn step_channel(&mut self, forward: bool, repeat: bool) {
        if !repeat {
            self.channel = if forward {
                self.channel.next()
            } else {
                self.channel.previous()
            };
        }
    }

    fn set_channel(&mut self, channel: Channel) {
        self.channel = channel;
    }

    fn channel_checked(&self, channel: Channel) -> bool {
        self.channel == channel
    }

    fn channel_on(&self) -> bool {
        !self.channel_checked(Channel::Color)
    }

    fn toggle_auto_white_balance(&mut self, repeat: bool, effective: &WbMode) {
        if !repeat {
            let mode = if *effective == WbMode::Auto {
                WbMode::Shot
            } else {
                WbMode::Auto
            };
            self.set_white_balance(mode);
        }
    }

    fn set_white_balance(&mut self, mode: WbMode) {
        self.white_balance = mode;
        self.wb_sent = [None, None];
    }

    fn set_preset(&mut self, place: u8, presets: &[WbPreset]) {
        if let Some(preset) = presets.get(usize::from(place)) {
            self.set_white_balance(WbMode::Preset(preset.name.clone()));
        }
    }

    fn toggle_pick(&mut self, repeat: bool, can_pick: bool) {
        if !repeat && can_pick {
            self.picking = !self.picking;
        }
    }

    fn end_pick(&mut self) {
        self.picking = false;
    }

    fn pick_event(&mut self, event: PickEvent) {
        if pick_ends(self.picking, event) {
            self.end_pick();
        }
    }

    fn reset(&mut self, cores: [&ViewCore<NativeBackend>; 2]) {
        self.end_pick();
        self.exposure_mode = ExposureMode::Off;
        self.shadows = false;
        self.channel = Channel::Color;
        self.set_white_balance(WbMode::Shot);
        for core in cores {
            core.reset_exposure_steps();
            core.reset_white_balance();
        }
    }

    fn wish(
        &mut self,
        in_preview: bool,
        comparing: bool,
        shadows_amount: u8,
        cores: [&ViewCore<NativeBackend>; 2],
        frame_modes: [&WbMode; 2],
    ) {
        let [current, held] = cores;
        if !in_preview {
            self.pick_event(PickEvent::LeftPreview);
        }
        if self.was_in_preview && !in_preview {
            current.reset_exposure_steps();
            held.reset_exposure_steps();
        }
        self.was_in_preview = in_preview;

        for (((core, visible), sent), frame_mode) in
            [(current, in_preview), (held, in_preview && comparing)]
                .into_iter()
                .zip(&mut self.wb_sent)
                .zip(frame_modes)
        {
            core.set_exposure_mode(if visible {
                self.exposure_mode
            } else {
                ExposureMode::Off
            });
            core.set_shadows((visible && self.shadows).then_some(shadows_amount));
            core.set_channel(if visible {
                self.channel
            } else {
                Channel::Color
            });
            let target = if visible {
                &self.white_balance
            } else {
                &WbMode::Shot
            };
            if let Some(mode) = wb_to_send(target, sent, frame_mode) {
                core.set_white_balance(mode.clone());
                *sent = Some(mode);
            }
        }
    }
}

enum PickEvent {
    Escape,
    Command(Command),
    ViewAction(Action),
    ImageChanged,
    LeftPreview,
    FrameCanPick(bool),
    OutsideClick,
    ImageClick,
}

fn pick_ends(picking: bool, event: PickEvent) -> bool {
    picking
        && match event {
            PickEvent::Escape
            | PickEvent::ImageChanged
            | PickEvent::LeftPreview
            | PickEvent::OutsideClick
            | PickEvent::ImageClick => true,
            PickEvent::FrameCanPick(can_pick) => !can_pick,
            PickEvent::ViewAction(action) => matches!(
                action,
                Action::ToggleZoom
                    | Action::Fit
                    | Action::ZoomStep(_)
                    | Action::ToggleMode
                    | Action::ToggleAnchor
                    | Action::ToggleInfo
            ),
            PickEvent::Command(command) => matches!(
                command,
                Command::WhiteBalanceShot
                    | Command::WhiteBalanceDaylight
                    | Command::WhiteBalancePreset(_)
                    | Command::AutoWhiteBalance
                    | Command::FineDetails
                    | Command::Sharpening
                    | Command::Shadows
                    | Command::ExposureBrighter
                    | Command::ExposureDarker
                    | Command::ResetExposure
                    | Command::AutoExposure
                    | Command::CameraBrightness
                    | Command::NextChannel
                    | Command::PreviousChannel
                    | Command::Channel(_)
                    | Command::ResetAdjustments
                    | Command::ClipHighlights
                    | Command::ClipShadows
                    | Command::FocusMarking
                    | Command::FocusPoint
                    | Command::Compare
                    | Command::HoldImage
                    | Command::SwapImages
                    | Command::AboveBelow
                    | Command::LockZoom
                    | Command::ShowExport
                    | Command::ToggleColumns
                    | Command::LeftColumn
                    | Command::RotateLeft
                    | Command::RotateRight
            ),
        }
}

fn command_available_in_view(command: Command, view: Option<ViewMode>, can_pick: bool) -> bool {
    let in_scope = match command.acts_in() {
        Where::Grid => view == Some(ViewMode::Grid),
        Where::Loupe => view == Some(ViewMode::Loupe),
        Where::Both => true,
    };
    in_scope && (command != Command::PickGray || can_pick)
}

/// Send an explicit choice or restore the session mode after the core resets it.
/// A gray sample stays with its image until an explicit choice or a core reset.
fn wb_to_send(target: &WbMode, sent: &Option<WbMode>, frame_mode: &WbMode) -> Option<WbMode> {
    (sent.as_ref() != Some(target) || (frame_mode != target && *frame_mode != WbMode::Grey))
        .then(|| target.clone())
}

fn wb_checked(command: Command, frame: &WhiteBalanceState) -> Option<bool> {
    Some(match command {
        Command::WhiteBalanceShot => frame.mode == WbMode::Shot,
        Command::AutoWhiteBalance => frame.mode == WbMode::Auto,
        Command::WhiteBalanceDaylight => frame.mode == WbMode::Daylight,
        Command::PickGray => frame.mode == WbMode::Grey,
        Command::WhiteBalancePreset(place) => {
            matches!(&frame.mode, WbMode::Preset(name) if frame.presets
                .get(usize::from(place)).is_some_and(|preset| preset.name == *name))
        }
        _ => return None,
    })
}

fn wb_on(frame: &WhiteBalanceState) -> bool {
    frame.mode != WbMode::Shot
}

/// The images of one batch of moves: `(image, target folder, rating to restore)`, absolute paths
/// (ADR 0017 U9b, T172, T174).
type MoveImages = Vec<(PathBuf, PathBuf, Option<Rating>)>;

/// The moves to subfolders and their undo (ADR 0017 §2.6, U9b, U9-Q5–U9-Q9, T174): one batch or
/// one undo runs at a time; a later key's batch waits behind it.
#[derive(Default)]
struct Moves {
    /// The batches of later keys, in key order.
    waiting: VecDeque<Batch>,
    running: Option<MoveRun>,
    /// The steps that can be undone (U9-Q8).
    undo: UndoMoves,
}

impl Moves {
    /// Whether a batch or an undo runs or waits.
    fn busy(&self) -> bool {
        self.running.is_some() || !self.waiting.is_empty()
    }
}

/// The batch or the undo that runs.
enum MoveRun {
    /// A batch of moves, with the ids of the requests sent for it.
    Batch {
        batch: Batch,
        ids: HashSet<rawstride_metadata::RequestId>,
    },
    /// An undo step: each image's move back.
    Undo(Vec<UndoImage>),
}

/// One image of a running undo: its moves, the id of its move back once sent, and the answer.
struct UndoImage {
    moved: MovedImage,
    id: Option<rawstride_metadata::RequestId>,
    answer: Option<Result<(), String>>,
}

impl MoveRun {
    /// Whether every image has its answer.
    fn done(&self) -> bool {
        match self {
            MoveRun::Batch { batch, .. } => batch.done(),
            MoveRun::Undo(images) => images.iter().all(|image| image.answer.is_some()),
        }
    }
}

struct Loupe {
    core: ViewCore<NativeBackend>,
    /// The second view core, for the held image of the compare (ADR 0017 §2.2, U6-Q2, U6-Q3,
    /// T152), with its own backend, budgets, textures and clipping marks. It holds an empty list
    /// until the compare opens a file in it. It is emptied with `set_files(vec![], 0)`, never by
    /// being given another `Textures`.
    second_core: ViewCore<NativeBackend>,
    second_textures: Textures,
    second_clip_overlay: OverlayCache<egui::TextureHandle>,
    /// The texture of the focus marking on the held image of the compare (U9-Q4, T168).
    second_focus_overlay: FocusCache<egui::TextureHandle>,
    /// The compare while it is open (T153); not remembered after a restart (U6-Q11).
    compare: Option<CompareOpen>,
    metadata_worker: MetadataWorker,
    /// The result of the metadata worker's first ExifTool start has been looked at, and the
    /// message about it shown when needed (ADR 0007 §11, D9, T101): it is shown at most once.
    exiftool_checked: bool,
    /// The settings in use (ADR 0007 §5.2, §5.4, T106): read at start, changed by "Spara" in the
    /// settings window even when the file could not be saved.
    settings: Settings,
    /// The settings file; `None` without LOCALAPPDATA (nothing can be saved).
    settings_path: Option<PathBuf>,
    /// The keys of the changeable actions (ADR 0017 §2.4, U8, T280), read from `keys.txt` at
    /// start; every changeable key, menu key and text that names a key asks it.
    key_map: KeyMap,
    /// `keys.txt`, beside the settings file; `None` without LOCALAPPDATA (nothing can be saved).
    keys_path: Option<PathBuf>,
    /// The settings window's choices while it is open.
    settings_window: Option<Settings>,
    /// The page Keyboard Shortcuts' copy of the key map while the Settings window is open (ADR
    /// 0017 U8-Q7, T281): set when it opens, put in use by Save, dropped by Cancel.
    settings_keys: Option<KeyMap>,
    /// The key slot whose Change waits for a key (T281); at most one. The key is taken at the top
    /// of `ui()`, before anything is drawn.
    key_wait: Option<KeySlot>,
    /// The last refused key on the page Keyboard Shortcuts: the slot and why (T281).
    key_refusal: Option<(KeySlot, KeyRefusal)>,
    /// The page Keyboard Shortcuts' horizontal scroll offset of the last frame (ADR 0017 U8-Q15,
    /// T286): the heading row above the scroll area is shifted by it, so it follows one frame late.
    key_scroll_x: f32,
    /// The text of the field Companion File Suffixes while the Settings window is open (ADR 0017
    /// U8-Q10, T281), read with `parse_companion_suffixes` only by Save.
    suffixes_text: String,
    /// Edit File and Export drafts in program order while Settings is open, read by Save
    /// (ADR 0029 §2.1.2, T412).
    profile_texts: Vec<ProfileTexts>,
    /// The Settings window's page shown (ADR 0017 U10b-Q6, T278): set when the window opens, kept
    /// while it is open, not saved.
    settings_page: SettingsPage,
    /// The number of the Settings window's opening (ADR 0017 U8-Q14, T283), increased each time it
    /// opens: part of the window's id, so egui remembers nothing of the last opening and the window
    /// opens at its default size in the middle each time.
    settings_opening: u64,
    /// The window "About RawStride" is open (ADR 0031 RL-Q9, T225). It blocks nothing, so it is not
    /// part of `dialog_open`; only its Close button closes it.
    about_window: bool,
    /// The update check, its window and the status bar's notice (ADR 0031 §9, T432).
    update_checks: UpdateChecks,
    /// The startup check has been decided on, so it runs at most once per start (UC-Q14).
    update_startup_done: bool,
    /// New options not yet taken by the metadata worker (its queue was full).
    pending_options: Option<EditOptions>,
    metadata: MetadataCache,
    inspector_camera_view: CameraDataView,
    preview_camera_view: CameraDataView,
    import_worker: ImportWorker,
    import_dialog: Option<ImportDialog>,
    last_form: ImportForm,
    detected_cards: Vec<PathBuf>,
    /// While the import dialog is open, when it asks for the cards again (T161).
    card_refresh: Option<CardRefresh>,
    import_submit_error: Option<String>,
    /// The read of the import's template file at Start, waited for (T295).
    import_template_wait: Option<ImportTemplateWait>,
    /// The template window's form handed to the open import without a file (U13-Q21, T298);
    /// it counts only while it `applies` to the import form's template.
    import_template_edit: Option<ImportTemplateEdit>,
    /// The right-click menu's Apply Template while its template file is read (T303).
    apply_template_wait: Option<ApplyTemplateWait>,
    /// The name of the template the running template batch writes, for its texts (T303).
    template_batch_name: Option<String>,
    /// The templates folder's files Apply Template lists (U13-Q26, T303): read when the submenu
    /// is drawn and this is `None`, set through `&self` as the menu is drawn, and emptied after
    /// the frame's commands have run and no popup is open, so each opening reads the folder once
    /// and `run_command` still finds the file of `ApplyTemplate(i)` in the frame of the click.
    template_list: RefCell<Option<Vec<PathBuf>>>,
    import_hidden: bool,
    /// The Tasks area under the library (ADR 0017 §2.1, U5, T140): the import's row and the
    /// error list.
    tasks: Tasks,
    thumb_worker: ThumbWorker,
    thumb_grid: ThumbGrid,
    /// The active tab's files (in the tab's own form) the current `thumb_grid` was made for, so
    /// a change of those files carries the made thumbnails to their new places (ADR 0026 §3.5,
    /// T257). Empty when no tab is open.
    thumb_files: Vec<PathBuf>,
    /// The open tabs' files another program added while they were listed, so a thumbnail made
    /// from a file still being written is made anew once it changed (ADR 0026 §3.2, the addition
    /// to F-Q7, T254). One for all tabs: a file stays kept across a tab switch or F5 while its
    /// copy goes on.
    added_files: AddedFiles,
    thumb_generation: u64,
    thumb_textures: HashMap<usize, egui::TextureHandle>,
    thumb_size: u32,
    /// The column count of the last drawn grid, so key navigation uses the same layout as the
    /// drawing (the scroll bar makes the drawing area narrower than the image area).
    grid_columns: usize,
    /// Ctrl + wheel movement not yet turned into a size step.
    wheel_notches: f32,
    textures: Textures,
    anchor_at_pointer: bool,
    /// Fine details is on (`D`, View ▸ Show Fine Details; ADR 0027 §3.1, W2-Q4, T314): off at
    /// start and not a setting, so it lasts for the session.
    fine_details: bool,
    /// View ▸ Show Export (Shift+R): the preview shows each image's export instead of the
    /// original (ADR 0029 §2.3.2, P-Q30, T419); not saved, turned off when the preview closes
    /// (T421).
    show_export: bool,
    /// Sharpening is on (`U`, View ▸ Show Sharpening; ADR 0027 §3.3, W3-Q5, T318): off at start
    /// and not a setting, so it lasts for the session; its values are the settings'.
    sharpening: bool,
    /// The exposure's mode and the shadows (ADR 0027 W5, T335): for the session, sent to both
    /// cores every frame by [`Self::wish_exposure`].
    exposure: PreviewExposure,
    /// The inspector's Exif reader and summary (ADR 0017 §2.1, T110).
    exif_reader: ExifReader,
    exif: ExifInspector,
    /// The inspector's histogram reader and its kept results (ADR 0017 §2.6, U7c, T144).
    histogram_reader: HistogramReader,
    histograms: HistogramInspector,
    /// The capture-time reader of the sort (ADR 0017 U14-Q4, T138) and the files asked for whose
    /// answer has not come back.
    capture_reader: CaptureReader,
    capture_reads: EmbeddedCaptureReads,
    capture_read_arrived: bool,
    capture_window: Option<CaptureDialog>,
    /// The images the capture-time window left out of the running batch, taken at its end
    /// (ADR 0020 C5-Q9).
    capture_left_out: Option<CaptureLeftOut>,
    /// The capture-time batch's result, kept by the sort and taken for its status line or
    /// summary in the same frame (C5-Q9, T389).
    capture_done: Option<CaptureBatchDone>,
    /// The summary of the last capture-time batch that needs one (C5-Q9, T389), shown when no
    /// other dialog is open; `capture_summary_focus` puts the focus on OK when it first appears,
    /// and the ids of its buttons let Enter press the focused one.
    capture_summary: Option<CaptureSummary>,
    capture_summary_focus: bool,
    capture_summary_buttons: Vec<egui::Id>,
    capture_sort_due: bool,
    /// The tab paths of the filter read in flight (ADR 0022 S2), kept as the tab spells them so
    /// they are released even if the working directory changes.
    filter_read_paths: Vec<PathBuf>,
    /// An Exif answer came for a file of the active tab while its filter needs Exif; the next
    /// `follow_filter_values` refilters (T344 point 4a).
    exif_arrived: bool,
    /// The reader of a file's own Exif orientation, for a turn of an image without a known value
    /// (ADR 0024 §2.5, T236, T237), and the number of its reads asked for whose answer has not
    /// come back.
    orientation_reader: EmbeddedOrientationReader,
    orientation_reads: usize,
    /// The status bar's content of the last frame, and the one made this frame (T109).
    status_bar: StatusBar,
    next_status: StatusBar,
    /// A position the contact sheet scrolls to on the next frame: a menu command or the command
    /// bar changed the current image or the filter (T109).
    scroll_request: Option<usize>,
    /// The search box's text (the shell's, not the tab's; ADR 0022 S3, T342).
    search_edit: String,
    /// When the box's text last changed and is not applied yet.
    search_edited_at: Option<Instant>,
    /// What the box shows; see `SearchTab`.
    search_tab: Option<SearchTab>,
    /// Ctrl+F: the box asks for the keyboard, its text selected, when it is next drawn.
    search_focus_wanted: bool,
    /// The box gave up the keyboard on Enter or Escape this frame: no image key acts.
    search_took_key: bool,
    /// What the contact sheet showed in its last frame (ADR 0026 §2 point 5, T242), made by
    /// `draw_grid` every frame it runs.
    grid_note: Option<GridNote>,
    /// The note taken at a relist or a placement of the active tab, waiting for the next
    /// `draw_grid` of that tab to keep its top image where it was (T242).
    grid_anchor: Option<GridNote>,
    /// Whether the left column took F5 for the library's "Refresh" this frame (U4-Q1, T242), so
    /// the key loop does not reload the tab too; reset at the start of every frame.
    library_took_f5: bool,
    /// Set by the left column or the right columns' bands when they use Enter and Space this frame
    /// (T361, T363).
    library_has_focus: bool,
    /// When a button on a thumbnail was last clicked (`InputState::time`; ADR 0017 §2.8, T245):
    /// egui counts a double click per pointer, so a cell's double click soon after it is a plain
    /// click.
    thumb_button_clicked_at: Option<f64>,
    /// The metadata window (M, D16, T107); at most one. While it is open it holds the program.
    metadata_window: Option<MetadataWindow>,
    /// Whether the metadata window was drawn in the last frame: when it was not, the window has
    /// just opened and is placed in the middle of the image area (T131). A move to another image
    /// keeps it set, so the window stays where the user put it.
    metadata_window_shown: bool,
    /// The rectangle of the main window's central panel (the contact sheet or the loupe) in this
    /// frame (T131); `None` before it is drawn and in the preview.
    image_area: Option<egui::Rect>,
    /// The fields of the last "Copy All Fields" (U12b-Q1, T125): kept here, not in the window, so
    /// they outlive closing and moving it; until the next copy or the end of the program.
    copied_fields: Option<CopiedFields>,
    /// The recent and own values of the metadata window's fields (ADR 0017 U12a, T141), read at
    /// start and saved to `field_values_path` when a value is added or removed.
    field_values: FieldValues,
    /// `field-values.txt`; `None` without LOCALAPPDATA (nothing can be saved).
    field_values_path: Option<PathBuf>,
    /// The template window (File ▸ Metadata Template…, ADR 0017 U13c, T293); at most one. While
    /// it is open it holds the program, as the metadata window does.
    template_window: Option<TemplateWindow>,
    /// The "Filter…" window (View ▸ Filter ▸ Filter…, ADR 0022 S4, T344); at most one, modal.
    filter_window: Option<FilterWindowState>,
    /// The number of the template window's opening, increased each time it opens: part of the
    /// window's id, so it opens at its default size in the middle each time (as the Settings
    /// window, U8-Q14).
    template_opening: u64,
    /// The thread that loads and saves template files (T292), started at the program's start;
    /// `None` when it could not be started, and then every Load and Save answers as stopped.
    template_io: Option<TemplateIo>,
    message: Option<String>,
    /// The moves to subfolders, their undo list and the batch or undo that runs (T174).
    moves: Moves,
    /// Where a delete to the Recycle Bin is (ADR 0018 §2.10, B4, T189); one at a time.
    delete: DeleteStep,
    /// The active tab's folder when the delete was asked for; `None` while `delete` is `Idle`.
    /// The confirmation is not shown for another tab (T189 point 5).
    delete_folder: Option<PathBuf>,
    /// Whether the delete under way is Image ▸ Delete Rejected Images (T190): the images no longer
    /// rejected are left out when the prepare's answer comes and skipped while the batch runs.
    /// Set false by a plain Delete and whenever `delete` is `Idle` again (`delete_idle`).
    delete_rejected: bool,
    /// For Delete Rejected Images, each kept image's partners (`image_partners` of its group in
    /// the prepare's answer) as the tab's resolved paths (T190 point 6): while the batch runs an
    /// image waits while one of them has a rating write pending and is skipped when one of them
    /// is no longer rejected. Kept from the prepare's answer, since the plan does not hold the
    /// groups; empty for a plain Delete and cleared in `delete_idle`.
    delete_partners: ImagePartners,
    /// The ids of the deletes sent for the running batch; an answer with another id is ignored.
    /// Cleared when `delete` is `Idle` again.
    delete_ids: HashSet<rawstride_metadata::RequestId>,
    /// The confirmation's Cancel gets the focus on the first frame it is shown (ADR 0018 B-Q4):
    /// set when `delete` becomes `Confirming`, cleared when the window is first drawn.
    delete_focus_cancel: bool,
    /// The id of the confirmation's Delete button as last drawn, so Enter deletes only while it
    /// has the focus.
    delete_button: Option<egui::Id>,
    /// Where "Open in {name}" is (ADR 0019 §2.3–§2.6, T202): nothing, the question above 100
    /// images, or a request waiting for the images' writes; one request at a time.
    open: OpenStep,
    /// The question's Cancel gets the focus on the first frame it is shown (ADR 0019 §2.5): set
    /// when `open` becomes `Confirming`, cleared when the window is first drawn or the step
    /// leaves `Confirming`.
    open_focus_cancel: bool,
    /// The id of the question's Open button as last drawn, so Enter opens only while it has the
    /// focus; `None` when the step is not `Confirming`.
    open_button: Option<egui::Id>,
    indicator_after: Duration,
    tabs: Tabs,
    /// Whether the active tab's ratings have been read since the tab was loaded. A later read of
    /// the same folder (`switch_mode` reads again) does not clear it: the rating store keeps the
    /// shown values meanwhile, so the filter keeps working.
    ratings_read: bool,
    /// The value of `ratings_ready` when the active tab was last refiltered for it, so a change
    /// refilters once (ADR 0014 Q7).
    last_ratings_ready: bool,
    /// Status of the last rendered loupe frame (ADR 0009 §13).
    last_frame_status: Status,
    /// The paths last given to the preview's view core, including shown exports (T421).
    shown_files: Vec<PathBuf>,
    /// Modification times of the exports in `shown_files` (ADR 0029 §2.3.2, T424).
    shown_export_times: HashMap<PathBuf, Option<SystemTime>>,
    /// The unresolved path, source and manual steps in the last drawn current frame (T335).
    last_preview_path: Option<PathBuf>,
    last_preview_source: Option<Source>,
    /// White balance choices and mode from the last drawn current frame.
    last_white_balance: WhiteBalanceState,
    last_exposure_steps: i32,
    /// The zoom and the effective scale of the last rendered preview frame, for the preview
    /// column's Zoom section (T111).
    last_zoom: Option<(Zoom, Option<f64>)>,
    /// The image of the last rendered preview frame, as `inspector_subject` names it, and its
    /// statistics once they are ready, for the Histogram sections (ADR 0017 §2.6, U7, T142).
    last_statistics: Option<(PathBuf, Option<ImageStatistics>)>,
    /// The clipping state of the last rendered preview frame, for the preview column's Clipping
    /// section (ADR 0017 §2.6, U7b-Q9, T148); not wanted before the first frame.
    last_clipping: ClippingState,
    /// The texture of the clipping marks drawn over the preview's image (ADR 0017 §2.6, U7b,
    /// T149): one at a time, made again only for another map or overlay choice and released when
    /// no overlay is shown. Its memory is outside the view's texture budget (U7b-Q8).
    clip_overlay: OverlayCache<egui::TextureHandle>,
    /// The texture of the focus marking drawn over the preview's image (ADR 0017 §2.6, U9a,
    /// T168): one at a time, made again only for another map and released when the marking is
    /// not shown.
    focus_overlay: FocusCache<egui::TextureHandle>,
    /// The display mode (RAW or JPEG) of the last rendered preview frame, which the inspector's
    /// Histogram section follows (U7c-Q1, T144); RAW before the first frame, as the view core.
    display_mode: Source,
    /// The window's state from before the preview made it full screen; `Some` while the preview
    /// is shown (ADR 0017 §2.2, U3-Q1, U3-Q6, T111).
    window_before: Option<WindowBefore>,
    /// After the preview closed: the full-screen state the window returns to and how many frames
    /// are left to wait for the system to report it; the window state is not taken meanwhile.
    window_settling: Option<(bool, u32)>,
    /// Commands for the window, sent at the end of the frame (the preview's full screen).
    viewport_commands: Vec<egui::ViewportCommand>,
    /// How far the filmstrip is scrolled, in points, and the current image and list length it
    /// was last scrolled for (T111).
    filmstrip_offset: f32,
    filmstrip_followed: Option<(usize, usize)>,
    /// The monitor profile, read once at start (ADR 0016 §4.1, Q4); not used for pixels yet.
    #[allow(dead_code)] // used by ADR 0016 C4
    monitor_profile: MonitorProfile,
    /// The library in the left column (ADR 0017 §2.1, U4, T135): the folder tree, the favourites
    /// and the recent folders; the lists are saved in `settings.txt` with the settings.
    library: Library,
    /// The folder watcher (ADR 0026 §3.2, T248): watches the tabs' folders.
    folder_watcher: FolderWatcher,
    /// The last set of folders given to `folder_watcher`.
    watched_folders: Vec<PathBuf>,
    /// The last set of open tab folders, including those without a watch (T415).
    open_editor_folders: Vec<PathBuf>,
    /// The names in each open tab's folder, read on first use and forgotten when the folder
    /// may have changed (ADR 0029 §2.3.1, T415).
    editor_files: Vec<(PathBuf, EditorFiles)>,
    /// Folder name lists read before their exports are checked for metadata rereads (T421).
    editor_files_read: HashSet<PathBuf>,
    /// The active tab's hidden exports need updating (T420).
    exports_stale: bool,
    /// The drive (`"E:"`) an import started with "Eject" will eject, while that import runs: no
    /// folder on it is watched, so no watch keeps the card busy (T248).
    ejecting_drive: Option<String>,
    /// The destination of the running import, as written in its form (trimmed): a tab inside it
    /// is not listed from disk while the import runs (`disk_listing_held`, ADR 0026 F3, T251).
    import_destination: Option<PathBuf>,
    /// The running import's images and folders (ADR 0026 §3.4, T260): set at its `Planned`,
    /// filled at each `Placed` (`import_placed`), and `None` at its `Done`, when its worker has
    /// stopped, and while no import runs. While it is `Some`, a listing of a folder leaves out the
    /// images the import has not shown yet (`leave_out_waiting`).
    import_tabs: Option<ImportTabs>,
}

impl Loupe {
    /// Until it has been done once: asks the metadata worker for the result of its first ExifTool
    /// start, and when ExifTool is missing or too old shows one message window about it (ADR 0007
    /// §11, D9, T101). The window is shown from its own thread, so the frame is not held up.
    fn check_exiftool(&mut self, ctx: &egui::Context) {
        if self.exiftool_checked {
            return;
        }
        let Some(result) = self.metadata_worker.exiftool_version() else {
            ctx.request_repaint_after(EXIFTOOL_CHECK_INTERVAL);
            return;
        };
        self.exiftool_checked = true;
        let Some((title, text)) = exiftool_message(&result) else {
            return;
        };
        let shown = std::thread::Builder::new()
            .name("pw-exiftool-message".into())
            .spawn(move || {
                let _ = rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Warning)
                    .set_title(title)
                    .set_description(text)
                    .set_buttons(rfd::MessageButtons::Ok)
                    .show();
            });
        if let Err(error) = shown {
            eprintln!("rawstride: the ExifTool message could not be shown: {error}");
        }
    }

    /// Starts a due check on the first frame and polls the worker on subsequent frames.
    fn poll_update_check(&mut self, ctx: &egui::Context) {
        if !self.update_startup_done {
            self.update_startup_done = true;
            if self.settings.check_updates_at_startup
                && let Some(path) = last_check_path()
                && let Some(now) = startup_check_time(
                    self.settings.check_updates_at_startup,
                    load_last_check(&path),
                    unix_now(),
                )
            {
                if let Err(error) = save_last_check(&path, now) {
                    eprintln!("rawstride: the update check time could not be saved: {error}");
                }
                match start_check() {
                    Ok(receiver) => self.update_checks.start_at_startup(receiver),
                    Err(error) => eprintln!("rawstride: the update check could not start: {error}"),
                }
            }
        }
        if self.update_checks.poll() {
            ctx.request_repaint_after(UPDATE_POLL_INTERVAL);
        }
    }

    /// Opens the settings window with the settings in use, on `page` (T278). Not while the
    /// metadata window holds the program (D16), and not while it is open already, so an open
    /// window keeps its page.
    fn open_settings_window(&mut self, page: SettingsPage) {
        if self.metadata_window.is_none() && self.settings_window.is_none() {
            self.settings_window = Some(self.settings.clone());
            self.settings_page = page;
            self.settings_opening = self.settings_opening.wrapping_add(1);
            // The page Keyboard Shortcuts and the suffixes' field (ADR 0017 U8-Q7, U8-Q10, T281).
            self.settings_keys = Some(self.key_map.clone());
            self.key_wait = None;
            self.key_refusal = None;
            // A new window id each opening starts its scroll area at 0 (U8-Q15, T286).
            self.key_scroll_x = 0.0;
            self.suffixes_text = companion_suffixes_field(&self.settings.shell.companion_suffixes);
            self.profile_texts = self
                .settings
                .external_programs
                .iter()
                .map(|program| ProfileTexts::from_profile(&program.profile))
                .collect();
        }
    }

    /// Ends the page Keyboard Shortcuts' state when the Settings window closes (Save or Cancel,
    /// T281).
    fn close_key_page(&mut self) {
        self.settings_keys = None;
        self.key_wait = None;
        self.key_refusal = None;
        self.suffixes_text.clear();
        self.profile_texts.clear();
    }

    /// Takes the next key press for a waiting Change of the page Keyboard Shortcuts (ADR 0017
    /// U8-Q7, T281), at the top of `ui()` before anything is drawn: while a Change waits every key
    /// event is taken out of the input, so neither the library's F5, the key loop nor a focused
    /// button (Enter or Space) sees it. The first press of a key that is not a modifier itself is
    /// used: Escape cancels, a chord the copy accepts ends the Change, a refused one is named on
    /// the row and the Change goes on waiting.
    fn take_key_for_change(&mut self, ctx: &egui::Context) {
        let Some(wait) = self.key_wait else {
            return;
        };
        let Some(map) = self.settings_keys.as_mut() else {
            self.key_wait = None;
            return;
        };
        let mut waiting = true;
        let mut refusal = None;
        let mut taken = false;
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                if !matches!(event, egui::Event::Key { .. }) {
                    return true;
                }
                if waiting {
                    match take_key_press(map, wait, event) {
                        KeyPress::Skipped => {}
                        KeyPress::Cancelled => waiting = false,
                        KeyPress::Taken => {
                            waiting = false;
                            taken = true;
                        }
                        KeyPress::Refused(reason) => refusal = Some(reason),
                    }
                }
                false
            });
        });
        if !waiting {
            self.key_wait = None;
        }
        if taken {
            self.key_refusal = None;
        } else if let Some(reason) = refusal {
            self.key_refusal = Some((wait, reason));
        }
    }

    /// Save of the page Keyboard Shortcuts (ADR 0017 U8-Q6, U8-Q7, T281): the copy is put in use
    /// and, only when it differs from the map in use, written to `keys.txt`, so a Save of other
    /// settings never rewrites a hand-written file. A failed write shows its own warning; the keys
    /// still apply until RawStride closes.
    fn save_key_page(&mut self, map: KeyMap) {
        if map == self.key_map {
            return;
        }
        self.key_map = map;
        let saved = match &self.keys_path {
            Some(path) => save_key_map(path, &self.key_map).map_err(|error| error.to_string()),
            None => Err(settings_text(SettingsText::NoFolder).to_string()),
        };
        if let Err(error) = saved {
            show_warning(
                settings_text(SettingsText::Title),
                keys_save_error_text(&error),
            );
        }
    }

    /// "Spara" in the settings window (T106): the settings apply at once (ratings, the metadata
    /// window and the next import) and are saved to the file. When they cannot be saved, they
    /// still apply until RawStride closes and a message says so. The metadata window reads its
    /// image when it opens, so no read made with the old settings is kept (it cannot be open
    /// while the settings window is).
    fn save_settings_window(&mut self, chosen: Settings) {
        let old_auto_exposure_at_start = self.settings.shell.auto_exposure_at_start;
        self.exposure.follow_setting(
            old_auto_exposure_at_start,
            chosen.shell.auto_exposure_at_start,
        );
        // The settings window uses a copy of the layout. Take its theme, companion suffixes
        // (T281) and Preview settings while saving the current window and columns (T109).
        let chosen = Settings {
            shell: ShellSettings {
                theme: chosen.shell.theme,
                companion_suffixes: chosen.shell.companion_suffixes,
                sharpening: chosen.shell.sharpening,
                shadows_amount: chosen.shell.shadows_amount,
                auto_exposure_at_start: chosen.shell.auto_exposure_at_start,
                levels: chosen.shell.levels,
                focus_threshold: chosen.shell.focus_threshold,
                mark_colours: chosen.shell.mark_colours,
                histogram_scale: chosen.shell.histogram_scale,
                ..self.settings.shell.clone()
            },
            ..chosen
        };
        if chosen.shell.levels != self.settings.shell.levels {
            self.core.set_levels(chosen.shell.levels);
            self.second_core.set_levels(chosen.shell.levels);
            self.histograms.set_levels(chosen.shell.levels);
        }
        if chosen.shell.focus_threshold != self.settings.shell.focus_threshold {
            self.core.set_focus_threshold(chosen.shell.focus_threshold);
            self.second_core
                .set_focus_threshold(chosen.shell.focus_threshold);
        }
        self.settings = chosen.clone();
        self.pending_options = Some(chosen.edit_options());
        self.send_pending_options();
        let saved = match &self.settings_path {
            Some(path) => save_settings_with_library(path, &chosen, &self.library.saved())
                .map_err(|error| error.to_string()),
            None => Err(settings_text(SettingsText::NoFolder).to_string()),
        };
        if let Err(error) = saved {
            show_warning(
                settings_text(SettingsText::Title),
                settings_save_error_text(&error),
            );
        }
    }

    /// Sends new options to the metadata worker (`set_options`, T98); kept for the next frame
    /// while its queue is full. Returns whether options still wait.
    fn send_pending_options(&mut self) -> bool {
        let Some(options) = self.pending_options else {
            return false;
        };
        match self.metadata_worker.set_options(options) {
            Ok(()) => self.pending_options = None,
            Err(rawstride_metadata::SubmitError::QueueFull) => {}
            Err(rawstride_metadata::SubmitError::Stopped) => {
                eprintln!("rawstride: the metadata worker has stopped; the settings were not sent");
                self.pending_options = None;
            }
        }
        self.pending_options.is_some()
    }

    /// The window "About RawStride" (ADR 0031 RL-Q9, T225): the version, the commit and the
    /// licence notice of GPL-3.0 §0. Every text comes from `about_text` (`shell_text.rs`); the
    /// rows are selectable labels that wrap. No ✕ and no key: only Close closes it. Nothing is
    /// opened, read from disk or from the network.
    fn draw_about_window(&mut self, ctx: &egui::Context) {
        if !self.about_window {
            return;
        }
        let mut close = false;
        // In the middle of the program's window (owner, 2026-12-04); still movable.
        egui::Window::new(about_text(AboutText::Title))
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .collapsible(false)
            .resizable(false)
            .default_width(ABOUT_WINDOW_WIDTH)
            .max_width(ABOUT_WINDOW_WIDTH)
            .show(ctx, |ui| {
                let label = |ui: &mut egui::Ui, text: AboutText<'_>| {
                    ui.add(egui::Label::new(about_text(text)).wrap());
                };
                label(ui, AboutText::Version { version: VERSION });
                label(ui, AboutText::Commit { commit: COMMIT });
                ui.add_space(PANEL_ROW_SPACING);
                label(ui, AboutText::Copyright { authors: AUTHORS });
                label(ui, AboutText::Licence);
                label(ui, AboutText::Warranty);
                label(ui, AboutText::LicenceFile);
                label(
                    ui,
                    AboutText::Source {
                        repository: REPOSITORY,
                    },
                );
                label(ui, AboutText::ThirdParty);
                ui.add_space(PANEL_ROW_SPACING);
                close = ui.button(about_text(AboutText::Close)).clicked();
            });
        if close {
            self.about_window = false;
        }
    }

    /// Draws the non-modal window for a check requested from the Help menu (T432).
    fn draw_update_window(&mut self, ctx: &egui::Context) {
        let Some(window) = self.update_checks.window().cloned() else {
            return;
        };
        let mut open_page = None;
        let mut close = false;
        // In the middle of the program's window (owner's hand check, 2026-12-04); still movable.
        egui::Window::new(update_window_title())
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .collapsible(false)
            .resizable(false)
            .default_width(ABOUT_WINDOW_WIDTH)
            .max_width(ABOUT_WINDOW_WIDTH)
            .show(ctx, |ui| {
                let label = |ui: &mut egui::Ui, text| {
                    ui.add(egui::Label::new(update_text(text)).wrap());
                };
                match window {
                    UpdateWindow::Checking => {
                        label(ui, UpdateText::Checking);
                        ui.spinner();
                    }
                    UpdateWindow::Done(Ok(CheckOutcome::Newer {
                        current,
                        latest,
                        page,
                    })) => {
                        label(
                            ui,
                            UpdateText::Newer {
                                latest: &version_text(latest),
                                current: &version_text(current),
                            },
                        );
                        if ui.button(update_text(UpdateText::OpenPage)).clicked() {
                            open_page = Some(page);
                        }
                    }
                    UpdateWindow::Done(Ok(CheckOutcome::UpToDate { current, .. })) => {
                        label(
                            ui,
                            UpdateText::UpToDate {
                                current: &version_text(current),
                            },
                        );
                    }
                    UpdateWindow::Done(Err(error)) => {
                        label(ui, UpdateText::Failed);
                        ui.add(egui::Label::new(update_error_text(&error)).wrap());
                    }
                }
                ui.add_space(PANEL_ROW_SPACING);
                close = ui.button(update_text(UpdateText::Close)).clicked();
            });
        if let Some(page) = open_page {
            open_update_page(&page);
        }
        if close {
            self.update_checks.close_window();
            ctx.request_repaint();
        }
    }

    /// The resizable Settings window has a page menu on the left, a scroll area for each page,
    /// and a full-width button panel below them (ADR 0017 U16, T360). Restore Defaults applies to
    /// the current page's draft. Save applies and saves the draft.
    fn draw_settings_window(&mut self, ctx: &egui::Context) {
        let Some(mut chosen) = self.settings_window.clone() else {
            return;
        };
        let mut page = self.settings_page;
        let mut save = false;
        let mut cancel = false;
        // The clicks of the program rows and of "Add…", applied after the rows are drawn.
        let mut move_up = None;
        let mut remove = None;
        let mut add_program = false;
        // The clicks of the page Metadata Window, applied after its rows are drawn (T278).
        let mut layout_clicks: Vec<LayoutClick> = Vec::new();
        let mut restore_defaults = false;
        // The page Keyboard Shortcuts (T281): its clicks, applied to the copy of the map after
        // drawing, and whether the pointer is on the waiting slot's Change.
        let mut key_clicks: Vec<KeyClick> = Vec::new();
        let mut restore_keys = false;
        let mut restore_preview = false;
        let mut restore_marks = false;
        let mut wait_hovered = false;
        let pointer_pressed = ctx.input(|input| input.pointer.any_pressed());
        let keys = self.settings_keys.clone();
        let key_wait = self.key_wait;
        let key_refusal = self.key_refusal;
        let mut suffixes = self.suffixes_text.clone();
        let mut profile_texts = self.profile_texts.clone();
        let patterns_ok = profile_texts.iter().all(|texts| texts.profile().is_ok());
        // The page Keyboard Shortcuts' table (ADR 0017 U8-Q15, T286): the Action column's kept
        // width and the rows' horizontal scroll offset of the last frame; what the drag and the
        // scroll area give leaves the window in the two locals and is written after it.
        let key_width = self.settings.shell.key_action_width as f32;
        let key_scroll_x = self.key_scroll_x;
        let mut dragged_key_width: Option<f32> = None;
        let mut new_key_scroll_x: Option<f32> = None;
        // ADR 0017 U8-Q14, T283: larger, resizable, in the middle of the program's window; a new
        // id each opening, so egui remembers neither the last size nor the last place.
        let screen = ctx.content_rect();
        let size = settings_window_size(screen.size());
        egui::Window::new(settings_text(SettingsText::Title))
            .collapsible(false)
            .id(egui::Id::unique(("settings-window", self.settings_opening)))
            .resizable(true)
            .min_size(SETTINGS_WINDOW_MIN)
            .default_size(size)
            .default_pos(screen.center() - size / 2.0)
            .show(ctx, |ui| {
                // Draw the buttons first so the bottom panel spans the full window.
                egui::Panel::bottom("settings-window-buttons")
                    .resizable(false)
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        ui.add_space(PANEL_ROW_SPACING);
                        match page {
                            SettingsPage::MetadataWindow => {
                                restore_defaults = ui
                                    .button(settings_text(SettingsText::RestoreDefaults))
                                    .clicked();
                                ui.add_space(PANEL_ROW_SPACING);
                            }
                            SettingsPage::KeyboardShortcuts => {
                                restore_keys = ui
                                    .button(settings_text(SettingsText::RestoreDefaults))
                                    .clicked();
                                ui.add_space(PANEL_ROW_SPACING);
                            }
                            SettingsPage::Preview => {
                                restore_preview = ui
                                    .button(settings_text(SettingsText::RestoreDefaults))
                                    .clicked();
                                ui.add_space(PANEL_ROW_SPACING);
                            }
                            SettingsPage::MarksAndHistogram => {
                                restore_marks = ui
                                    .button(settings_text(SettingsText::RestoreDefaults))
                                    .clicked();
                                ui.add_space(PANEL_ROW_SPACING);
                            }
                            SettingsPage::General | SettingsPage::ExternalPrograms => {}
                        }
                        ui.horizontal(|ui| {
                            save = ui
                                .add_enabled(
                                    patterns_ok,
                                    egui::Button::new(settings_text(SettingsText::Save)),
                                )
                                .on_disabled_hover_text(settings_text(SettingsText::PatternInvalid))
                                .clicked();
                            cancel = ui.button(settings_text(SettingsText::Cancel)).clicked();
                        });
                    });
                let font = egui::TextStyle::Button.resolve(ui.style());
                let names = SettingsPage::ALL.map(|page| {
                    ui.painter().layout_no_wrap(
                        settings_text(SettingsText::Page(page)).to_owned(),
                        font.clone(),
                        egui::Color32::PLACEHOLDER,
                    )
                });
                let name_widths = names.each_ref().map(|name| name.size().x);
                let menu_width = settings_menu_width(&name_widths, ui.spacing().button_padding.x);
                egui::Panel::left("settings-pages")
                    .resizable(false)
                    .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                        right: 8,
                        ..Default::default()
                    }))
                    .exact_size(menu_width + 8.0)
                    .show(ui, |ui| {
                        // The separator uses a point of the panel's margin.
                        ui.set_width(menu_width);
                        ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                            for (each, name) in SettingsPage::ALL.into_iter().zip(names) {
                                if ui.selectable_label(page == each, name).clicked() {
                                    page = each;
                                    // The bottom panel picks up the page change next frame.
                                    ui.ctx().request_repaint();
                                }
                            }
                        });
                    });
                // Every page in one scroll area that fills the rest of the window, so its content
                // never grows the window and a small window scrolls (T283).
                let scroll_id = match page {
                    SettingsPage::General => "settings-general",
                    SettingsPage::ExternalPrograms => "settings-external-programs",
                    SettingsPage::MetadataWindow => "settings-metadata-window",
                    SettingsPage::KeyboardShortcuts => "settings-keyboard-shortcuts",
                    SettingsPage::Preview => "settings-preview",
                    SettingsPage::MarksAndHistogram => "settings-marks-and-histogram",
                };
                // The page Keyboard Shortcuts: its widths worked out with the page's width before
                // the scroll area, then the heading row above it, which stays at the top while the
                // rows scroll (U8-Q15, T286). A drag's width is used from the next frame, so the
                // heading and the rows always have the same widths.
                let key_table = match (page, &keys) {
                    (SettingsPage::KeyboardShortcuts, Some(map)) => {
                        let page_width = ui.available_width();
                        let columns = key_columns(ui, map, key_width, page_width);
                        if let Some(width) = draw_key_heading(ui, columns, key_scroll_x) {
                            dragged_key_width =
                                Some(key_action_width(width, page_width, columns.keys_width()));
                        }
                        Some(columns)
                    }
                    _ => None,
                };
                // Only the page Keyboard Shortcuts scrolls sideways (T286).
                let scroll_area = if page == SettingsPage::KeyboardShortcuts {
                    egui::ScrollArea::both()
                } else {
                    egui::ScrollArea::vertical()
                };
                let scrolled = scroll_area
                    .id_salt(scroll_id)
                    .auto_shrink([false, false])
                    .show(ui, |ui| match page {
                        SettingsPage::General => {
                            self.draw_settings_card(ui, None, |ui| {
                                draw_general_settings(ui, &mut chosen, &mut suffixes);
                            });
                        }
                        SettingsPage::ExternalPrograms => self.draw_settings_card(ui, None, |ui| {
                            if chosen.external_programs.is_empty() {
                                ui.label(settings_text(SettingsText::NoPrograms));
                            }
                            for (index, program) in chosen.external_programs.iter_mut().enumerate()
                            {
                                if index > 0 {
                                    ui.add_space(PANEL_ROW_SPACING);
                                }
                                ui.push_id(index, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        with_field_border(ui, |ui| {
                                            ui.text_edit_singleline(&mut program.name)
                                        });
                                        let up =
                                            egui::Button::new(settings_text(SettingsText::MoveUp));
                                        if ui.add_enabled(index > 0, up).clicked() {
                                            move_up = Some(index);
                                        }
                                        if ui
                                            .button(settings_text(SettingsText::RemoveProgram))
                                            .clicked()
                                        {
                                            remove = Some(index);
                                        }
                                    });
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(program.path.display().to_string())
                                                .small(),
                                        )
                                        .wrap(),
                                    );
                                    if let Some(texts) = profile_texts.get_mut(index) {
                                        settings_grid("program-profile").show(ui, |ui| {
                                            let label = ui.add(egui::Label::new(settings_text(
                                                SettingsText::EditFileRule,
                                            )));
                                            with_field_border(ui, |ui| {
                                                ui.text_edit_singleline(&mut texts.edit_file)
                                            })
                                            .labelled_by(label.id);
                                            ui.end_row();
                                            let label = ui.add(egui::Label::new(settings_text(
                                                SettingsText::ExportRule,
                                            )));
                                            with_field_border(ui, |ui| {
                                                ui.text_edit_singleline(&mut texts.export)
                                            })
                                            .labelled_by(label.id);
                                            ui.end_row();
                                        });
                                        for field in [&texts.edit_file, &texts.export] {
                                            if let Err(error) = ProfileTexts::check(field) {
                                                ui.colored_label(
                                                    ui.visuals().error_fg_color,
                                                    pattern_error_text(error),
                                                );
                                            }
                                        }
                                        if ui
                                            .button(settings_text(SettingsText::UseDxoProfile))
                                            .clicked()
                                        {
                                            *texts = ProfileTexts::dxo_photolab();
                                        }
                                        if texts.is_dxo_photolab() {
                                            draw_settings_note(ui, SettingsText::DxoSyncNote);
                                        }
                                    }
                                });
                            }
                            let room = chosen.external_programs.len() < MAX_EXTERNAL_PROGRAMS;
                            add_program = ui
                                .add_enabled(
                                    room,
                                    egui::Button::new(settings_text(SettingsText::AddProgram)),
                                )
                                .on_disabled_hover_text(external_program_limit_text(
                                    MAX_EXTERNAL_PROGRAMS,
                                ))
                                .clicked();
                            ui.add_space(PANEL_ROW_SPACING);
                            draw_settings_note(ui, SettingsText::ProfileNote);
                        }),
                        SettingsPage::MetadataWindow => {
                            self.draw_settings_card(ui, None, |ui| {
                                layout_clicks = draw_layout_rows(ui, &chosen.editor_layout);
                            });
                        }
                        SettingsPage::KeyboardShortcuts => {
                            if let (Some(map), Some(columns)) = (&keys, key_table) {
                                (key_clicks, wait_hovered) =
                                    draw_key_rows(ui, map, columns, key_wait, key_refusal);
                            }
                        }
                        SettingsPage::Preview => {
                            self.draw_settings_card(
                                ui,
                                Some(settings_text(SettingsText::SharpeningHeading)),
                                |ui| draw_sharpening_section(ui, &mut chosen.shell.sharpening),
                            );
                            ui.add_space(PANEL_ROW_SPACING);
                            self.draw_settings_card(
                                ui,
                                Some(settings_text(SettingsText::ShadowsHeading)),
                                |ui| draw_shadows_section(ui, &mut chosen.shell.shadows_amount),
                            );
                            ui.add_space(PANEL_ROW_SPACING);
                            self.draw_settings_card(
                                ui,
                                Some(settings_text(SettingsText::ExposureHeading)),
                                |ui| {
                                    draw_exposure_section(
                                        ui,
                                        &mut chosen.shell.auto_exposure_at_start,
                                    )
                                },
                            );
                        }
                        SettingsPage::MarksAndHistogram => {
                            self.draw_settings_card(
                                ui,
                                Some(settings_text(SettingsText::MarksHeading)),
                                |ui| {
                                    draw_marks_section(
                                        ui,
                                        &mut chosen.shell.levels,
                                        &mut chosen.shell.focus_threshold,
                                        &mut chosen.shell.mark_colours,
                                    );
                                },
                            );
                            ui.add_space(PANEL_ROW_SPACING);
                            self.draw_settings_card(
                                ui,
                                Some(settings_text(SettingsText::HistogramHeading)),
                                |ui| draw_histogram_section(ui, &mut chosen.shell.histogram_scale),
                            );
                        }
                    });
                if page == SettingsPage::KeyboardShortcuts {
                    new_key_scroll_x = Some(scrolled.state.clamped_offset().x);
                }
            });
        self.settings_page = page;
        // Kept like the side columns' widths: not in the window's copy, so Save keeps it and
        // Cancel does not undo it; `on_exit` saves it (U8-Q15, T286).
        if let Some(width) = dragged_key_width {
            self.settings.shell.key_action_width = width.round().max(0.0) as u32;
        }
        if let Some(offset) = new_key_scroll_x {
            self.key_scroll_x = offset;
        }
        self.suffixes_text = suffixes;
        // A waiting Change is cancelled by a pointer press anywhere but on its own Change (whose
        // click cancels it below) and by another page (T281).
        if (pointer_pressed && !wait_hovered) || page != SettingsPage::KeyboardShortcuts {
            self.key_wait = None;
        }
        if let Some(map) = self.settings_keys.as_mut() {
            if restore_keys {
                map.restore_defaults();
            }
            for click in key_clicks {
                match click {
                    KeyClick::Change(slot) => {
                        self.key_wait = (key_wait != Some(slot)).then_some(slot);
                        self.key_refusal = None;
                    }
                    KeyClick::Clear(slot) => map.clear(slot.action, slot.slot),
                }
            }
        }
        // Only the layout; the sections' open or collapsed state (the `editor_*` keys) stays.
        if restore_defaults {
            chosen.editor_layout = EditorLayout::default();
        }
        if restore_preview {
            restore_preview_defaults(&mut chosen.shell);
        }
        if restore_marks {
            restore_marks_defaults(&mut chosen.shell);
        }
        for click in layout_clicks {
            let layout = &mut chosen.editor_layout;
            match click {
                LayoutClick::SectionShown(section, shown) => {
                    layout.set_section_shown(section, shown);
                }
                LayoutClick::SectionUp(section) => layout.move_section_up(section),
                LayoutClick::ItemShown(item, shown) => layout.set_item_shown(item, shown),
                LayoutClick::ItemUp(item) => layout.move_item_up(item),
            }
        }
        let programs = &mut chosen.external_programs;
        move_program_rows(programs, &mut profile_texts, move_up, remove);
        if add_program
            && programs.len() < MAX_EXTERNAL_PROGRAMS
            && let Some(path) = pick_program()
        {
            let name = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            programs.push(ExternalProgram {
                name,
                path,
                profile: EditorProfile::default(),
            });
            profile_texts.push(ProfileTexts::default());
        }
        if patterns_ok != profile_texts.iter().all(|texts| texts.profile().is_ok()) {
            ctx.request_repaint();
        }
        if save && apply_profile_texts(&mut chosen.external_programs, &profile_texts).is_ok() {
            // A name typed empty or with a `|` never reaches the file (T200).
            chosen.external_programs = tidied_programs(&chosen.external_programs);
            // The same rule as `settings.txt`: no valid entry gives the default list (U8-Q10).
            chosen.shell.companion_suffixes = parse_companion_suffixes(&self.suffixes_text);
            add_profile_suffixes(&mut chosen);
            // Saved without a Change that still waits (T281).
            let keys = self.settings_keys.take();
            self.settings_window = None;
            self.close_key_page();
            self.save_settings_window(chosen);
            // The editor profiles may have changed (T415).
            self.editor_files.clear();
            self.editor_files_read.clear();
            self.exports_stale = true;
            self.folder_watcher
                .set_suffixes(watched_suffixes(&self.settings.external_programs));
            if let Some(map) = keys {
                self.save_key_page(map);
            }
            ctx.set_theme(egui_theme(self.settings.shell.theme));
            ctx.request_repaint();
        } else if cancel {
            self.settings_window = None;
            self.close_key_page();
        } else {
            self.settings_window = Some(chosen);
            self.profile_texts = profile_texts;
        }
    }

    fn draw_settings_card(
        &self,
        ui: &mut egui::Ui,
        heading: Option<&str>,
        add: impl FnOnce(&mut egui::Ui),
    ) {
        settings_card(&palette(self.settings.shell.theme)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if let Some(heading) = heading {
                ui.heading(heading);
                ui.add_space(8.0);
            }
            add(ui);
        });
    }

    /// Whether the filter of the active tab can use the ratings (ADR 0014 Q7): they have been read,
    /// and the folder read did not fail. A read error counts as not ready, so an active filter
    /// shows nothing.
    fn ratings_ready(&self) -> bool {
        self.ratings_read && self.metadata.read_error().is_none()
    }

    /// `Tab::refilter` on the active tab with the shown ratings. Returns whether `visible` changed.
    fn refilter_active(&mut self, keep: Option<usize>) -> bool {
        let ready = self.ratings_ready();
        let cwd = std::env::current_dir().ok();
        let rating_of = tab_rating(&self.metadata, cwd.as_deref());
        self.tabs
            .active_mut()
            .is_some_and(|tab| tab.refilter(ready, &rating_of, keep))
    }

    /// `Tab::rated` on the active tab after an accepted rating key (ADR 0014 §2.2, amendment 1):
    /// the images that stopped matching leave at once. Returns whether `visible` changed.
    fn rated_active(&mut self) -> bool {
        let ready = self.ratings_ready();
        let cwd = std::env::current_dir().ok();
        let rating_of = tab_rating(&self.metadata, cwd.as_deref());
        self.tabs
            .active_mut()
            .is_some_and(|tab| tab.rated(ready, &rating_of))
    }

    /// A key move in the grid over the visible list (`Tab::grid_move`).
    fn grid_move(&mut self, nav: Navigation, extend: bool, visible_rows: usize) {
        let ready = self.ratings_ready();
        let columns = self.grid_columns;
        let cwd = std::env::current_dir().ok();
        let rating_of = tab_rating(&self.metadata, cwd.as_deref());
        if let Some(tab) = self.tabs.active_mut() {
            tab.grid_move(nav, extend, columns, visible_rows, ready, &rating_of);
        }
    }

    /// A click on the cell of file `index` (`Tab::click`).
    fn click(&mut self, index: usize, ctrl: bool, shift: bool) {
        let ready = self.ratings_ready();
        let cwd = std::env::current_dir().ok();
        let rating_of = tab_rating(&self.metadata, cwd.as_deref());
        if let Some(tab) = self.tabs.active_mut() {
            tab.click(index, ctrl, shift, ready, &rating_of);
        }
    }

    /// A right-click on the cell of file `index`, before its menu opens (`Tab::right_click`,
    /// ADR 0019 §2.9, E-Q16): the image becomes current, the marking is kept.
    fn right_click(&mut self, index: usize) {
        let ready = self.ratings_ready();
        let cwd = std::env::current_dir().ok();
        let rating_of = tab_rating(&self.metadata, cwd.as_deref());
        if let Some(tab) = self.tabs.active_mut() {
            tab.right_click(index, ready, &rating_of);
        }
    }

    /// A click on a button on the thumbnail of file `index` in the contact sheet (ADR 0017 §2.8,
    /// U15-Q4, T245). The image becomes current with the marking kept, as at a right click; its
    /// refilter can hide or unmark images, so the rest reads the tab as it is after it and acts
    /// only if the image is then current and shown. The rotations act as their keys do (on the
    /// marked when the image is marked); Preview opens with "only the marked" on when the image
    /// is marked and two or more are, else off, and the choice stays; Metadata… opens the window
    /// on the clicked image, also when it is not marked and others are. The marking is never
    /// changed.
    fn thumb_button_click(&mut self, ctx: &egui::Context, index: usize, button: ThumbButton) {
        self.right_click(index);
        let Some(tab) = self.tabs.active() else {
            return;
        };
        if tab.current != index || tab.position().is_none() {
            return;
        }
        let marked = tab.selection.marked_in(&tab.visible);
        let image_marked = marked.contains(&index);
        let file = tab.files.get(index).cloned();
        match button {
            ThumbButton::RotateLeft | ThumbButton::RotateRight => {
                self.run_command(ctx, button.command());
            }
            ThumbButton::Preview => {
                self.settings.shell.filmstrip_marked =
                    preview_only_marked(marked.len(), image_marked);
                self.switch_mode(ViewMode::Loupe);
            }
            ThumbButton::Metadata => {
                let Some(file) = file else {
                    return;
                };
                // Resolved as `metadata_subject` resolves it: the cache keys by resolved path.
                let path = match std::env::current_dir() {
                    Ok(cwd) => resolve_path(&cwd, &file),
                    Err(_) => file,
                };
                self.open_metadata_window_on(path);
            }
        }
    }

    /// A step in the preview over the visible list, or between the marked images with "only the
    /// marked" (`Tab::preview_move`, ADR 0014 §4.4 way C, ADR 0017 §2.2, T111); the marking is
    /// kept. The core follows the tab: `set_files` when the visible list changed, so the views of
    /// images still in the list are kept, otherwise `go`. With nothing visible, back to the grid
    /// (§2.3).
    fn loupe_move(&mut self, to: LoupeMove) {
        let ready = self.ratings_ready();
        let only_marked = self.settings.shell.filmstrip_marked;
        let cwd = std::env::current_dir().ok();
        let (changed, position) = {
            let rating_of = tab_rating(&self.metadata, cwd.as_deref());
            let Some(tab) = self.tabs.active_mut() else {
                return;
            };
            let before = tab.visible.clone();
            tab.preview_move(to, only_marked, ready, &rating_of);
            (tab.visible != before, tab.position())
        };
        match position {
            Some(position) if !changed => self.core.go(position),
            _ => {
                self.loupe_follows_visible();
            }
        }
    }

    /// A new filter for the active tab, as `setFilter` in `app.js`: refilter without keeping the
    /// current image. A shown loupe gets the new visible list (ADR 0014 §4.4), or returns to the grid
    /// when nothing is visible (§2.3).
    fn set_filter(&mut self, filter: Filter) {
        if self.tabs.active().is_none_or(|tab| tab.filter == filter) {
            return;
        }
        self.tabs.set_filter(filter);
        self.refilter_active(None);
        self.loupe_follows_visible();
    }

    /// Applies a search to the active tab (T342 point 3): nothing when it already is `text`;
    /// otherwise the refilter, the preview following and the contact sheet scrolled to the
    /// current image. T341's reads start by themselves.
    fn set_search(&mut self, text: &str) {
        if !set_tab_search(&mut self.tabs, text) {
            return;
        }
        self.refilter_active(None);
        self.loupe_follows_visible();
        self.scroll_request = self.tabs.active().and_then(Tab::position);
    }

    /// Applies the filter window's rows to the active tab (S4-Q1): on a change the tab is
    /// refiltered and the contact sheet scrolls to the current image, as `set_search`.
    fn set_rows(&mut self, rows: Vec<Row>) {
        if set_tab_rows(&mut self.tabs, rows) {
            self.refilter_active(None);
            self.loupe_follows_visible();
            self.scroll_request = self.tabs.active().and_then(Tab::position);
        }
    }

    /// Loads the active tab's search into the box when the tab, its folder or the number of
    /// tabs changed, or nothing is pending and the tab's search changed; a pending change is
    /// dropped then.
    fn sync_search_edit(&mut self) {
        let index = self.tabs.active_index();
        let count = self.tabs.tabs().len();
        let Some(tab) = self.tabs.active() else {
            self.search_tab = None;
            self.search_edit.clear();
            self.search_edited_at = None;
            self.search_focus_wanted = false;
            return;
        };
        let applied = tab.meta_filter.search();
        let reload = self.search_tab.as_ref().is_none_or(|shown| {
            shown.index != index
                || shown.count != count
                || shown.folder != tab.folder
                || (self.search_edited_at.is_none() && shown.applied != applied)
        });
        if reload {
            self.search_edit = applied.to_owned();
            self.search_edited_at = None;
            self.search_tab = Some(SearchTab {
                index,
                folder: tab.folder.clone(),
                count,
                applied: applied.to_owned(),
            });
        }
    }

    /// Applies the box's text and remembers it as applied.
    fn apply_search_edit(&mut self) {
        let text = self.search_edit.clone();
        self.set_search(&text);
        self.search_edited_at = None;
        if let Some(shown) = &mut self.search_tab {
            shown.applied = text;
        }
    }

    /// Applies the box's text when `search_apply_due`, otherwise asks for a repaint at the
    /// moment it is due.
    fn apply_search_when_due(&mut self, ctx: &egui::Context, took_key: bool) {
        let now = Instant::now();
        if search_apply_due(self.search_edited_at, now, took_key) {
            self.apply_search_edit();
            ctx.request_repaint();
        } else if let Some(edited_at) = self.search_edited_at {
            ctx.request_repaint_after(SEARCH_DELAY - now.duration_since(edited_at));
        }
    }

    /// Ctrl+F (S3-Q2, S3-Q13): with an active tab and no dialog open, the preview goes back to
    /// the contact sheet and the box asks for the keyboard. Returns `None` when nothing is
    /// done, or the position `switch_mode` gives when the preview was left.
    fn focus_search(&mut self, ctx: &egui::Context) -> Option<Option<usize>> {
        if self.tabs.active().is_none() || self.dialog_open() {
            return None;
        }
        let scroll_to = if self.in_preview() {
            Some(self.switch_mode(ViewMode::Grid))
        } else {
            None
        };
        self.search_focus_wanted = true;
        ctx.request_repaint();
        scroll_to
    }

    /// Opens the filter window with the active tab's rows (S4-Q2), from the preview through the
    /// contact sheet; nothing without a tab or with a dialog open. Gives the scroll position when
    /// it left the preview.
    fn open_filter_window(&mut self, ctx: &egui::Context) -> Option<Option<usize>> {
        let (open, back_to_sheet) = filter_window_opening(
            self.tabs.active().is_some(),
            self.dialog_open(),
            self.in_preview(),
        );
        let tab = self.tabs.active().filter(|_| open)?;
        let window = FilterWindowState {
            draft: FilterDraft::from_filter(&tab.meta_filter),
            index: self.tabs.active_index(),
            folder: tab.folder.clone(),
            escape: false,
        };
        let scroll_to = back_to_sheet.then(|| self.switch_mode(ViewMode::Grid));
        if let Some(id) = ctx.memory(|memory| memory.focused()) {
            ctx.memory_mut(|memory| memory.surrender_focus(id));
        }
        egui::Popup::close_all(ctx);
        self.filter_window = Some(window);
        ctx.request_repaint();
        scroll_to
    }

    /// Recomputes the active tab's visible list when `ratings_ready` has changed since the last
    /// time (ADR 0014 Q7): the list fills when the ratings are read, and empties under an active
    /// filter when the read fails. A preview left with nothing to show once the ratings are ready
    /// goes back to the contact sheet also when the list did not change (empty while they were
    /// read, empty after: a filter no file matches after a reload, ADR 0014 §2.3, T242 point 9.1).
    fn refilter_when_ratings_change(&mut self) {
        if !self.ratings_read
            && self.metadata.ratings_ready()
            && self.metadata.read_error().is_none()
        {
            self.ratings_read = true;
        }
        let ready = self.ratings_ready();
        if ready != self.last_ratings_ready {
            self.last_ratings_ready = ready;
            if self.refilter_active(None)
                || preview_must_leave(self.tabs.active(), ready, self.active_search_waiting())
            {
                self.loupe_follows_visible();
            }
        }
        // A tab an import made active before its ratings were read: the refilter above may have
        // moved its current image or view without the user, so its position is kept again
        // (ADR 0026 F-Q10, T262).
        if ready
            && let Some(folder) = self.tabs.active().and_then(|tab| tab.folder.clone())
            && self
                .import_tabs
                .as_ref()
                .is_some_and(|import| import.settling_in(&folder))
            && let Some(position) = self.import_position()
            && let Some(import) = self.import_tabs.as_mut()
        {
            import.shown(position, false);
        }
    }

    /// A sort chosen in the command bar or View ▸ Sort By (ADR 0017 U14, T138): remembered in
    /// `settings.txt` for every tab (U14-Q3) and applied at once to every tab whose keys are read
    /// (U14-Q5). Choosing the order the tabs are in already applies it again. No widget keeps the
    /// keyboard focus, as after a filter.
    fn set_sort(&mut self, ctx: &egui::Context, order: SortOrder) {
        if self.settings.shell.sort == order {
            self.tabs.forget_sort();
        } else {
            self.settings.shell.sort = order;
            if let Some(path) = &self.settings_path
                && let Err(error) =
                    save_settings_with_library(path, &self.settings, &self.library.saved())
            {
                eprintln!("rawstride: the sort order could not be saved: {error}");
            }
        }
        if let Some(id) = ctx.memory(|memory| memory.focused()) {
            ctx.memory_mut(|memory| memory.surrender_focus(id));
        }
        self.follow_sort(ctx);
    }

    /// The sort's follow-up of a frame (U14-Q4): takes the capture times that came back, asks
    /// for the active tab's missing ones when sorting by capture time, and applies the order to
    /// every tab whose keys are all read. A frame is asked for while reads are on their way.
    fn follow_sort(&mut self, ctx: &egui::Context) {
        while let Some(read) = self.capture_reader.try_recv() {
            if self.capture_reads.accept(&read.path) {
                self.record_capture(read);
            }
        }
        let rereads_pending = self.capture_rereads_in_flight();
        finish_capture_sort(
            &mut self.tabs,
            self.settings.shell.sort,
            &mut self.capture_done,
            &mut self.capture_sort_due,
            self.metadata.take_capture_batch_done(),
            rereads_pending,
        );
        if self.settings.shell.sort.key == SortKey::Capture {
            self.request_capture_times();
        }
        match self.sort_tabs(self.ratings_ready()) {
            SortChange::Unchanged => {}
            SortChange::Reordered => self.active_reordered(),
            // The contact sheet keeps its top image (ADR 0026 §2 point 5, T242).
            SortChange::Placed => {
                self.anchor_from_note();
                self.active_changed(false);
            }
        }
        if self.capture_sort_due
            || !self.capture_reads.capture_in_flight.is_empty()
            || self
                .tabs
                .active()
                .is_some_and(|tab| capture_sort_waiting(tab, self.settings.shell.sort))
        {
            ctx.request_repaint_after(CAPTURE_POLL_INTERVAL);
        }
    }

    /// Asks the reader for the capture times `capture_requests` names for the active tab. When
    /// the reader has stopped, a file counts as having no date, so the sort still completes.
    fn request_capture_times(&mut self) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let wanted = capture_requests(
            tab,
            self.settings.shell.sort,
            &self.capture_reads.capture_in_flight,
        );
        self.request_captures(wanted);
    }

    fn request_captures(&mut self, wanted: Vec<PathBuf>) {
        for path in wanted {
            self.request_capture(path, false);
        }
    }

    fn request_capture(&mut self, path: PathBuf, reread: bool) {
        let sent = self.capture_reader.request(path.clone());
        if let Some(read) = self.capture_reads.requested(path, reread, sent) {
            self.record_capture(read);
        }
    }

    /// Records a capture read's answer and notes it for the refilter when the active tab's filter
    /// needs Exif (T344 point 4a).
    fn record_capture(&mut self, read: CaptureRead) {
        self.tabs
            .record_capture(&read.path, read.time, read.exif.as_ref());
        self.capture_read_arrived = true;
        self.exif_arrived |= self.tabs.active().is_some_and(|tab| {
            tab.meta_filter.needs(Group::Exif) && tab.files.contains(&read.path)
        });
    }

    /// Delivers XMP capture reads from the metadata worker to sorting and filtering (ADR 0020 C2).
    fn follow_capture_reads(&mut self) {
        if let Some(exif_needed) = deliver_capture_reads(&mut self.tabs, &mut self.metadata) {
            self.exif_arrived |= exif_needed;
            self.capture_read_arrived = true;
        }
    }

    fn follow_capture_answers(&mut self) {
        let answers = self.metadata.take_capture_answers();
        if answers.is_empty() {
            return;
        }
        // Info reads the file again (ADR 0020 C5-Q8, T391).
        for answer in answers
            .iter()
            .filter(|answer| capture_answer_changes_file(answer))
        {
            self.exif.written(&answer.path);
        }
        let cwd = std::env::current_dir().ok();
        for path in capture_reread_paths(self.tabs.tabs(), cwd.as_deref(), &answers) {
            self.request_capture(path, true);
        }
    }

    fn capture_rereads_in_flight(&self) -> bool {
        self.capture_reads
            .rereads_in_flight(self.metadata.capture_rereads_pending())
    }

    /// Follows ADR 0022's reads for the active tab: what its applied filter needs (S2, S3) and
    /// the whole folder for the filter window's open value lists (S4-Q7, T345); delivers
    /// finished reads to their tabs.
    fn follow_filter_values(&mut self, ctx: &egui::Context) {
        let cwd = std::env::current_dir().ok();
        let cwd = cwd.as_deref();
        let answers = self.metadata.take_filter_answers();
        let had_answers = !answers.is_empty();
        for (path, result) in answers {
            apply_filter_answer(
                &mut self.tabs,
                cwd,
                &path,
                result.as_ref().map_err(String::as_str),
                self.metadata.write_pending(&path),
            );
        }
        let ended = !self.metadata.filter_read_in_flight() && !self.filter_read_paths.is_empty();
        if ended {
            self.tabs.end_filter_read(&self.filter_read_paths);
            self.filter_read_paths.clear();
        }
        if filter_read_changed(had_answers, ended, std::mem::take(&mut self.exif_arrived)) {
            self.refilter_after_filter_read();
        }
        // follow_sort already schedules a repaint for outstanding capture reads.
        if self.metadata.filter_read_in_flight() {
            ctx.request_repaint_after(CAPTURE_POLL_INTERVAL);
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let draft = self
            .filter_window
            .as_ref()
            .filter(|window| filter_window_tab_matches(window, &self.tabs))
            .map(|window| &window.draft);
        let (exif, mut iptc) = filter_read_scopes(&tab.meta_filter, draft);
        if self.metadata.filter_read_in_flight()
            || self.metadata.batch_running()
            || self.metadata.template_batch_progress().is_some()
        {
            iptc = ReadScope::None;
        }
        if exif == ReadScope::None && iptc == ReadScope::None {
            return;
        }
        let (filter_order, folder_order) = {
            let ratings_ready = self.ratings_ready();
            let rating_of = tab_rating(&self.metadata, cwd);
            let filter_order = (exif == ReadScope::Filter || iptc == ReadScope::Filter)
                .then(|| filter_read_order(tab, ratings_ready, &rating_of));
            let folder_order = (exif == ReadScope::Folder || iptc == ReadScope::Folder)
                .then(|| folder_read_order(tab, ratings_ready, &rating_of));
            (filter_order, folder_order)
        };
        let order = |scope| match scope {
            ReadScope::None => None,
            ReadScope::Filter => filter_order.as_deref(),
            ReadScope::Folder => folder_order.as_deref(),
        };
        let chunk = order(iptc).map_or_else(Vec::new, |paths| {
            tab.filter_values
                .iptc_chunk(paths, &tab_pending(&self.metadata, cwd))
        });
        if let Some(paths) = order(exif) {
            let mut wanted = tab.filter_values.exif_wanted(paths);
            wanted.retain(|p| !self.capture_reads.capture_in_flight.contains(p));
            self.request_captures(wanted);
            if self.exif_arrived {
                ctx.request_repaint();
            }
            if !self.capture_reads.capture_in_flight.is_empty() {
                ctx.request_repaint_after(CAPTURE_POLL_INTERVAL);
            }
        }
        if chunk.is_empty() {
            return;
        }
        let paths = chunk
            .iter()
            .map(|p| cwd.map_or_else(|| p.clone(), |cwd| resolve_path(cwd, p)))
            .collect();
        if let Some(tab) = self.tabs.active_mut() {
            match self
                .metadata
                .request_filter_values(&mut self.metadata_worker, paths)
            {
                Ok(()) => {
                    tab.filter_values.mark_in_flight(&chunk);
                    self.filter_read_paths = chunk;
                }
                Err(rawstride_metadata::SubmitError::QueueFull) => {}
                Err(rawstride_metadata::SubmitError::Stopped) => {
                    tab.filter_values.mark_unreadable(&chunk);
                    self.refilter_after_filter_read();
                }
            }
            ctx.request_repaint_after(CAPTURE_POLL_INTERVAL);
        }
    }

    /// Applies the latest answers to the active search, keeping the contact sheet's top image.
    fn refilter_after_filter_read(&mut self) {
        let Some(tab) = self.tabs.active().filter(|tab| tab.meta_filter.is_active()) else {
            return;
        };
        let was_empty = tab.visible.is_empty();
        self.anchor_from_note();
        let changed = self.refilter_active(None);
        if was_empty && let Some(position) = self.tabs.active().and_then(Tab::position) {
            self.scroll_request = Some(position);
        }
        if changed
            || preview_must_leave(
                self.tabs.active(),
                self.ratings_ready(),
                self.active_search_waiting(),
            )
        {
            self.loupe_follows_visible();
        }
    }

    fn active_search_waiting(&self) -> bool {
        self.tabs
            .active()
            .filter(|tab| tab.visible.is_empty() && tab.mode == ViewMode::Loupe)
            .is_some_and(|tab| {
                let cwd = std::env::current_dir().ok();
                search_waiting(
                    tab,
                    self.ratings_ready(),
                    &tab_rating(&self.metadata, cwd.as_deref()),
                )
            })
    }

    fn tab_search_counts(&self, tab: &Tab) -> Option<SearchCounts> {
        let cwd = std::env::current_dir().ok();
        search_counts(
            tab,
            self.ratings_ready(),
            &tab_rating(&self.metadata, cwd.as_deref()),
        )
    }

    /// `Tabs::follow_sort` with the chosen order, the shown ratings and the files' modification
    /// times. Returns what happened to the active tab: a file changed place by a new order, or by
    /// a placement of waiting files (T242), or neither.
    fn sort_tabs(&mut self, ratings_ready: bool) -> SortChange {
        let order = self.settings.shell.sort;
        let cwd = std::env::current_dir().ok();
        let rating_of = tab_rating(&self.metadata, cwd.as_deref());
        match self
            .tabs
            .follow_sort(order, ratings_ready, &rating_of, &modified_time)
        {
            SortFollow::Reordered { moved: true } => SortChange::Reordered,
            SortFollow::Placed { moved: true } => SortChange::Placed,
            _ => SortChange::Unchanged,
        }
    }

    /// After the active tab was reordered (U14-Q6), or its files changed by a move, an undo or a
    /// delete: the thumbnails already made follow their files to their new places and only the
    /// others are asked for (`active_changed`, ADR 0026 §3.5, T257), a shown preview gets the new
    /// list through `set_files` (its decoded images are kept, as after a filter), and the contact
    /// sheet scrolls to the current image.
    fn active_reordered(&mut self) {
        self.active_changed(true);
    }

    /// `active_reordered`; with `scroll` false (a placement of waiting files, ADR 0026 §2
    /// point 5, T242, or a listing that found files come or go, T251) the contact sheet does not
    /// scroll to the current image but keeps its top image. A preview that returned to the
    /// contact sheet still scrolls there.
    ///
    /// The thumbnails already made are kept (ADR 0026 §3.5, F4a, T257): a new generation is given
    /// to the worker without emptying its cache (`set_generation_keeping_cache`), the grid's
    /// ready, failed and no-preview cells and the textures move with their files
    /// (`ThumbGrid::carried`, `carried_map`), and a requested or new cell is asked for again
    /// (answered from the kept cache when it has the image). A file gone from the tab is
    /// forgotten in the cache, so a later file of the same name is not shown with the old image.
    /// The added files' stamps are kept (T254): the stamp taken before a file's first request
    /// stays the one to compare with, also when it is answered from the kept cache.
    fn active_changed(&mut self, scroll: bool) {
        self.exports_stale = true;
        let files = self
            .tabs
            .active()
            .map(|tab| tab.files.clone())
            .unwrap_or_default();
        self.thumb_generation = self.thumb_generation.wrapping_add(1);
        self.thumb_worker
            .set_generation_keeping_cache(self.thumb_generation);
        let (grid, moves) =
            self.thumb_grid
                .carried(self.thumb_generation, &self.thumb_files, &files);
        self.thumb_grid = grid;
        self.thumb_textures = carried_map(std::mem::take(&mut self.thumb_textures), &moves);
        for gone in files_gone(&self.thumb_files, &files) {
            self.thumb_worker.forget_path(&gone);
        }
        self.thumb_files = files;
        if self.tabs.active().map(|tab| tab.mode) == Some(ViewMode::Loupe) {
            if let Some(position) = self.loupe_follows_visible() {
                self.scroll_request = Some(position);
            }
        } else if scroll {
            self.scroll_request = self.tabs.active().and_then(Tab::position);
        }
    }

    /// Turns the last frame's note of the contact sheet into the pending anchor (ADR 0026 §2
    /// point 5, T242): before a relist or a placement of the active tab, when the note is that
    /// tab's, the tab shows the contact sheet and the note names images. Otherwise a pending
    /// anchor stays as it is (a note made while nothing was shown has no image to keep).
    fn anchor_from_note(&mut self) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        if tab.mode != ViewMode::Grid {
            return;
        }
        if let Some(note) = &self.grid_note
            && note.tab == self.tabs.active_index()
            && note.folder == tab.folder
            && !note.from_top.is_empty()
        {
            self.grid_anchor = Some(note.clone());
        }
    }

    /// The status bar's part while the active tab waits for its capture times (U14-Q4).
    fn sort_status(&self) -> Option<String> {
        let order = self.settings.shell.sort;
        let tab = self.tabs.active()?;
        if order.key != SortKey::Capture || tab.sorted == Some(order) || tab.files.is_empty() {
            return None;
        }
        Some(sorting_text(
            tab.capture.read_count(&tab.files),
            tab.files.len(),
        ))
    }

    /// Opens the view core on the visible images of the active tab and goes to the current one:
    /// opening the loupe from the grid and a tab load. A later change of the visible list goes
    /// through `loupe_follows_visible` instead. `files` are the tab's files resolved as the
    /// metadata cache keys them.
    fn open_loupe_core(&mut self, files: &[PathBuf]) {
        let Some(tab) = self.tabs.active() else {
            self.shown_files.clear();
            self.shown_export_times.clear();
            self.core.open_folder(Vec::new());
            return;
        };
        let paths: Vec<PathBuf> = tab
            .visible
            .iter()
            .filter_map(|&index| files.get(index).cloned())
            .collect();
        let position = tab.position().unwrap_or(0);
        (self.shown_files, self.shown_export_times) = self.preview_paths(paths);
        self.core.open_folder(self.shown_files.clone());
        self.core.go(position);
    }

    /// After the active tab's visible list changed while it shows the loupe (a filter change, the
    /// ratings becoming ready, a rating key, a step): `core.set_files` with the visible paths and the
    /// current position, so the views of images still in the list are kept and the next image
    /// comes from the prefetched views (ADR 0014 §4.4 way C). With nothing visible, stays in the
    /// preview with an empty view while the search waits, then returns to the grid (§2.3).
    /// Returns the position the grid should scroll to when it returned to the grid.
    fn loupe_follows_visible(&mut self) -> Option<usize> {
        self.sync_visible_preview(true)
    }

    /// Export updates revisit the list when an export was rewritten or the current position changed.
    fn sync_visible_preview(&mut self, go_if_unchanged: bool) -> Option<usize> {
        let (mode, position) = self.tabs.active().map(|tab| (tab.mode, tab.position()))?;
        if mode != ViewMode::Loupe {
            return None;
        }
        let Some(position) = position else {
            if self.active_search_waiting() {
                if !self.shown_files.is_empty() {
                    self.shown_files.clear();
                    self.shown_export_times.clear();
                    self.core.set_files(Vec::new(), 0);
                }
                return None;
            }
            return self.switch_mode(ViewMode::Grid);
        };
        let tab = self.tabs.active()?;
        match resolve_paths(&tab.files) {
            Ok(files) => {
                let paths: Vec<PathBuf> = tab
                    .visible
                    .iter()
                    .filter_map(|&index| files.get(index).cloned())
                    .collect();
                let (paths, times) = self.preview_paths(paths);
                let changed = rewritten_exports(&self.shown_export_times, &times);
                if paths != self.shown_files || !changed.is_empty() {
                    self.shown_files = paths;
                    self.shown_export_times = times;
                    self.core
                        .set_files_reloading(self.shown_files.clone(), position, changed);
                } else if go_if_unchanged {
                    self.core.go(position);
                }
            }
            Err(error) => self.message = Some(error),
        }
        None
    }

    fn open_import(&mut self) {
        if self.import_dialog.is_some() {
            self.import_hidden = false;
            return;
        }
        self.import_hidden = false;
        self.import_dialog = Some(ImportDialog::new(self.last_form.clone()));
        self.import_submit_error = None;
        let mut card_refresh = CardRefresh::new(Instant::now());
        if let Err(error) = self.import_worker.cards() {
            // Counted as answered, so the timer asks again after the interval (T161).
            card_refresh.answered();
            self.import_submit_error = Some(submit_error_text(error));
        }
        self.card_refresh = Some(card_refresh);
    }

    fn close_import(&mut self) {
        if let Some(dialog) = self.import_dialog.take() {
            self.last_form = dialog.form().clone();
            // "Copy new images only" and the template are remembered in the settings (T158,
            // T295).
            self.settings.shell.import_incremental = self.last_form.incremental;
            self.settings.shell.import_template = self.last_form.template.clone();
        }
        // A read of the template still waited for is dropped; its answer is ignored (T295). An
        // edit for this import is dropped too: a closed dialog never keeps it, and the settings
        // keep only the file (U13-Q21, T298).
        self.import_template_wait = None;
        self.import_template_edit = None;
        self.import_hidden = false;
        self.card_refresh = None;
    }

    /// The start button or Enter (a template clears no field, ADR 0017 U13, T294); nothing while
    /// the template file is read (T295).
    fn request_import_start(&mut self) {
        let Some(dialog) = self.import_dialog.as_ref() else {
            return;
        };
        if !dialog.can_start() || self.import_template_wait.is_some() {
            return;
        }
        self.start_import();
    }

    /// Start (U13-Q6, T295): without a template, and for a run that only marks the card, the
    /// import runs at once. With one, a file that is not there stops it with a submit error;
    /// otherwise the file is sent to the template thread and the import waits for its answer
    /// (`import_template_read`), nothing copied until then. With an edit for this import that
    /// applies (U13-Q21, T298), a run that copies runs at once with it: no file is checked or read,
    /// the checks were made at Use for This Import.
    fn start_import(&mut self) {
        let Some(dialog) = self.import_dialog.as_ref() else {
            return;
        };
        if !dialog.marks_only()
            && let Some(edit) = self
                .import_template_edit
                .as_ref()
                .filter(|edit| edit.applies(dialog.form().template.as_deref()))
        {
            let template = edit.template.clone();
            self.run_import(Some(template));
            return;
        }
        let template = if dialog.marks_only() {
            None
        } else {
            dialog.form().template.clone()
        };
        let Some(path) = template else {
            self.run_import(None);
            return;
        };
        if let Some(error) = missing_template_error(&path) {
            self.import_submit_error = Some(error);
            return;
        }
        match self.template_io.as_mut().map(|io| io.load(path.clone())) {
            Some(Ok(id)) => {
                self.import_template_wait = Some(ImportTemplateWait { id, path });
                self.import_submit_error = None;
            }
            Some(Err(_)) | None => {
                self.import_submit_error =
                    Some(template_reader_stopped_text(&file_name_text(&path)));
            }
        }
    }

    /// The answer to the import's read of its template file `path` (T295): an error stops the
    /// import with its submit error. A template runs the import with it, unless the dialog can no
    /// longer start or its template is no longer `path`; the answer is then dropped.
    fn import_template_read(&mut self, path: &Path, answer: Result<TemplateFile, String>) {
        let Some(dialog) = self.import_dialog.as_ref() else {
            return;
        };
        if !dialog.can_start() || dialog.form().template.as_deref() != Some(path) {
            return;
        }
        match answer {
            Ok(template) => self.run_import(Some(template)),
            Err(error) => self.import_submit_error = Some(error),
        }
    }

    /// The import itself, with the template read at Start (`None`: no template): the dialog's
    /// start, the eject preparation, the watcher and the worker's run.
    fn run_import(&mut self, template: Option<TemplateFile>) {
        let request = self.import_dialog.as_mut().and_then(ImportDialog::start);
        let Some(DialogRequest::Run { form }) = request else {
            return;
        };
        let previous_tabs = self.tabs.clone();
        let (source, destination) = (form.source.clone(), form.dest.clone());
        let active_cleared = form.eject && self.tabs.clear_inside(Path::new(form.source.trim()));
        if active_cleared {
            self.load_active_tab();
        }
        if form.eject {
            // The drive the worker ejects, from the source as written (T248): its watches end
            // before the import starts, so they do not keep the card busy.
            self.ejecting_drive = rawstride_ingest::drive_of(Path::new(form.source.trim()));
            self.follow_tab_folders();
            if !self.folder_watcher.wait_until_applied(EJECT_WATCH_WAIT) {
                eprintln!(
                    "rawstride: the watches on the drive to eject did not end within {} s",
                    EJECT_WATCH_WAIT.as_secs()
                );
            }
        }
        match self
            .import_worker
            .run(form, self.settings.edit_options(), template)
        {
            Ok(id) => {
                if let Some(dialog) = &mut self.import_dialog {
                    dialog.sent(id);
                }
                self.tasks.import_started(id, &source, &destination);
                // A tab inside the destination is not listed from disk while the import runs
                // (`disk_listing_held`, T251).
                let written = destination.trim();
                self.import_destination = (!written.is_empty()).then(|| PathBuf::from(written));
                self.import_submit_error = None;
            }
            Err(error) => {
                self.tabs = previous_tabs;
                self.ejecting_drive = None;
                if active_cleared {
                    self.load_active_tab();
                }
                if let Some(dialog) = &mut self.import_dialog {
                    dialog.disconnected();
                }
                self.import_submit_error = Some(submit_error_text(error));
            }
        }
    }

    /// Gives the folder watcher the tabs' folders when they differ from the last set given
    /// (ADR 0026 §3.2, T248), leaving out the drive of an import that will eject it. Does not
    /// wait.
    fn follow_tab_folders(&mut self) {
        let open = self
            .tabs
            .tabs()
            .iter()
            .filter_map(|tab| tab.folder.as_ref());
        if open.clone().ne(self.open_editor_folders.iter()) {
            self.open_editor_folders = open.cloned().collect();
            // Closing a tab can remove a folder even when it had no watch (T415).
            keep_open_folders(&mut self.editor_files, &self.open_editor_folders);
            self.editor_files_read
                .retain(|folder| self.editor_files.iter().any(|(cached, _)| cached == folder));
        }
        let wanted = self.tabs.folders_to_watch(self.ejecting_drive.as_deref());
        if wanted != self.watched_folders {
            self.folder_watcher.set_folders(wanted.clone());
            self.watched_folders = wanted;
        }
    }

    fn profiles_active(&self) -> bool {
        self.settings
            .external_programs
            .iter()
            .any(|program| program.profile.is_active())
    }

    fn forget_editor_files(&mut self, folder: &Path) {
        without_folder(&mut self.editor_files, folder);
        self.editor_files_read
            .retain(|known| !same_folder(known, folder));
        self.exports_stale = true;
    }

    /// Cache index and whether the folder names were read anew.
    fn editor_files_index(&mut self, folder: &Path) -> (usize, bool) {
        let folder = if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            folder
        };
        let absolute = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
        if let Some(index) = self
            .editor_files
            .iter()
            .position(|(known, _)| same_absolute_folder(known, &absolute))
        {
            return (index, false);
        }
        let files = read_editor_files(folder, &self.settings.external_programs);
        let index = self.editor_files.len();
        self.editor_files.push((absolute, files));
        (index, true)
    }

    fn image_edits(&mut self, path: &Path) -> Vec<ProfileMatch> {
        if !self.profiles_active() {
            return Vec::new();
        }
        let (Some(name), Some(folder)) = (
            path.file_name().and_then(|name| name.to_str()),
            path.parent(),
        ) else {
            return Vec::new();
        };
        let (index, _) = self.editor_files_index(folder);
        let Some((_, files)) = self.editor_files.get(index) else {
            return Vec::new();
        };
        let matches = image_matches(name, &self.settings.external_programs, files);
        let cwd = if matches.iter().any(|matched| matched.export.is_some()) {
            std::env::current_dir().ok()
        } else {
            None
        };
        let metadata = &self.metadata;
        confirmed_matches(matches, name, |found| {
            metadata.preserved(&export_key(path, &found.relative, cwd.as_deref()))
        })
    }

    /// The shown export's path, relative name, program and modification time
    /// (ADR 0029 §2.3.2, P-Q30, T421, T424).
    fn shown_export(
        &mut self,
        original: &Path,
    ) -> Option<(PathBuf, PathBuf, String, Option<SystemTime>)> {
        if !self.show_export {
            return None;
        }
        let matches = self.image_edits(original);
        let matched = first_export(&matches)?;
        let export = matched.export.as_ref()?;
        Some((
            export_path(original, &export.relative),
            export.relative.clone(),
            matched.program.clone(),
            export.modified,
        ))
    }

    /// Maps the active tab's resolved originals in one pass using its cached folder names.
    fn preview_paths(
        &mut self,
        paths: Vec<PathBuf>,
    ) -> (Vec<PathBuf>, HashMap<PathBuf, Option<SystemTime>>) {
        if !self.show_export || !self.profiles_active() {
            return (paths, HashMap::new());
        }
        let Some(folder) = paths.first().and_then(|path| path.parent()) else {
            return (paths, HashMap::new());
        };
        let (index, read_anew) = self.editor_files_index(folder);
        let Some((folder_key, files)) = self.editor_files.get(index) else {
            return (paths, HashMap::new());
        };
        if read_anew {
            self.editor_files_read.insert(folder_key.clone());
        }
        let programs = &self.settings.external_programs;
        shown_paths_with_export_times(paths, |original| {
            let name = original.file_name()?.to_str()?;
            let matches = confirmed_matches(image_matches(name, programs, files), name, |found| {
                self.metadata
                    .preserved(&export_path(original, &found.relative))
            });
            let export = first_export(&matches)?.export.as_ref()?;
            Some((export_path(original, &export.relative), export.modified))
        })
    }

    /// Updates the active tab's hidden exports and requests preserved names for its exports
    /// (ADR 0029 §2.3.2, P-Q27, P-Q28, T420).
    fn update_hidden_exports(&mut self) -> bool {
        let Some(folder) = self.tabs.active().and_then(|tab| tab.folder.clone()) else {
            return false;
        };
        let mut hidden = HashMap::new();
        let mut export_reads = Vec::new();
        let mut reread = false;
        if self.profiles_active() {
            let (index, read_anew) = self.editor_files_index(&folder);
            let (Some(tab), Some((folder_key, files))) =
                (self.tabs.active(), self.editor_files.get(index))
            else {
                return false;
            };
            reread = self.editor_files_read.remove(folder_key) || read_anew;
            let cwd = std::env::current_dir().ok();
            let cwd = cwd.as_deref();
            let programs = &self.settings.external_programs;
            let named_files: Vec<_> = tab
                .files
                .iter()
                .filter_map(|path| Some((path.file_name()?.to_str()?.to_owned(), path)))
                .collect();
            let resolved: HashMap<_, _> = named_files
                .iter()
                .map(|(name, path)| (name.to_lowercase(), metadata_key(path, cwd)))
                .collect();
            let folder_export_key = |name: &str| {
                resolved
                    .get(&name.to_lowercase())
                    .cloned()
                    .unwrap_or_else(|| metadata_key(&folder.join(name), cwd))
            };
            if !self.settings.shell.exports_as_images {
                let names: Vec<_> = named_files.iter().map(|(name, _)| name.as_str()).collect();
                hidden = hidden_exports(&names, programs, files, |name| {
                    self.metadata.preserved(&folder_export_key(name))
                });
            }
            for (name, path) in &named_files {
                for export in image_matches(name, programs, files)
                    .into_iter()
                    .filter_map(|matched| matched.export)
                {
                    if export.relative.components().count() > 1 {
                        export_reads.push(export_key(path, &export.relative, cwd));
                    } else if reread
                        && let Some(name) =
                            export.relative.file_name().and_then(|name| name.to_str())
                    {
                        let key = folder_export_key(name);
                        if self.metadata.preserved(&key) == Preserved::Absent {
                            export_reads.push(key);
                        }
                    }
                }
            }
        }
        if reread {
            self.metadata
                .read_values_again(export_reads, &mut self.metadata_worker);
        } else if !export_reads.is_empty() {
            self.metadata
                .request_export_values(export_reads, &mut self.metadata_worker);
        }

        let Some(tab) = self.tabs.active_mut() else {
            return false;
        };
        let hidden_files = hidden_tab_files(&tab.files, &hidden);
        if hidden_files == tab.exports_hidden {
            return false;
        }
        tab.exports_hidden = hidden_files;
        let original = original_index(&tab.files, tab.current, &hidden);
        if let Some(index) = original {
            tab.current = index;
        }
        let keep = original.or_else(|| tab.position().map(|_| tab.current));
        self.refilter_active(keep);
        true
    }

    fn follow_hidden_exports(&mut self) {
        if self.show_export && !self.in_preview() {
            self.show_export = false;
        }
        if self.metadata.take_preserved_changed() {
            self.exports_stale = true;
        }
        if !std::mem::take(&mut self.exports_stale) {
            return;
        }
        let previous_position = self.tabs.active().and_then(Tab::position);
        let hidden_changed = self.update_hidden_exports();
        if self.show_export {
            let position_changed = self.tabs.active().and_then(Tab::position) != previous_position;
            self.sync_visible_preview(position_changed);
            self.refresh_held_export();
        } else if hidden_changed {
            self.loupe_follows_visible();
        }
        if !hidden_changed {
            return;
        }
        if let Some(tab) = self.tabs.active().filter(|tab| tab.mode == ViewMode::Grid) {
            self.scroll_request = tab.position();
        }
    }

    /// Notes the folder watcher's events on the tabs they concern (T248): `Changed` and `Started`
    /// set `changed_on_disk`, `Ended` sets `unwatched`. The active tab acts on them in
    /// `follow_disk_changes`, another tab when it becomes active (`load_activated_tab`, ADR 0026
    /// F3, T251).
    fn poll_folder_watcher(&mut self) {
        while let Some(event) = self.folder_watcher.try_recv() {
            match event {
                // The watch started after the tab's listing: a file may have come in between
                // (T249), so it counts as a change.
                WatchEvent::Started(folder) | WatchEvent::Changed(folder) => {
                    // A watch event can change the edit marks (T415).
                    self.forget_editor_files(&folder);
                    self.tabs.note_changed_on_disk(&folder)
                }
                WatchEvent::Ended { folder, reason } => {
                    self.tabs.note_unwatched(&folder);
                    eprintln!(
                        "rawstride: the folder {} is not watched: {reason}",
                        folder.display()
                    );
                }
            }
        }
    }

    /// `disk_listing_held` with the program's state (T251).
    fn disk_listing_held(&self, folder: &Path) -> bool {
        disk_listing_held(
            self.moves.busy(),
            self.delete.busy(),
            self.dialog_open(),
            self.import_destination.as_deref(),
            folder,
        )
    }

    /// Lists the active tab's folder from disk when a watch noted a change (`changed_on_disk`)
    /// and the listing is not held (`disk_listing_held`), and applies it (`list_into_tab`, the
    /// files RawStride is writing counting as listed); the note is cleared. Used by
    /// `follow_disk_changes` (the active tab follows at once, with the real `ratings_ready`) and
    /// by `load_activated_tab` (a tab that becomes active, with `ratings_ready` false, since the
    /// value there is still the previous tab's) (ADR 0026 F3, F-Q8, T251). `None` when nothing
    /// was listed; `Err` with `folder_gone_text` when the listing failed (the tab unchanged).
    fn list_active_from_disk(&mut self, ratings_ready: bool) -> Option<Result<Relisted, String>> {
        let folder = self
            .tabs
            .active()
            .filter(|tab| tab.changed_on_disk)
            .and_then(|tab| tab.folder.clone())?;
        if self.disk_listing_held(&folder) {
            return None;
        }
        let order = self.settings.shell.sort;
        let cwd = std::env::current_dir().ok();
        let listing = list_folder(&folder).map(|(files, _)| files);
        // Refresh the edit marks after listing (T415).
        self.forget_editor_files(&folder);
        let rating_of = tab_rating(&self.metadata, cwd.as_deref());
        let pending = tab_pending(&self.metadata, cwd.as_deref());
        let tab = self.tabs.active_mut()?;
        tab.changed_on_disk = false;
        Some(list_into_tab(
            tab,
            listing,
            &pending,
            order,
            ratings_ready,
            &rating_of,
            &modified_time,
        ))
    }

    /// The active tab follows its folder on disk at once (ADR 0026 §3.2, §3.3, F3, T251): when a
    /// watch noted a change and the listing is not held, the folder is listed on the UI thread,
    /// as Reload Folder does. A listing that fails keeps the tab and says `folder_gone_text`
    /// (F-Q4). When nothing came or went, nothing more happens. Otherwise: the contact sheet's
    /// note becomes the anchor; the removed files are forgotten in the metadata cache
    /// (`forget_deleted`), so a file that comes back under the same name is read anew; the new
    /// files' ratings are read on their own (`add_files`) and only those sent wait as `unread`;
    /// the tab is refiltered, so under a filter the new files wait for their rating; the
    /// thumbnails already made follow their files and only the new files' are asked for, with
    /// the contact sheet keeping its top image (`active_changed(false)`, T257); the sort is
    /// followed; and the status line says what changed (`disk_change_text`), unless a step above
    /// failed, whose error it shows instead. The Exif summary and the histograms are kept, and no
    /// file already shown is read again (F-Q7).
    ///
    /// The files another program added are kept in `added_files` (ADR 0026 §3.2, the addition to
    /// F-Q7, T254), and at each listing only the open tabs' files stay kept. At a listing where
    /// nothing came or went, each kept file of the active tab whose size or write time differs
    /// from the stamp taken before its thumbnail was asked for has its thumbnail made anew
    /// (`made_anew_if_stale`); one still being made is marked and checked when it comes back
    /// (`poll_thumbnails`). So a file still being written is read again at most once per listing.
    /// RawStride's own writes do not count (T255): a file it is writing is skipped, and its stamp
    /// is renewed when the write answers.
    fn follow_disk_changes(&mut self, ctx: &egui::Context) {
        let ready = self.ratings_ready();
        let relisted = match self.list_active_from_disk(ready) {
            None => return,
            Some(Err(text)) => {
                self.message = Some(text);
                return;
            }
            Some(Ok(relisted)) => relisted,
        };
        if !relisted.changed() {
            self.retain_added_files();
            self.made_anew_if_stale(ctx);
            return;
        }
        self.anchor_from_note();
        let error = self.follow_relisted_active(&relisted);
        self.added_files.add(&relisted.new);
        self.retain_added_files();
        self.follow_sort(ctx);
        self.message = error.or_else(|| disk_change_text(&relisted));
    }

    /// The active tab follows a relist that changed its files (`follow_disk_changes`, T251, and
    /// an import's `Placed`, `import_placed`, ADR 0026 §3.4, T260): the removed files are
    /// forgotten in the metadata cache (`forget_deleted`), the new files' ratings are read on
    /// their own (`add_files`) and only those sent wait as `unread`, the tab is refiltered, and the
    /// thumbnails already made follow their files with the contact sheet keeping its top image
    /// (`active_changed(false)`, T257). The anchor, `added_files`, the sort and the status line are
    /// the caller's. Returns the error of a step that failed (the later steps still run).
    fn follow_relisted_active(&mut self, relisted: &Relisted) -> Option<String> {
        let mut error = None;
        if !relisted.gone.is_empty() {
            // A vanished image may never get an XMP answer. It now counts as read without a time.
            self.capture_read_arrived = true;
            match resolve_paths(&relisted.gone) {
                Ok(gone) => self.metadata.forget_deleted(&gone),
                Err(text) => error = Some(text),
            }
        }
        if !relisted.new.is_empty() {
            let resolved = resolve_paths(&relisted.new)
                .inspect_err(|_| self.metadata.capture_unread(&relisted.new));
            let added = resolved.and_then(|resolved| {
                let added: HashSet<PathBuf> = self
                    .metadata
                    .add_files(resolved.clone(), &mut self.metadata_worker)?
                    .into_iter()
                    .collect();
                Ok(relisted
                    .new
                    .iter()
                    .zip(&resolved)
                    .filter(|(_, path)| added.contains(*path))
                    .map(|(file, _)| file.clone())
                    .collect::<Vec<PathBuf>>())
            });
            match added {
                Ok(sent) => {
                    if let Some(tab) = self.tabs.active_mut() {
                        tab.mark_unread(&sent);
                    }
                }
                Err(text) => error = Some(text),
            }
        }
        self.refilter_active(None);
        // The thumbnail cache is kept, so the added files keep their stamps (T254, T257).
        self.active_changed(false);
        error
    }

    /// Keeps in `added_files` only the paths some open tab's `files` holds, so files gone or in
    /// closed tabs are dropped (T254).
    fn retain_added_files(&mut self) {
        let tabs = self.tabs.tabs();
        self.added_files.retain(|path| {
            tabs.iter()
                .any(|tab| tab.files.iter().any(|file| file == path))
        });
    }

    /// At a listing where nothing came or went (T254): each kept file of the active tab whose
    /// stamp differs from the one taken before its thumbnail was asked for has its thumbnail made
    /// anew (the cached ones forgotten, the cell set to missing, its texture kept until the new
    /// one replaces it, as after a turn); a cell still requested (its read may have begun before
    /// the last write) is marked, and checked when it comes back (`poll_thumbnails`). Kept files
    /// of other tabs are not read. RawStride's own writes do not count (T255): a kept file
    /// RawStride is writing (`tab_pending`) is skipped, neither compared nor marked; its stamp is
    /// renewed when the write answers (`draw`), and the next listing compares against that.
    fn made_anew_if_stale(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let cwd = std::env::current_dir().ok();
        let pending = tab_pending(&self.metadata, cwd.as_deref());
        let kept: Vec<(usize, PathBuf)> = self
            .added_files
            .paths()
            .into_iter()
            .filter_map(|path| {
                if pending(&path) {
                    return None;
                }
                let index = tab.files.iter().position(|file| *file == path)?;
                Some((index, path))
            })
            .collect();
        let mut any = false;
        for (index, path) in kept {
            if !self.added_files.is_stale(&path, file_stamp(&path)) {
                continue;
            }
            if self.thumb_grid.state(index) == CellState::Requested {
                self.added_files.mark_check(&path);
            } else {
                self.thumb_worker.forget_path(&path);
                self.thumb_grid.forget(index);
                self.added_files.made_anew(&path);
                any = true;
            }
        }
        if any {
            ctx.request_repaint();
        }
    }

    /// The new files of the active tab are shown when their ratings are read (ADR 0026 §2
    /// points 3 and 4, T251): `Tab::clear_read` with `MetadataCache::rating_known`, and when a
    /// file left `unread`, the tab is refiltered and a shown preview follows its visible list.
    /// Their placement under a rating order follows in `follow_sort`.
    fn follow_unread(&mut self) {
        let cwd = std::env::current_dir().ok();
        let metadata = &self.metadata;
        let Some(tab) = self.tabs.active_mut() else {
            return;
        };
        if tab.unread.is_empty() {
            return;
        }
        let known = |path: &Path| match cwd.as_deref() {
            Some(cwd) if !path.is_absolute() => metadata.rating_known(&resolve_path(cwd, path)),
            _ => metadata.rating_known(path),
        };
        if tab.clear_read(&known) && self.refilter_active(None) {
            self.loupe_follows_visible();
        }
    }

    /// A tab became active through a click on its tab or `tab_action` (ADR 0026 F-Q8, F-Q3,
    /// T251): a tab whose watch could not start or has ended also counts as changed, so it is
    /// listed on each activation; when it changed on disk and the listing is not held, its folder
    /// is listed first (`list_active_from_disk`, with no anchor, no `add_files` and no follow-up
    /// of its own, since `load_tab` reads the whole tab next). The status text (`disk_change_text`
    /// or `folder_gone_text`) is set after the load, which clears the message; when the tab has
    /// no files, the load's "no images" text stays. When held, the note stays and
    /// `follow_disk_changes` lists the tab once the hold ends.
    fn load_activated_tab(&mut self) {
        if let Some(tab) = self.tabs.active_mut()
            && tab.unwatched
        {
            tab.changed_on_disk = true;
        }
        let listed = self.list_active_from_disk(false);
        if !self.load_tab(false) {
            return;
        }
        let text = match listed {
            None => None,
            Some(Err(text)) => Some(text),
            Some(Ok(relisted)) => {
                self.added_files.add(&relisted.new);
                if self.tabs.active().is_some_and(|tab| tab.files.is_empty()) {
                    None
                } else {
                    disk_change_text(&relisted)
                }
            }
        };
        if let Some(text) = text {
            self.message = Some(text);
        }
    }

    fn hidden_import_status(&self) -> Option<String> {
        if !self.import_hidden {
            return None;
        }
        match self.import_dialog.as_ref()?.state() {
            ImportDialogState::Running { progress } => Some(progress.as_ref().map_or_else(
                || hidden_progress_text(0, 0),
                |progress| hidden_progress_text(progress.files_done, progress.files_total),
            )),
            ImportDialogState::Ejecting { source } => Some(ejecting_progress_text(source)),
            ImportDialogState::Done { done } => {
                if let Some(error) = &done.error {
                    Some(error.clone())
                } else {
                    Some(hidden_done_text(done.copied, done.cancelled))
                }
            }
            _ => None,
        }
    }

    fn poll_import_worker(&mut self, ctx: &egui::Context) {
        loop {
            match self.import_worker.try_recv() {
                Ok(ImportEvent::Cards { cards, .. }) => {
                    if let Some(card_refresh) = &mut self.card_refresh {
                        card_refresh.answered();
                    }
                    self.detected_cards = cards;
                }
                Ok(event) => {
                    // The Tasks area's row, and an import's failures in its error list (U5-Q5).
                    self.tasks.apply(&event, ClockTime::now());
                    let refresh_cards = matches!(
                        &event,
                        ImportEvent::Done { done, .. } if done.eject.is_some()
                    );
                    if matches!(event, ImportEvent::Done { .. }) {
                        // The import has ended: the card's drive may be watched again (T248), and
                        // the tabs inside its destination listed (T251).
                        self.ejecting_drive = None;
                        self.import_destination = None;
                    }
                    if let Some(dialog) = &mut self.import_dialog {
                        dialog.apply(&event);
                    }
                    // The destination tabs open on the first image and fill while importing
                    // (ADR 0026 §3.4, T260).
                    match event {
                        ImportEvent::Planned { images, .. } => {
                            self.import_tabs = Some(ImportTabs::new(images));
                        }
                        ImportEvent::Placed { images, .. } => self.import_placed(ctx, &images),
                        ImportEvent::Done { .. } => self.import_tabs = None,
                        _ => {}
                    }
                    if refresh_cards {
                        let asked = self.import_worker.cards();
                        if let Some(card_refresh) = &mut self.card_refresh {
                            card_refresh.asked(Instant::now());
                            if asked.is_err() {
                                card_refresh.answered();
                            }
                        }
                        if let Err(error) = asked {
                            self.import_submit_error = Some(submit_error_text(error));
                        }
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.ejecting_drive = None;
                    self.import_destination = None;
                    self.import_tabs = None;
                    if let Some(dialog) = &mut self.import_dialog {
                        dialog.disconnected();
                    }
                    self.tasks
                        .import_stopped(import_text(ImportText::StoppedMessage), ClockTime::now());
                    break;
                }
            }
        }
        if self
            .import_dialog
            .as_ref()
            .is_some_and(ImportDialog::cancel)
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// The active tab's position, kept when the import makes a tab active and compared when a
    /// later folder opens, to tell whether the user has moved (ADR 0026 F-Q10, T262): its folder,
    /// its current file (`files[current]`, `None` when it has no files) and its view; `None`
    /// without an active tab with a folder.
    fn import_position(&self) -> Option<ImportPosition> {
        let tab = self.tabs.active()?;
        Some(ImportPosition {
            folder: tab.folder.clone()?,
            current: tab.files.get(tab.current).cloned(),
            mode: tab.mode,
        })
    }

    /// An import's `Placed` event (ADR 0026 §3.4, F-Q10, T260, T262): nothing without
    /// `import_tabs`. Otherwise `ImportTabs::place` groups the images by folder, and each group, in
    /// order, goes to its folder's tabs (`placed_tabs`): a folder with tabs has them filled
    /// (`fill_import_tabs`); a folder without one is opened at its first group
    /// (`open_import_folder`), as the active tab when it is made active and otherwise behind it; a
    /// folder whose tab the user closed during the import is not opened again. A group is made
    /// active when it is its folder's first and either it is the import's first shown folder (no
    /// position kept yet and the event's first group) or the user has not moved since the import
    /// last made a tab active (`ImportTabs::unmoved` with the active tab's position taken before
    /// the group's fill or open). A filled folder made active whose tabs do not include the active
    /// one has its first tab activated and read as a click on it does (`load_activated_tab`), its
    /// view kept. After a group made active, the active tab's position is kept
    /// (`ImportTabs::shown`), settling while its ratings are not read yet
    /// (`refilter_when_ratings_change` keeps it again once they are). So two new folders in a row
    /// both become active in turn when the user has not moved, and the last one stays active. The
    /// import dialog is not hidden.
    fn import_placed(&mut self, ctx: &egui::Context, images: &[PathBuf]) {
        let Some(import) = self.import_tabs.as_mut() else {
            return;
        };
        let first_pending = !import.position_kept();
        let groups = import.place(images);
        for (index, group) in groups.iter().enumerate() {
            let now = self.import_position();
            let unmoved = self
                .import_tabs
                .as_ref()
                .is_some_and(|import| import.unmoved(now.as_ref()));
            let make_active = group.first && ((first_pending && index == 0) || unmoved);
            let has_tab = self.tabs.index_of_folder(&group.folder).is_some();
            match placed_tabs(has_tab, group.first, make_active) {
                PlacedTabs::Fill => {
                    // The import can have placed edit files in this folder (T415).
                    self.forget_editor_files(&group.folder);
                    self.fill_import_tabs(ctx, group);
                    if make_active
                        && !self.active_tab_of(&group.folder)
                        && let Some(index) = self.tabs.index_of_folder(&group.folder)
                    {
                        self.tabs.activate(index);
                        self.load_activated_tab();
                    }
                }
                PlacedTabs::OpenActive => self.open_import_folder(group, true),
                PlacedTabs::OpenBehind => self.open_import_folder(group, false),
                PlacedTabs::Closed => continue,
            }
            if make_active && let Some(position) = self.import_position() {
                let settling = !self.ratings_ready();
                if let Some(import) = self.import_tabs.as_mut() {
                    import.shown(position, settling);
                }
            }
        }
    }

    /// Whether the active tab's folder is `folder` (`same_folder`).
    fn active_tab_of(&self, folder: &Path) -> bool {
        self.tabs
            .active()
            .and_then(|tab| tab.folder.as_deref())
            .is_some_and(|open| same_folder(open, folder))
    }

    /// The tabs of a placed group's folder get its images (ADR 0026 §3.4, T260): each tab's files
    /// become `with_placed` of its own folder, files and the group's images, through `relist_tab`
    /// (no file made current; the chosen order, the files RawStride is writing counting as
    /// listed). The active tab gets the real `ratings_ready` and is followed as a listing's new
    /// files are (`follow_relisted_active`, with the contact sheet's note as the anchor before
    /// the relist, and the sort followed); an error is shown in the status line, but no text says
    /// what came, and the files are not kept in `added_files` (the import put them in place
    /// whole). Every other tab gets `ratings_ready` false and is only relisted; it is read in full
    /// when it becomes active (`load_tab`).
    fn fill_import_tabs(&mut self, ctx: &egui::Context, group: &PlacedInFolder) {
        let order = self.settings.shell.sort;
        let cwd = std::env::current_dir().ok();
        let active = self.active_tab_of(&group.folder);
        if active {
            self.anchor_from_note();
        }
        let ready = self.ratings_ready();
        let relisted = {
            let rating_of = tab_rating(&self.metadata, cwd.as_deref());
            let pending = tab_pending(&self.metadata, cwd.as_deref());
            let relisted = if active {
                self.tabs.active_mut().and_then(|tab| {
                    let folder = tab.folder.clone()?;
                    let listed = with_placed(&folder, &tab.files, &group.images);
                    Some(relist_tab(
                        tab,
                        listed,
                        None,
                        &pending,
                        order,
                        ready,
                        &rating_of,
                        &modified_time,
                    ))
                })
            } else {
                None
            };
            // The other tabs of the folder; the active one, relisted above, has every image now,
            // so its listing here is its own files and changes nothing.
            for tab in self.tabs.tabs_of_folder_mut(&group.folder) {
                let Some(folder) = tab.folder.clone() else {
                    continue;
                };
                let listed = with_placed(&folder, &tab.files, &group.images);
                relist_tab(
                    tab,
                    listed,
                    None,
                    &pending,
                    order,
                    false,
                    &rating_of,
                    &modified_time,
                );
            }
            relisted
        };
        let Some(relisted) = relisted.filter(Relisted::changed) else {
            return;
        };
        let error = self.follow_relisted_active(&relisted);
        self.follow_sort(ctx);
        if let Some(error) = error {
            self.message = Some(error);
        }
    }

    /// Opens the folder of a placed group that has no tab, at the folder's first group (ADR 0026
    /// §3.4, GR12, T260): its files are its listing without the images the import has not shown
    /// yet (`leave_out_waiting`; files of earlier imports stay) with the group's images added
    /// (`with_placed`), or the group's images alone when the listing fails. The folder, in the
    /// import's form, becomes the first recent folder and the library is saved, as `open` does.
    /// With `active` (the group is made active, F-Q10) the tab is opened with `Tabs::open_new`,
    /// the first file current, shown as the contact sheet (GR13) and loaded; otherwise it is
    /// opened behind the active tab (`Tabs::open_behind`), the active tab unchanged and nothing
    /// loaded.
    fn open_import_folder(&mut self, group: &PlacedInFolder, active: bool) {
        let folder = group.folder.clone();
        let listing = match list_folder(&folder) {
            Ok((files, _)) => leave_out_waiting(self.import_tabs.as_ref(), files),
            Err(_) => Vec::new(),
        };
        // Refresh the edit marks after listing (T415).
        self.forget_editor_files(&folder);
        let files = with_placed(&folder, &listing, &group.images);
        self.library
            .recent
            .record(std::path::absolute(&folder).unwrap_or_else(|_| folder.clone()));
        if active {
            self.tabs.open_new(folder, files, 0);
            self.tabs.set_mode(ViewMode::Grid);
            self.load_active_tab();
        } else {
            self.tabs.open_behind(folder, files);
        }
        self.save_library();
    }

    fn draw_import_dialog(&mut self, ctx: &egui::Context) {
        if self.import_hidden {
            return;
        }
        let Some(dialog) = self.import_dialog.as_ref() else {
            return;
        };
        let mut form = dialog.form().clone();
        let original_form = form.clone();
        let state = dialog.state().clone();
        let can_close = dialog.can_close();
        let can_start = dialog.can_start();
        let shown_preview = dialog.shown_preview().cloned();
        let preview_is_current = dialog.preview_is_current();
        let start_text = if dialog.marks_only() {
            ImportText::MarkCard
        } else {
            ImportText::Start
        };
        let running = dialog.cancel();
        // While the template is read at Start, the form, its template row and Start are greyed
        // (T295).
        let reading_template = self.import_template_wait.is_some();
        // The template window is modal (T293): the dialog behind it is greyed as a whole.
        let template_window_open = self.template_window.is_some();
        let cards = self.detected_cards.clone();
        let mut rescan = false;
        let mut close = false;
        let mut start = false;
        let mut cancel = false;
        let mut hide = false;
        let mut new_import = false;
        let mut edit_template = false;
        // The edit for this import (U13-Q21, T298), dropped by Choose… with a file and by None.
        let template_edit = self.import_template_edit.clone();
        let mut drop_template_edit = false;

        egui::Window::new(import_text(ImportText::Title))
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .enabled(!template_window_open)
            .show(ctx, |ui| {
                ui.add_enabled_ui(!running && !reading_template, |ui| {
                    ui.label(import_text(ImportText::Source));
                    ui.horizontal(|ui| {
                        with_field_border(ui, |ui| ui.text_edit_singleline(&mut form.source));
                        if ui.button(import_text(ImportText::Choose)).clicked()
                            && let Some(path) = pick_folder(
                                import_text(ImportText::ChooseSource),
                                &form.source,
                                cards.first(),
                            )
                        {
                            form.source = path.to_string_lossy().into_owned();
                        }
                    });
                    if let Some(message) = field_error(&state, Field::Source) {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                    }
                    ui.horizontal_wrapped(|ui| {
                        for card in &cards {
                            if ui.button(card.display().to_string()).clicked() {
                                form.source = card.to_string_lossy().into_owned();
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.label(import_text(ImportText::Destination));
                    ui.horizontal(|ui| {
                        with_field_border(ui, |ui| ui.text_edit_singleline(&mut form.dest));
                        if ui.button(import_text(ImportText::Choose)).clicked()
                            && let Some(path) = pick_folder(
                                import_text(ImportText::ChooseDestination),
                                &form.dest,
                                None,
                            )
                        {
                            form.dest = path.to_string_lossy().into_owned();
                        }
                    });
                    if let Some(message) = field_error(&state, Field::Dest) {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                    }
                    button_row(ui, false, |ui| {
                        with_field_border(ui, |ui| {
                            ui.checkbox(&mut form.backup_on, import_text(ImportText::Backup))
                        });
                        ui.add_enabled_ui(form.backup_on, |ui| {
                            with_field_border(ui, |ui| ui.text_edit_singleline(&mut form.backup));
                            if ui.button(import_text(ImportText::Choose)).clicked()
                                && let Some(path) = pick_folder(
                                    import_text(ImportText::ChooseBackup),
                                    &form.backup,
                                    None,
                                )
                            {
                                form.backup = path.to_string_lossy().into_owned();
                            }
                        });
                    });
                    if let Some(message) = field_error(&state, Field::Backup) {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                    }

                    ui.add_space(8.0);
                    ui.label(import_text(ImportText::FolderTemplate));
                    with_field_border(ui, |ui| ui.text_edit_singleline(&mut form.folder));
                    if let Some(message) = field_error(&state, Field::Folder) {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                    }

                    ui.add_space(8.0);
                    ui.label(import_text(ImportText::NameTemplate));
                    with_field_border(ui, |ui| ui.text_edit_singleline(&mut form.name));
                    if let Some(message) = field_error(&state, Field::Name) {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                    }

                    ui.add_space(8.0);
                    button_row(ui, false, |ui| {
                        ui.label(import_text(ImportText::Job));
                        with_field_border(ui, |ui| ui.text_edit_singleline(&mut form.job));
                        ui.label(import_text(ImportText::FirstNumber));
                        ui.add(egui::DragValue::new(&mut form.first_seq).range(0..=999_999));
                    });
                    ui.label(
                        egui::RichText::new(import_text(ImportText::Variables))
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );

                    // The metadata template (U13-Q17, T295): the file's name, its full path as
                    // the hover text, or None; marked when an edit for this import applies
                    // (U13-Q21, T298). Choose…, Edit… and None.
                    ui.add_space(8.0);
                    button_row(ui, true, |ui| {
                        ui.label(import_text(ImportText::MetadataTemplate));
                        let (row_text, weak) =
                            template_row_text(form.template.as_deref(), template_edit.as_ref());
                        let row_text = if weak {
                            egui::RichText::new(row_text).color(ui.visuals().weak_text_color())
                        } else {
                            egui::RichText::new(row_text)
                        };
                        let row = ui.label(row_text);
                        if let Some(path) = &form.template {
                            row.on_hover_text(path.display().to_string());
                        }
                        let edit_applies = template_edit
                            .as_ref()
                            .is_some_and(|edit| edit.applies(form.template.as_deref()));
                        if ui.button(import_text(ImportText::Choose)).clicked()
                            && let Some(path) =
                                import_template_dialog(form.template.as_deref()).pick_file()
                        {
                            // Choose… (U13-Q20): the file chosen, then the template window opens
                            // with it as Edit… opens it, after the form is handed over below. A
                            // file chosen drops the edit for this import (T298); a cancelled
                            // dialog keeps everything.
                            form.template = Some(path);
                            edit_template = true;
                            drop_template_edit = true;
                        }
                        if ui.button(import_text(ImportText::EditTemplate)).clicked() {
                            edit_template = true;
                        }
                        if ui
                            .add_enabled(
                                form.template.is_some() || edit_applies,
                                egui::Button::new(import_text(ImportText::NoTemplate)),
                            )
                            .clicked()
                        {
                            form.template = None;
                            drop_template_edit = true;
                        }
                    });

                    with_field_border(ui, |ui| {
                        ui.checkbox(&mut form.eject, import_text(ImportText::Eject))
                    });
                    with_field_border(ui, |ui| {
                        ui.checkbox(&mut form.incremental, import_text(ImportText::Incremental))
                    });

                    button_row(ui, false, |ui| {
                        ui.label(import_text(ImportText::Preview));
                        if ui.button(import_text(ImportText::Rescan)).clicked() {
                            rescan = true;
                        }
                        if matches!(state, ImportDialogState::Previewing) {
                            ui.label(import_text(ImportText::Previewing));
                        }
                    });
                    // The last list stays, dimmed, until the next preview comes (T276).
                    if let Some(preview) = &shown_preview {
                        ui.add_enabled_ui(preview_is_current, |ui| {
                            ui.label(preview_summary(preview));
                            if let Some(note) = &preview.register_note {
                                ui.label(note.as_str());
                            }
                            egui::ScrollArea::vertical()
                                .max_height(160.0)
                                .show(ui, |ui| {
                                    for line in &preview.lines {
                                        ui.label(preview_line(line));
                                    }
                                    if let Some(more) = more_lines(preview) {
                                        ui.label(more);
                                    }
                                });
                        });
                    }
                });

                match &state {
                    ImportDialogState::Running { progress } => {
                        let fraction = progress.as_ref().map_or(0.0, |progress| {
                            if progress.bytes_total == 0 {
                                0.0
                            } else {
                                (progress.bytes_done as f32 / progress.bytes_total as f32)
                                    .clamp(0.0, 1.0)
                            }
                        });
                        let text = progress
                            .as_ref()
                            .map(progress_text)
                            .unwrap_or_else(|| import_text(ImportText::Importing).to_string());
                        ui.add(egui::ProgressBar::new(fraction).text(text));
                        ui.horizontal(|ui| {
                            if ui.button(import_text(ImportText::Cancel)).clicked() {
                                cancel = true;
                            }
                            if ui.button(import_text(ImportText::Hide)).clicked() {
                                hide = true;
                            }
                        });
                    }
                    ImportDialogState::Ejecting { source } => {
                        ui.add(egui::ProgressBar::new(0.0).text(ejecting_progress_text(source)));
                        if ui.button(import_text(ImportText::Hide)).clicked() {
                            hide = true;
                        }
                    }
                    ImportDialogState::Done { done } => {
                        for line in done_lines(done) {
                            if line.error {
                                ui.colored_label(ui.visuals().error_fg_color, line.text);
                            } else {
                                ui.label(line.text);
                            }
                        }
                        if ui.button(import_text(ImportText::NewImport)).clicked() {
                            new_import = true;
                        }
                        if ui.button(import_text(ImportText::Close)).clicked() {
                            close = true;
                        }
                    }
                    ImportDialogState::Editing { .. } | ImportDialogState::Previewing => {
                        if reading_template {
                            ui.label(import_text(ImportText::ReadingTemplate));
                        } else if let Some(error) = &self.import_submit_error {
                            ui.colored_label(ui.visuals().error_fg_color, error);
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    can_start && !reading_template,
                                    egui::Button::new(import_text(start_text)),
                                )
                                .clicked()
                            {
                                start = true;
                            }
                            if ui
                                .add_enabled(
                                    can_close,
                                    egui::Button::new(import_text(ImportText::Close)),
                                )
                                .clicked()
                            {
                                close = true;
                            }
                        });
                    }
                }
                if matches!(state, ImportDialogState::Done { .. })
                    && let Some(error) = &self.import_submit_error
                {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
            });

        if let Some(dialog) = &mut self.import_dialog
            && form != original_form
        {
            dialog.edit(|current| *current = form, Instant::now());
            self.import_submit_error = None;
        }
        if rescan && let Some(dialog) = &mut self.import_dialog {
            dialog.rescan(Instant::now());
            self.import_submit_error = None;
        }
        if drop_template_edit {
            self.import_template_edit = None;
        }
        if start {
            self.request_import_start();
        }
        if edit_template {
            // Edit… (U13-Q17) and a file from Choose… (U13-Q20): the chosen file, or an empty
            // window without one. With an edit for this import that applies, the window opens
            // with the edit instead, nothing read from the file (U13-Q21, T298).
            let chosen = self
                .import_dialog
                .as_ref()
                .and_then(|dialog| dialog.form().template.clone());
            let edit = self
                .import_template_edit
                .clone()
                .filter(|edit| edit.applies(chosen.as_deref()));
            match edit {
                Some(edit) => self.open_template_window_with_edit(edit),
                None => self.open_template_window(chosen, true),
            }
        }
        if cancel
            && self
                .import_dialog
                .as_ref()
                .is_some_and(ImportDialog::cancel)
        {
            self.import_worker.cancel();
        }
        if hide
            && self
                .import_dialog
                .as_ref()
                .is_some_and(ImportDialog::cancel)
        {
            self.import_hidden = true;
        }
        if new_import && let Some(dialog) = &mut self.import_dialog {
            dialog.back_to_editing();
        }
        if close
            && self
                .import_dialog
                .as_ref()
                .is_some_and(ImportDialog::can_close)
        {
            self.close_import();
            return;
        }

        if let Some(request) = self
            .import_dialog
            .as_mut()
            .and_then(|dialog| dialog.tick(Instant::now()))
        {
            match request {
                DialogRequest::Preview { form, rescan } => {
                    match self.import_worker.preview(form, rescan) {
                        Ok(id) => {
                            if let Some(dialog) = &mut self.import_dialog {
                                dialog.sent(id);
                            }
                            self.import_submit_error = None;
                        }
                        Err(error) => {
                            if let Some(dialog) = &mut self.import_dialog {
                                match &error {
                                    SubmitError::QueueFull => dialog.rescan(Instant::now()),
                                    SubmitError::Stopped => dialog.disconnected(),
                                }
                            }
                            self.import_submit_error = Some(submit_error_text(error));
                        }
                    }
                }
                DialogRequest::Run { .. } => {}
            }
        }
        // The card buttons kept up to date by themselves (T161): ask again on a timer while the
        // dialog is idle, so a card put in or taken out shows. An error is not shown here (the
        // user did nothing); a stopped worker is shown by the other paths.
        let idle = self.import_dialog.as_ref().is_some_and(|dialog| {
            matches!(
                dialog.state(),
                ImportDialogState::Editing { .. } | ImportDialogState::Done { .. }
            )
        });
        let now = Instant::now();
        if self
            .card_refresh
            .as_ref()
            .is_some_and(|card_refresh| card_refresh.due(now, idle))
        {
            let asked = self.import_worker.cards();
            if let Some(card_refresh) = &mut self.card_refresh {
                card_refresh.asked(now);
                if asked.is_err() {
                    card_refresh.answered();
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn open(&mut self, path: &Path, new_tab: bool) {
        match list_folder(path) {
            Ok((files, pos)) => {
                // While an import runs, the images it has not shown yet are left out (T260).
                let (files, pos) =
                    opened_during_import(self.import_tabs.as_ref(), files, pos, !path.is_dir());
                let folder = if path.is_dir() {
                    path.to_path_buf()
                } else {
                    path.parent()
                        .filter(|parent| !parent.as_os_str().is_empty())
                        .unwrap_or(Path::new("."))
                        .to_path_buf()
                };
                // Refresh the edit marks after opening the folder (T415).
                self.forget_editor_files(&folder);
                self.show_export = false;
                // Every folder opened, in any way, is the first recent folder (U4-Q4, T135); a
                // relative one from the command line as its full path.
                self.library
                    .recent
                    .record(std::path::absolute(&folder).unwrap_or_else(|_| folder.clone()));
                if new_tab {
                    self.tabs.open_new(folder, files, pos);
                } else {
                    self.tabs.open_in_active(folder, files, pos);
                }
                self.tabs.set_mode(if path.is_dir() {
                    ViewMode::Grid
                } else {
                    ViewMode::Loupe
                });
                self.load_active_tab();
                self.save_library();
            }
            Err(e) => self.message = Some(open_error_text(&e)),
        }
    }

    /// Saves the settings with the library's lists after a change of a list (T135); a failure is
    /// only logged, as a theme change's.
    fn save_library(&self) {
        if let Some(path) = &self.settings_path
            && let Err(error) =
                save_settings_with_library(path, &self.settings, &self.library.saved())
        {
            eprintln!("rawstride: the library could not be saved: {error}");
        }
    }

    fn load_active_tab(&mut self) {
        self.load_tab(false);
    }

    /// The body of `load_active_tab` and of "Reload Folder"'s reads (ADR 0026 §3.1, T242): with
    /// `reload` the metadata is read with `begin_reload` (the inspector's metadata always
    /// emptied) and the Exif summary and the histograms are left to the caller, which has called
    /// their `folder_reloaded`. Returns false when the reads could not begin (the error is in the
    /// status line).
    fn load_tab(&mut self, reload: bool) -> bool {
        self.exports_stale = true;
        // A folder opened (or opened again) or another tab: the order is applied now when its keys
        // need nothing read (U14-Q5), so the thumbnails below are asked for in it. The ratings
        // of this tab are not read yet; a rating or capture-time order follows in `follow_sort`.
        self.sort_tabs(false);
        self.thumb_generation = self.thumb_generation.wrapping_add(1);
        self.thumb_worker.set_generation(self.thumb_generation);
        // Every cell is asked for again, so the added files' stamps are taken anew (T254).
        self.added_files.forget_requests();
        let Some(tab) = self.tabs.active().cloned() else {
            self.thumb_grid = ThumbGrid::new(self.thumb_generation, 0);
            self.thumb_files.clear();
            self.thumb_textures.clear();
            return true;
        };
        self.thumb_grid = ThumbGrid::new(self.thumb_generation, tab.files.len());
        self.thumb_files = tab.files.clone();
        self.thumb_textures.clear();
        if tab.mode == ViewMode::Grid {
            self.thumb_worker.resume();
        } else {
            self.thumb_worker.pause();
        }
        let loaded = if reload {
            self.metadata
                .begin_reload(tab.files, &mut self.metadata_worker)
        } else {
            self.metadata
                .begin_load(tab.files, &mut self.metadata_worker)
        };
        // A tab load refilters without keeping the current image, as a folder load in `app.js`;
        // under an active filter nothing is shown until the ratings are read (Q7).
        self.ratings_read =
            loaded.is_ok() && self.metadata.ratings_ready() && self.metadata.read_error().is_none();
        self.last_ratings_ready = self.ratings_ready();
        self.refilter_active(None);
        let files = match loaded {
            Ok(files) => files,
            Err(error) => {
                self.message = Some(error);
                return false;
            }
        };
        // Another folder empties the inspector's Exif summary, as its metadata (T110), and its
        // kept histograms (T144); a reload has emptied them already.
        if !reload {
            self.exif.folder_loaded(&files);
            self.histograms.folder_loaded(&files);
        }
        if tab.mode == ViewMode::Loupe {
            self.open_loupe_core(&files);
        } else {
            self.show_export = false;
            self.shown_files.clear();
            self.shown_export_times.clear();
            self.core.open_folder(Vec::new());
        }
        self.message = if self
            .tabs
            .active()
            .is_some_and(|active| active.files.is_empty())
        {
            Some(no_images_text(tab.folder.as_deref()))
        } else {
            None
        };
        true
    }

    /// "Reload Folder" (F5, ADR 0026 §2, §3.1, F1, T242) on the active tab: its folder is listed
    /// again and `reload_tab` applies the listing (the current image, the marks, the filter and
    /// the sort kept, new files placed; the contact sheet keeps its top image through the
    /// anchor). A folder that is gone or unreadable leaves the tab as it was and says so (F-Q4).
    /// Otherwise the Exif summary and the histograms are emptied, every image's rating and
    /// metadata is read again and the thumbnails are made anew (`load_tab` with `reload`; in the
    /// preview the view core opens the current image again from the file), the status line says
    /// a removed current image (F-Q5) unless the reads could not begin, a preview left with
    /// nothing to show goes back to the contact sheet (`preview_must_leave`, point 9.1), and the
    /// sort is followed. A tab without a folder: nothing. The tab's notes of the folder watcher
    /// are cleared (T251): `changed_on_disk`, since the folder is listed now, and `unwatched`, so
    /// its watch is tried again (`follow_tab_folders`; a watch that still cannot start marks it
    /// again). Before the listing, the folder's watch is started anew every time
    /// (`FolderWatcher::watch_again`, T252), whatever the `unwatched` note was, since a watch can
    /// be lost without an `Ended` (a USB stick pulled out and put back) or kept as ended by
    /// another tab of the same folder. A folder the `unwatched` note left out of the watcher's set
    /// is not touched by it; the cleared note puts it back into the next set, which opens a new
    /// watch (when that set is drained with the `Again`, the open it began is replaced once: one
    /// more open, still one `Started`). The new watch's `Started` lists the folder once more
    /// (T249); that second listing is expected.
    fn reload_active_tab(&mut self, ctx: &egui::Context) {
        let Some(folder) = self.tabs.active().and_then(|tab| tab.folder.clone()) else {
            return;
        };
        if let Some(tab) = self.tabs.active_mut() {
            tab.changed_on_disk = false;
            tab.unwatched = false;
        }
        self.folder_watcher.watch_again(&folder);
        // While an import runs, the images it has not shown yet are left out (T260).
        let listing = list_folder(&folder)
            .map(|(files, _)| leave_out_waiting(self.import_tabs.as_ref(), files));
        // Refresh the edit marks after reloading (T415).
        self.forget_editor_files(&folder);
        if listing.is_ok() {
            self.anchor_from_note();
        }
        let order = self.settings.shell.sort;
        let ready = self.ratings_ready();
        let cwd = std::env::current_dir().ok();
        let reloaded = {
            let rating_of = tab_rating(&self.metadata, cwd.as_deref());
            let pending = tab_pending(&self.metadata, cwd.as_deref());
            let Some(tab) = self.tabs.active_mut() else {
                return;
            };
            reload_tab(
                tab,
                listing,
                &pending,
                order,
                ready,
                &rating_of,
                &modified_time,
            )
        };
        let removed = match reloaded {
            Ok(removed) => removed,
            Err(text) => {
                self.message = Some(text);
                return;
            }
        };
        if let Some(tab) = self.tabs.active_mut() {
            tab.filter_values.clear();
        }
        self.exif.folder_reloaded();
        self.histograms.folder_reloaded();
        if self.load_tab(true)
            && let Some(text) = removed
        {
            self.message = Some(text);
        }
        // A preview left with nothing to show (every image removed) goes back to the contact
        // sheet (ADR 0014 §2.3, T242 point 9.1); under a filter it waits for the ratings
        // (`refilter_when_ratings_change`).
        if preview_must_leave(
            self.tabs.active(),
            self.ratings_ready(),
            self.active_search_waiting(),
        ) && let Some(position) = self.loupe_follows_visible()
        {
            self.scroll_request = Some(position);
        }
        self.follow_sort(ctx);
    }

    /// Switches the active tab between the contact sheet and the preview (the loupe) without
    /// reloading the tab, so the thumbnails and their cache survive a visit to the preview (ADR
    /// 0011 §4.2). The preview opens on the visible images (`open_folder`), on the first marked
    /// image when "only the marked" is on and the current one is not marked; with nothing visible
    /// it does not open. The window follows in `sync_preview_window` (full screen, T111). Returns
    /// the current image's position in the visible list, so the grid can scroll to it.
    fn switch_mode(&mut self, mode: ViewMode) -> Option<usize> {
        let only_marked = self.settings.shell.filmstrip_marked;
        if mode == ViewMode::Loupe
            && let Some(tab) = self.tabs.active_mut()
            && !tab.visible.is_empty()
            && tab.mode != ViewMode::Loupe
        {
            // With "only the marked" the preview opens on a marked image (U3-Q3, T111).
            tab.preview_start(only_marked);
        }
        let tab = self.tabs.active().cloned()?;
        if mode == ViewMode::Loupe && tab.visible.is_empty() {
            return None;
        }
        self.tabs.set_mode(mode);
        match mode {
            ViewMode::Loupe => {
                self.thumb_worker.pause();
                match self
                    .metadata
                    .begin_load(tab.files, &mut self.metadata_worker)
                {
                    Ok(files) => self.open_loupe_core(&files),
                    Err(error) => self.message = Some(error),
                }
            }
            ViewMode::Grid => {
                self.show_export = false;
                self.exposure.pick_event(PickEvent::LeftPreview);
                self.shown_files.clear();
                self.shown_export_times.clear();
                self.core.open_folder(Vec::new());
                self.thumb_worker.resume();
            }
        }
        self.tabs.active().and_then(Tab::position)
    }

    /// Tells the XMP orientations that changed to both view cores (the compare's too) and makes
    /// the active tab's thumbnails of those files again (ADR 0024 §2.4, T232). The cores keep the
    /// values per path, so nothing is sent again on a mode, tab or folder switch; a file of
    /// another tab gets its thumbnail with the value when that tab is shown. The old texture
    /// stays until the new thumbnail replaces it.
    fn follow_orientations(&mut self) {
        let changes = self.metadata.take_orientation_changes();
        if changes.is_empty() {
            return;
        }
        // The tab's files may be relative; the metadata cache keys by resolved path.
        let active: HashMap<PathBuf, usize> = self
            .tabs
            .active()
            .and_then(|tab| resolve_paths(&tab.files).ok())
            .map(|files| {
                files
                    .into_iter()
                    .enumerate()
                    .map(|(index, path)| (path, index))
                    .collect()
            })
            .unwrap_or_default();
        for (path, value) in changes {
            self.core.set_orientation(path.clone(), value);
            self.second_core.set_orientation(path.clone(), value);
            if let Some(&index) = active.get(&path) {
                self.thumb_grid.forget(index);
            }
        }
    }

    /// Gives the embedded orientations that came back to the metadata cache (ADR 0024 §2.5,
    /// T237). When the reader has stopped, every turn still waiting is answered on the UI thread,
    /// so moves, deletes and "Open in" do not wait for ever. A frame is asked for while reads are
    /// on their way.
    fn follow_embedded_reads(&mut self, ctx: &egui::Context) {
        loop {
            match self.orientation_reader.try_recv() {
                Ok(Some((path, orientation))) => {
                    self.orientation_reads = self.orientation_reads.saturating_sub(1);
                    self.metadata.embedded_read(&path, orientation);
                }
                Ok(None) => break,
                Err(ReaderStopped) => {
                    for path in self.metadata.waiting_orientations() {
                        self.metadata
                            .embedded_read(&path, embedded_orientation(&path));
                    }
                    self.orientation_reads = 0;
                    break;
                }
            }
        }
        if self.orientation_reads > 0 {
            ctx.request_repaint_after(CAPTURE_POLL_INTERVAL);
        }
    }

    /// Takes the worker's finished thumbnails. A thumbnail of a file another program added, marked
    /// at a listing that found the file changed while it was being made, is checked once more
    /// when it comes back, and made anew when the file still differs from the stamp taken before
    /// it was asked for (ADR 0026 §3.2, the addition to F-Q7, T254); so it is asked for again even
    /// when no later listing comes, but not after every answer. Other paths are not read.
    /// RawStride's own writes do not count (T255): while RawStride is writing the file
    /// (`tab_pending`), the mark is taken but nothing is made anew.
    fn poll_thumbnails(&mut self, ctx: &egui::Context) {
        let cwd = std::env::current_dir().ok();
        loop {
            match self.thumb_worker.try_recv() {
                Ok(event) => {
                    // A thumbnail made with an orientation that is no longer the read one is
                    // dropped; the request made after `forget` brings the right one (T232).
                    if event.orientation
                        != read_orientation(&self.metadata, cwd.as_deref(), &event.path)
                    {
                        continue;
                    }
                    if !self.thumb_grid.apply(&event) {
                        continue;
                    }
                    match event.result {
                        Ok(image) => {
                            if let Some(image) = color_image(&image) {
                                let texture = ctx.load_texture(
                                    format!("thumbnail-{}-{}", self.thumb_generation, event.index),
                                    image,
                                    egui::TextureOptions::LINEAR,
                                );
                                self.thumb_textures.insert(event.index, texture);
                            } else {
                                self.message =
                                    Some(shell_text(ShellText::InvalidThumbnail).to_string());
                            }
                        }
                        Err(_) => {
                            self.thumb_textures.remove(&event.index);
                        }
                    }
                    if self.added_files.contains(&event.path)
                        && self.added_files.take_check(&event.path)
                        && !tab_pending(&self.metadata, cwd.as_deref())(&event.path)
                        && self
                            .added_files
                            .is_stale(&event.path, file_stamp(&event.path))
                    {
                        self.thumb_worker.forget_path(&event.path);
                        self.thumb_grid.forget(event.index);
                        self.added_files.made_anew(&event.path);
                        ctx.request_repaint();
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.message = Some(shell_text(ShellText::ThumbnailWorkerStopped).to_string());
                    break;
                }
            }
        }
    }

    fn draw_grid(
        &mut self,
        ui: &mut egui::Ui,
        full: egui::Rect,
        rect: egui::Rect,
        scroll_to: Option<usize>,
        commands: &mut Vec<Command>,
    ) {
        let ctx = ui.ctx().clone();
        let painter = ui.painter().clone();
        let lab = style_lab_current();
        let image = image_area_from(lab.as_ref());
        let marked_width = lab.unwrap_or_default().marked_width;
        painter.rect_filled(full, 0.0, image.background);
        let Some(mut tab) = self.tabs.active().cloned() else {
            return;
        };
        let cell_size = self.thumb_size as f32;
        let stride = cell_size + GRID_SPACING;
        let mut open_loupe = false;
        let mut clicked_cell = None;
        let mut right_clicked_cell = None;
        let mut clicked_button_cell = None;
        // No right-click menu while a dialog holds the program (ADR 0019 §2.9, T221).
        let context_menu = !self.dialog_open();
        // The buttons on a thumbnail (ADR 0017 §2.8, U15, T245): only with the setting on and no
        // dialog open; an open menu or popup is checked per cell below.
        let thumb_buttons = self.settings.shell.thumbnail_buttons && context_menu;
        // A cell's double click this soon after a button click is a plain click: egui counts a
        // double click per pointer, not per widget. The delay is egui's own (`InputOptions`,
        // reached through the context's options; `InputState::options` is private).
        let now = ctx.input(|input| input.time);
        let double_click_delay =
            ctx.options(|options| options.input_options.max_double_click_delay);
        let after_button_click = self
            .thumb_button_clicked_at
            .is_some_and(|at| now - at <= double_click_delay);
        // The tab's files may be relative; the metadata cache keys by resolved path.
        let cwd = std::env::current_dir().ok();
        // A pending anchor of this tab sets the offset once (ADR 0026 §2 point 5, T242); a scroll
        // of this frame wins over it, and another tab drops it.
        let tab_index = self.tabs.active_index();
        let mut anchored = None;
        if let Some(anchor) = &self.grid_anchor {
            let step =
                if anchor.tab != tab_index || anchor.folder != tab.folder || scroll_to.is_some() {
                    AnchorStep::Drop
                } else {
                    anchor_step(
                        anchor,
                        &tab,
                        self.ratings_ready(),
                        stride,
                        self.grid_columns,
                    )
                };
            match step {
                AnchorStep::Set(offset) => {
                    anchored = Some(offset);
                    self.grid_anchor = None;
                }
                AnchorStep::Wait => {}
                AnchorStep::Drop => self.grid_anchor = None,
            }
        }

        // The grid uses the image area only, so it never runs under the status line.
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            let ctrl_held = ui.input(|input| input.modifiers.ctrl || input.modifiers.command);
            let mut area = egui::ScrollArea::vertical()
                .id_salt("contact-sheet")
                .scroll_source(egui::containers::scroll_area::ScrollSource {
                    mouse_wheel: !ctrl_held,
                    ..Default::default()
                })
                .auto_shrink([false, false]);
            if let Some(offset) = anchored {
                area = area.vertical_scroll_offset(offset);
            }
            area.show_viewport(ui, |ui, viewport| {
                let width = ui.available_width().max(0.0);
                let column_count = columns(
                    width.min(u32::MAX as f32) as u32,
                    self.thumb_size,
                    GRID_SPACING as u32,
                );
                self.grid_columns = column_count;
                self.grid_note = Some(grid_note(
                    &tab,
                    tab_index,
                    GridView {
                        offset: viewport.min.y,
                        height: viewport.height(),
                        columns: column_count,
                        cell_size: self.thumb_size,
                    },
                ));
                // Layout, rows and scrolling use positions in `tab.visible`; cells, thumbnails
                // and textures use file indexes (ADR 0014 §4.2).
                let shown = tab.visible.len();
                let rows = shown.div_ceil(column_count);
                let content_height = rows as f32 * stride;
                ui.set_min_size(egui::vec2(width, content_height));

                let positions = visible_range(
                    shown,
                    column_count,
                    self.thumb_size,
                    GRID_SPACING as u32,
                    viewport.min.y,
                    viewport.height(),
                    1,
                );
                let visible_files = tab.visible.get(positions.clone()).unwrap_or(&[]);
                self.thumb_worker
                    .set_visible(index_span(visible_files.iter().copied()));
                let cell = request_cell(self.thumb_size, ctx.pixels_per_point());
                for index in self.thumb_grid.to_request_indexes(visible_files, cell) {
                    if let Some(path) = tab.files.get(index) {
                        if self.added_files.contains(path) {
                            self.added_files.note_requested(path, file_stamp(path));
                        }
                        let orientation = read_orientation(&self.metadata, cwd.as_deref(), path);
                        self.thumb_worker.request(ThumbnailRequest {
                            generation: self.thumb_generation,
                            index,
                            path: path.clone(),
                            cell,
                            orientation,
                        });
                        self.thumb_grid.mark_requested(index, cell);
                    }
                }
                self.poll_thumbnails(&ctx);

                let keep = visible_range(
                    shown,
                    column_count,
                    self.thumb_size,
                    GRID_SPACING as u32,
                    viewport.min.y,
                    viewport.height(),
                    3,
                );
                let keep_files = tab.visible.get(keep).unwrap_or(&[]);
                for index in self.thumb_grid.forget_not_in(keep_files) {
                    self.thumb_textures.remove(&index);
                }

                let origin = ui.min_rect().min;
                let painter = ui.painter().clone();
                let mut clicked = None;
                let mut right_clicked = None;
                let mut clicked_button = None;
                let pointer = ui.input(|input| input.pointer.hover_pos());
                for (position, &index) in positions.clone().zip(visible_files) {
                    let Some(path) = tab.files.get(index) else {
                        continue;
                    };
                    let row = position / column_count;
                    let column = position % column_count;
                    let cell_rect = egui::Rect::from_min_size(
                        egui::pos2(
                            origin.x + column as f32 * stride,
                            origin.y + row as f32 * stride,
                        ),
                        egui::vec2(cell_size, cell_size),
                    );
                    let image_size = (cell_size - GRID_LABEL_HEIGHT).max(1.0);
                    let image_rect = egui::Rect::from_center_size(
                        egui::pos2(cell_rect.center().x, cell_rect.min.y + image_size * 0.5),
                        egui::vec2(image_size, image_size),
                    );
                    let label_rect = egui::Rect::from_min_max(
                        egui::pos2(cell_rect.min.x, cell_rect.max.y - GRID_LABEL_HEIGHT),
                        cell_rect.max,
                    );
                    // Made before the cell is painted, so the cell under the pointer can be
                    // lighter (ADR 0017 U19-Q9, T396); it paints nothing.
                    let response = ui.interact(
                        cell_rect,
                        ui.make_persistent_id(("grid-cell", index)),
                        egui::Sense::click(),
                    );
                    let hovered = context_menu
                        && response.contains_pointer()
                        && !egui::Popup::is_any_open(ui.ctx());
                    let marks = if self.settings.shell.edit_marks {
                        edit_marks(&self.image_edits(path))
                    } else {
                        EditMarks::default()
                    };
                    let marks_rect = paint_cell(
                        &painter,
                        CellRects {
                            cell: cell_rect,
                            image: image_rect,
                            label: label_rect,
                        },
                        path,
                        shown_rating(&self.metadata, cwd.as_deref(), path),
                        marks,
                        tab.selection.is_marked(index),
                        index == tab.current,
                        hovered,
                        self.thumb_grid.state(index),
                        self.thumb_textures.get(&index),
                        &image,
                        marked_width,
                    );
                    if let Some(rect) = marks_rect
                        && response
                            .hover_pos()
                            .is_some_and(|point| rect.contains(point))
                    {
                        response.clone().on_hover_text(edit_marks_hover_text(marks));
                    }
                    if response.double_clicked() && !after_button_click {
                        // The first click of the pair already made this image current.
                        open_loupe = true;
                    } else if response.clicked() {
                        let (ctrl, shift) = ui.input(|input| {
                            (
                                input.modifiers.ctrl || input.modifiers.command,
                                input.modifiers.shift,
                            )
                        });
                        clicked = Some((index, ctrl, shift));
                    }
                    // The right-click menu on a cell only, not on the empty part of the
                    // contact sheet (ADR 0019 §2.9, E-Q15, E-Q16, T221).
                    if context_menu {
                        if response.secondary_clicked() {
                            right_clicked = Some(index);
                        }
                        response.context_menu(|ui| self.image_context_menu(ui, commands));
                    }
                    // The four buttons while the pointer is over the cell (`contains_pointer`:
                    // `hovered` is false over a button) and no menu or popup is open; the
                    // check reads egui's memory, so it also sees a right-click menu of a cell
                    // drawn later in the frame (ADR 0017 §2.8, U15-Q3, T245).
                    if thumb_buttons {
                        let draw =
                            response.contains_pointer() && !egui::Popup::is_any_open(ui.ctx());
                        // The cell's image as if it were current, by the menu items' rules
                        // (U15-Q5): a cell in the contact sheet is a shown image, so the rotations
                        // (`tab.position()`) and Preview (a visible list) can run; Metadata… only
                        // for a kind with metadata support, which `open_window` needs.
                        let facts = ButtonFacts {
                            rotate: true,
                            metadata: supports_rating(path),
                            preview: true,
                        };
                        let under_pointer = pointer.and_then(|at| button_at(image_rect, at));
                        for button in THUMB_BUTTONS {
                            let button_id =
                                ui.make_persistent_id(("grid-cell-button", index, button));
                            // While this button's right-click menu is open, its area and menu
                            // are kept each frame, or egui closes the popup as abandoned; the
                            // button itself is not drawn while a popup is open (T245 point 11).
                            let menu_open =
                                egui::Popup::is_id_open(ui.ctx(), button_id.with("popup"));
                            let drawn = draw && button.shown(&facts);
                            if !drawn && !menu_open {
                                continue;
                            }
                            let button_rect = button_rect(image_rect, button);
                            // Added after the cell, so a click on it is the button's alone.
                            let mut button_response =
                                ui.interact(button_rect, button_id, egui::Sense::click());
                            if drawn {
                                let disc = if under_pointer == Some(button) {
                                    image_area::THUMB_BUTTON_DISC_HOVERED
                                } else {
                                    image_area::THUMB_BUTTON_DISC
                                };
                                painter.circle_filled(
                                    button_rect.center(),
                                    button_rect.width() * 0.5,
                                    disc,
                                );
                                paint_thumb_button_symbol(&painter, button_rect, button);
                                let command = button.command();
                                let key = menu_items()
                                    .into_iter()
                                    .find(|item| item.command == command)
                                    .and_then(|item| menu_key(item, &self.key_map));
                                button_response = button_response
                                    .on_hover_text(thumb_button_hover_text(command, key));
                                if button_response.clicked() {
                                    clicked_button = Some((index, button));
                                    self.thumb_button_clicked_at = Some(now);
                                }
                            }
                            // A right click on a button is a right click on the cell.
                            if button_response.secondary_clicked() {
                                right_clicked = Some(index);
                            }
                            button_response
                                .context_menu(|ui| self.image_context_menu(ui, commands));
                        }
                    }
                }

                if let Some(position) = scroll_to {
                    let row = position / column_count;
                    let column = position % column_count;
                    let target = egui::Rect::from_min_size(
                        egui::pos2(
                            origin.x + column as f32 * stride,
                            origin.y + row as f32 * stride,
                        ),
                        egui::vec2(cell_size, cell_size),
                    );
                    ui.scroll_to_rect(target, Some(egui::Align::Center));
                }
                if visible_files
                    .iter()
                    .any(|&index| matches!(self.thumb_grid.state(index), CellState::Requested))
                {
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
                if let Some(click) = clicked {
                    clicked_cell = Some(click);
                }
                if let Some(index) = right_clicked {
                    right_clicked_cell = Some(index);
                }
                if let Some(click) = clicked_button {
                    clicked_button_cell = Some(click);
                }
            });
        });
        if let Some((index, ctrl, shift)) = clicked_cell {
            self.click(index, ctrl, shift);
        }
        if let Some(index) = right_clicked_cell {
            self.right_click(index);
        }
        if let Some((index, button)) = clicked_button_cell {
            self.thumb_button_click(&ctx, index, button);
        }
        if open_loupe {
            self.switch_mode(ViewMode::Loupe);
        }
        // The status line shows the tab as it is after this frame's click.
        if let Some(active) = self.tabs.active() {
            tab = active.clone();
        }

        let counts = self.tab_search_counts(&tab);
        let reading_metadata = counts
            .filter(|counts| counts.done < counts.total)
            .map(|counts| reading_metadata_text(counts.done, counts.total));
        let nothing_shown = (tab.visible.is_empty() && !tab.files.is_empty())
            .then(|| self.nothing_shown_text(&tab, reading_metadata.as_deref()));
        let painter = ui.painter().clone();
        if tab.visible.is_empty() {
            let text = nothing_shown.clone().unwrap_or_else(|| {
                self.message
                    .clone()
                    .unwrap_or_else(|| shell_text(ShellText::DropHere).to_string())
            });
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(18.0),
                image_area::TEXT,
            );
        }
        let import_status = self.hidden_import_status();
        // The status line is always shown in full (T110: `I` toggles the inspector now).
        {
            let current_path = tab
                .position()
                .and_then(|_| tab.files.get(tab.current))
                .cloned();
            let mut parts = if let (Some(position), Some(path)) = (tab.position(), &current_path) {
                // "3 / 12 (av 31) · 12 markerade · TN100423.ARW": the marking before the name
                // (owner decision 2026-11-10; ADR 0014 §5.3 lists the parts).
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                let mut parts = vec![position_text(
                    position,
                    tab.visible.len(),
                    tab.shown_total(),
                )];
                if let Some(marked) = marked_text(tab.selection.count()) {
                    parts.push(marked);
                }
                parts.push(name);
                parts
            } else {
                vec![
                    nothing_shown
                        .unwrap_or_else(|| shell_text(ShellText::NoImageSelected).to_string()),
                ]
            };
            if let Some(reading_metadata) = reading_metadata {
                if parts.first() != Some(&reading_metadata) {
                    parts.push(reading_metadata);
                }
            } else if let Some(unreadable) =
                counts.and_then(|counts| unreadable_images_text(counts.unreadable))
            {
                parts.push(unreadable);
            }
            if let Some(message) = &self.message {
                parts.push(message.clone());
            }
            if let Some(applying) = self.template_batch_status() {
                parts.push(applying);
            }
            if let Some(capturing) = self.capture_batch_status() {
                parts.push(capturing);
            }
            if let Some(sorting) = self.sort_status() {
                parts.push(sorting);
            }
            if let Some(notice) = self.metadata.notice(current_path.as_deref()) {
                parts.push(notice);
            }
            if let Some(status) = import_status {
                // An empty line takes the import status alone, without a separator.
                if let [only] = parts.as_slice()
                    && only.is_empty()
                {
                    parts.clear();
                }
                parts.push(status);
            }
            let line = status_line_text(&parts);
            // The thumbnail size moved to the command bar (T109).
            self.next_status = StatusBar {
                line,
                mode: None,
                sharpen: None,
                exposure: None,
            };
        }
    }

    /// Why a tab with files shows nothing (ADR 0014 §2.4, §5.3, Q7): the read error, the ratings
    /// still being read under an active filter, the metadata reads, or no match.
    fn nothing_shown_text(&self, tab: &Tab, reading_metadata: Option<&str>) -> String {
        if tab.filter.is_active() {
            if let Some(error) = self.metadata.read_error() {
                return editor_text(&EditorText::MetadataError { error });
            }
            if !self.ratings_ready() {
                return READING_RATINGS_TEXT.to_string();
            }
        }
        reading_metadata.map_or_else(|| no_match_text(tab.shown_total()), str::to_owned)
    }

    fn tab_action(&mut self, action: TabAction) {
        match action {
            TabAction::Next => self.tabs.next(),
            TabAction::Previous => self.tabs.previous(),
            TabAction::Close => {
                self.tabs.close_active();
                self.load_activated_tab();
                self.prune_metadata_to_open_tabs();
                return;
            }
        }
        self.load_activated_tab();
    }

    fn prune_metadata_to_open_tabs(&mut self) {
        let current_dir = match std::env::current_dir() {
            Ok(current_dir) => current_dir,
            Err(error) => {
                self.message = Some(prune_error_text(&error.to_string()));
                return;
            }
        };
        let open_files: Vec<PathBuf> = self
            .tabs
            .tabs()
            .iter()
            .flat_map(|tab| &tab.files)
            .map(|path| {
                if path.is_absolute() {
                    path.clone()
                } else {
                    current_dir.join(path)
                }
            })
            .collect();
        self.metadata
            .prune(|path| open_files.iter().any(|open_path| open_path == path));
    }

    /// The anchor of a zoom: the pointer (physical pixels inside the image area) or the centre.
    fn anchor(&self, pointer: Option<egui::Pos2>, rect: egui::Rect, ppp: f32) -> Option<[f64; 2]> {
        zoom_anchor(self.anchor_at_pointer, pointer, rect, ppp)
    }

    fn act(&mut self, action: Action, anchor: Option<[f64; 2]>) {
        self.exposure.pick_event(PickEvent::ViewAction(action));
        match action {
            // Steps go through the tab's visible list; the core follows (ADR 0014 §4.4).
            Action::Next => self.loupe_move(LoupeMove::Next),
            Action::Previous => self.loupe_move(LoupeMove::Previous),
            Action::First => self.loupe_move(LoupeMove::First),
            Action::Last => self.loupe_move(LoupeMove::Last),
            Action::ToggleZoom => self.core.toggle_zoom(anchor),
            Action::Fit => self.core.fit(),
            Action::ZoomStep(n) => self.core.zoom_steps(n, anchor),
            Action::ToggleAnchor => self.anchor_at_pointer = !self.anchor_at_pointer,
            // The inspector open ↔ collapsed, as Visa ▸ Inspektör (U2-Q3, T110).
            Action::ToggleInfo => self.toggle_column(false),
            Action::ToggleMode => self.core.toggle_mode(),
            Action::OpenMetadata => self.open_metadata_window(),
        }
    }

    /// Opens the metadata window for the current image (ADR 0007 I10n, D16, T107) and asks for
    /// its metadata at once; with two or more images marked on the current image if it is marked,
    /// else on the first marked one (U12c-Q1, T126). Nothing happens with no image shown, a kind
    /// without metadata support, or a window already open.
    fn open_metadata_window(&mut self) {
        let cwd = std::env::current_dir().ok();
        let Some(path) = metadata_subject(self.tabs.active(), cwd.as_deref()) else {
            return;
        };
        self.open_metadata_window_on(path);
    }

    /// Opens the metadata window on `path` (as the metadata cache keys it) and asks for its
    /// metadata at once: from `open_metadata_window`, and from the Metadata… button on a
    /// thumbnail with the clicked image (ADR 0017 §2.8, U15-Q4, T245). "Apply to {n} Marked"
    /// gets the marked images of the active tab as before. Nothing happens for a kind without
    /// metadata support or while a metadata or settings window is open.
    fn open_metadata_window_on(&mut self, path: PathBuf) {
        // Not while the settings window is open: the window's read must use the saved settings.
        if self.metadata_window.is_some() || self.settings_window.is_some() {
            return;
        }
        let cwd = std::env::current_dir().ok();
        let marked = marked_subjects(self.tabs.active(), cwd.as_deref());
        if self.metadata.open_window(&path, &mut self.metadata_worker) {
            self.metadata_window = Some(MetadataWindow::new(path, marked));
        }
    }

    /// Closes the metadata window without writing.
    fn close_metadata_window(&mut self) {
        self.metadata_window = None;
        // The next opening is placed in the middle of the image area again (T131). Reset here,
        // not only when a frame is drawn without the window: `M` may open it again in the very
        // next frame, before the window is drawn (reviewer's fix).
        self.metadata_window_shown = false;
        self.metadata.close_window();
    }

    /// The image the metadata window on `path` moves to with "Previous" (`forward` false) or
    /// "Next" (ADR 0017 §2.3.1, U12-Q3, T112): its file index in the active tab and its path as
    /// the metadata cache keys it. It steps between the marked images when the window's image is
    /// marked and two or more are, else between the shown images of the active tab
    /// (`metadata_steps`, U15-Q9, T244), skipping kinds without metadata support; `None` at the
    /// first or last such image. The marking is read from the tab each time, so it is the marking
    /// as it is at the step (the window is modal; a rating chosen in the window can refilter the
    /// tab when the window moves, U10c-Q4, and the refilter may unmark images it hides,
    /// `Tab::refilter`).
    fn window_neighbour(&self, path: &Path, forward: bool) -> Option<(usize, PathBuf)> {
        let tab = self.tabs.active()?;
        let cwd = std::env::current_dir().ok();
        let key = |file: &PathBuf| match cwd.as_deref() {
            Some(cwd) => resolve_path(cwd, file),
            None => file.clone(),
        };
        let current = tab.files.iter().position(|file| key(file) == path)?;
        let steps = metadata_steps(
            &tab.visible,
            &tab.selection.marked_in(&tab.visible),
            current,
        );
        let index = metadata_neighbour(&steps, current, forward, |index| {
            tab.files
                .get(index)
                .is_some_and(|file| supports_rating(file))
        })?;
        Some((index, key(tab.files.get(index)?)))
    }

    /// Does a move or a close of the metadata window (`window`, taken out of `self`). A move
    /// that finds no image in its direction keeps the window on its image.
    fn leave_metadata_window(
        &mut self,
        ctx: &egui::Context,
        mut window: MetadataWindow,
        leave: WindowLeave,
    ) {
        match leave {
            WindowLeave::Close => {
                let refilter = window_refilter(window.rated, Some(leave), None);
                self.close_metadata_window();
                if refilter == WindowRefilter::AsAfterKey
                    && let Some(Some(position)) = self.after_rating()
                {
                    self.scroll_request = Some(position);
                }
            }
            WindowLeave::Move { forward } => {
                // Found in the visible list as it is, before any refilter (U10c-Q4).
                let target = self.window_neighbour(&window.path, forward);
                if let Some((index, path)) = target
                    && self.metadata.move_window(&path, &mut self.metadata_worker)
                {
                    let refilter = window_refilter(window.rated, Some(leave), Some(index));
                    // The window stays open at its place and size (its id does not change); the
                    // form is emptied while the new image's read runs. The marking is kept.
                    let marked = std::mem::take(&mut window.marked);
                    self.metadata_window = Some(MetadataWindow::new(path, marked));
                    self.current_follows_window(index, refilter);
                } else {
                    // Nowhere to go (the shown images changed meanwhile). After a write that
                    // succeeded, the read after it refills the form.
                    if self.metadata.editor_reloading() {
                        window.expect_reload = true;
                    }
                    self.metadata_window = Some(window);
                }
                ctx.request_repaint();
            }
        }
    }

    /// After the metadata window moved to file `index` (ADR 0017 §2.3.1, U12-Q2, T112): it is the
    /// current image of the active tab, scrolled into view in the contact sheet or shown in the
    /// preview as a step shows it. The marking is not changed (§2.2, review finding 6). With
    /// `KeepNeighbour` (a rating was chosen in the window, U10c-Q4, T124) the tab is first
    /// refiltered keeping that image; a shown preview then gets the new visible list.
    fn current_follows_window(&mut self, index: usize, refilter: WindowRefilter) {
        let Some(tab) = self.tabs.active_mut() else {
            return;
        };
        tab.current = index;
        let changed = match refilter {
            WindowRefilter::KeepNeighbour(keep) => self.refilter_active(Some(keep)),
            WindowRefilter::Nothing | WindowRefilter::AsAfterKey => false,
        };
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let (mode, position) = (tab.mode, tab.position());
        match (mode, position) {
            (ViewMode::Grid, _) => self.scroll_request = position,
            (ViewMode::Loupe, _) if changed => {
                if let Some(position) = self.loupe_follows_visible() {
                    self.scroll_request = Some(position);
                }
            }
            (ViewMode::Loupe, Some(position)) => self.core.go(position),
            (ViewMode::Loupe, None) => {}
        }
    }

    /// A rating or label for the metadata window's image (ADR 0017 U10c-Q1–Q3, T124), from its
    /// buttons or its keys: queued at once through the path of the keys (`set_ratings` with the
    /// one image), refused as the keys refuse it. Not part of the form's edits, and the tab is not
    /// refiltered until the window moves or closes (U10c-Q4).
    fn rate_window(&mut self, window: &mut MetadataWindow, action: RatingKey) {
        match self
            .metadata
            .set_ratings(std::slice::from_ref(&window.path), action)
        {
            Ok(_) => window.rated = true,
            Err(RatingRefused::Unsupported) => {
                self.message = Some(UNSUPPORTED_TEXT.to_owned());
            }
            Err(error) => self.message = Some(error.to_string()),
        }
    }

    /// Adds the values of the metadata window's write that succeeded to the recent values (ADR
    /// 0017 U12a-Q2, T141), and saves them when they changed.
    fn record_window_values(&mut self, window: &mut MetadataWindow) {
        let recorded = std::mem::take(&mut window.recorded);
        if self.field_values.add_written(&recorded) {
            self.save_field_values();
        }
    }

    /// Saves `field-values.txt` (U12a-Q6, T141); a failure is written to the log.
    fn save_field_values(&self) {
        if let Some(path) = &self.field_values_path
            && let Err(error) = save_field_values(path, &self.field_values)
        {
            eprintln!("rawstride: the field values could not be saved: {error}");
        }
    }

    /// Writes the window's edits as OK writes them (T105, T107); `then` is the move or close to
    /// do once the write succeeded without notices. Field errors are shown and nothing is written;
    /// a write that cannot be sent shows why. Returns `then` when there is nothing to write.
    fn write_window(
        &mut self,
        ctx: &egui::Context,
        window: &mut MetadataWindow,
        then: WindowLeave,
    ) -> Option<WindowLeave> {
        let (edits, written, lists_with_errors) = match &window.body {
            WindowBody::Form(state) => (
                state.form.edits(),
                state.form.written_values(),
                state.form.lists_with_errors(),
            ),
            WindowBody::Loading | WindowBody::ReadError(_) => return Some(then),
        };
        let outcome = match edits {
            Ok(edits) if edits.is_empty() => return Some(then),
            // Field errors: nothing is written, the errors are shown under their fields and the
            // status line names them (U11c-Q9, T181).
            Err(errors) => {
                window.status = not_saved_status(&errors, lists_with_errors);
                window.errors = errors;
                WriteOutcome::FieldErrors
            }
            Ok(edits) => {
                window.errors.clear();
                window.status = EditorStatus::Idle;
                match self
                    .metadata
                    .save_edits(&window.path, edits, &mut self.metadata_worker)
                {
                    Ok(()) => {
                        window.after_save = Some(then);
                        // Recent values once the write has succeeded (U12a-Q2, T141).
                        window.written = written;
                        ctx.request_repaint();
                        return None;
                    }
                    Err(message) => {
                        window.status = EditorStatus::Failed(message);
                        WriteOutcome::Failure
                    }
                }
            }
        };
        match leave_decision(true, SaveAnswer::Save, Some(outcome)) {
            LeaveDecision::Leave => Some(then),
            LeaveDecision::Write
            | LeaveDecision::StayWithEdits
            | LeaveDecision::StayShowingNotices => None,
        }
    }

    /// The metadata window (ADR 0007 I10n, D16, T107, ADR 0017 §2.3.1, T112): modal, movable and
    /// resizable, its contents in a scroll area and the buttons below it. Every text comes from
    /// `editor_text`, the form (labels, notes, field errors, warnings), `notice_text`,
    /// `panel_text` or `info_panel.rs`, or is data (the file name, values).
    fn draw_metadata_window(&mut self, ctx: &egui::Context) {
        // Taken every frame, so nothing is left over from a window that was closed meanwhile.
        let events = self.metadata.take_editor_events();
        let read = self.metadata.take_window_read();
        let Some(mut window) = self.metadata_window.take() else {
            self.metadata_window_shown = false;
            return;
        };
        for event in events {
            if let Some(leave) = window.apply(event) {
                self.record_window_values(&mut window);
                self.leave_metadata_window(ctx, window, leave);
                return;
            }
        }
        self.record_window_values(&mut window);
        // The batch of "Apply to All Marked" locks the window as its own write does (U12c-Q5).
        let batch_progress = self.metadata.batch_progress();
        let saving = self.metadata.editor_saving() || batch_progress.is_some();
        let locked = saving || self.metadata.editor_reloading();
        if let Some(result) = read {
            window.read_arrived(result, locked);
        }
        let waiting = self.metadata.window_waiting();
        // Load Template… or Save as Template… waits for the template thread (T301): not part of
        // `locked`, so no "Saving…" is shown and a read still refills the form.
        let template_waiting = window.template_waiting.is_some();
        if locked || waiting || template_waiting {
            ctx.request_repaint_after(WINDOW_POLL_INTERVAL);
        }
        // The window's keys (U12-Q1) and its rating keys (U10c-Q2, T124) are taken before the
        // form is drawn, so they work while a field has the keyboard and never reach it.
        let (keys, rating_keys): (Vec<EditorKeyAction>, Vec<RatingKey>) = ctx.input_mut(|input| {
            let mut keys = Vec::new();
            let mut rating_keys = Vec::new();
            input.events.retain(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    let ctrl = modifiers.ctrl || modifiers.command;
                    if let Some(action) =
                        editor_key_action(*key, ctrl, modifiers.shift, modifiers.alt)
                    {
                        keys.push(action);
                        false
                    } else if let Some(action) =
                        editor_rating_key(*key, ctrl, modifiers.shift, modifiers.alt)
                    {
                        rating_keys.push(action);
                        false
                    } else {
                        true
                    }
                }
                _ => true,
            });
            (keys, rating_keys)
        });
        let escape = std::mem::take(&mut window.escape);
        if std::mem::take(&mut window.value_list_escape) {
            window.value_list = None;
        }
        let asking_save = window.question.is_some();
        // The confirmation of "Apply to All Marked" (U12c-Q4, T126) is asked as the save question.
        let apply_lines = window
            .apply_question
            .as_ref()
            .map(|plan| plan.lines.clone());
        let asking = asking_save || apply_lines.is_some();
        let has_form = matches!(window.body, WindowBody::Form(_));
        // "Apply to {n} Marked" with two or more marked, enabled when `apply_allowed` (the
        // window's image is marked, no field errors, something to write to the other images), no
        // write runs and no question is asked (U12c-Q2). Greyed, with a tooltip, while a
        // capture-time batch holds the batch slot (T389 point 5).
        let marked_count = window.marked.len();
        let capture_progress = self.metadata.capture_batch_progress();
        let can_apply = apply_to_marked_enabled(
            !locked
                && !asking
                && !template_waiting
                && match &window.body {
                    WindowBody::Form(state) => {
                        apply_allowed(&state.form, &window.path, &window.marked)
                    }
                    WindowBody::Loading | WindowBody::ReadError(_) => false,
                },
            capture_progress,
        );
        let apply_tooltip = capture_progress
            .is_some()
            .then(|| capture_summary_text(CaptureSummaryText::WaitForWrites));
        let mut apply = false;
        let mut apply_answer = None;
        // No move while the read, a write or the template thread runs, nor at the first or last
        // supported image.
        let busy = locked || waiting || template_waiting;
        let can_previous = !busy && self.window_neighbour(&window.path, false).is_some();
        let can_next = !busy && self.window_neighbour(&window.path, true).is_some();
        let create_iim = self.settings.create_iim;
        let warnings = match &window.body {
            WindowBody::Form(state) => state.form.warnings(&state.read, create_iim),
            WindowBody::Loading | WindowBody::ReadError(_) => Vec::new(),
        };
        let form_before = match &window.body {
            WindowBody::Form(state) => Some(state.form.clone()),
            WindowBody::Loading | WindowBody::ReadError(_) => None,
        };
        let mut choice = None;
        // The sections whose heading was clicked (T123), and their state as it is now.
        let mut toggled_sections = Vec::new();
        // The rating and label buttons show the store's value, as the badges do (T124).
        let rating = self.metadata.shown_rating(&window.path).cloned();
        let mut rating_choice = None;
        let shell = self.settings.shell.clone();
        // The sections and items the form shows, in their order (U10b, T278); the Settings window
        // is never open with this window, so it does not change under the form.
        let layout = self.settings.editor_layout.clone();
        let mut ok = false;
        let mut cancel = false;
        let mut previous = false;
        let mut next = false;
        let mut save_and_next = false;
        let mut answer = None;
        // "Copy All Fields" while the form is shown; "Paste All Fields" when something is copied
        // and the form is enabled (U12b-Q3, T125). Both buttons are hidden while asking.
        let can_copy = has_form && !template_waiting;
        let can_paste =
            self.copied_fields.is_some() && has_form && !locked && !asking && !template_waiting;
        // Load Template… and Save as Template… while the form is shown and enabled (U13-Q22,
        // T301); Save as Template… also without changes. Neither has a key.
        let can_template = has_form && !locked && !asking && !template_waiting;
        let mut load_template = false;
        let mut save_template = false;
        let paste_tooltip = self.copied_fields.as_ref().map(|copied| {
            editor_text(&EditorText::PasteTooltip {
                fields: copied.count(),
                file: copied.file().to_string(),
            })
        });
        let mut copy = false;
        let mut paste = false;
        // While the question is shown the window's keys do nothing.
        if !asking {
            for key in keys {
                match key {
                    EditorKeyAction::Previous => previous |= can_previous,
                    EditorKeyAction::Next => next |= can_next,
                    EditorKeyAction::SaveAndNext => save_and_next |= can_next,
                    EditorKeyAction::CopyAllFields => copy |= can_copy,
                    EditorKeyAction::PasteAllFields => paste |= can_paste,
                }
            }
        }

        // Modal (D16): the program behind takes no clicks, drags or wheel while the window is open.
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("metadata-window-backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let response = ui.allocate_response(screen.size(), egui::Sense::click_and_drag());
                ui.painter().rect_filled(response.rect, 0.0, BACKDROP);
            });

        let window_id = egui::Id::unique("metadata-window");
        // The size it opens with: wide enough for two columns when the program window allows
        // (U10b-Q10, T304); the user can resize it.
        let open_size = metadata_window_size(screen.size());
        let mut metadata_window = egui::Window::new(editor_text(&EditorText::WindowTitle {
            file: window.file.clone(),
        }))
        .id(window_id)
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(true)
        .default_size(open_size);
        // Placed in the middle of the image area on the first frame it is drawn (T131), and left
        // to the user after that: egui remembers the position by the window's id, so it is set
        // here once rather than given as a default, which the remembered position would win over.
        if !std::mem::replace(&mut self.metadata_window_shown, true) {
            // The size the window had when it was last open, else the size it opens with.
            let size = ctx
                .memory(|memory| memory.area_rect(window_id))
                .map_or(open_size, |rect| rect.size());
            let image_area = self.image_area.unwrap_or(screen);
            let position = metadata_window_position(image_area, size, screen);
            metadata_window = metadata_window.current_pos(position);
            // egui 0.37 puts a window that is moved by its title bar back at the position it
            // remembers after `current_pos` was applied (`Window::show_dyn`,
            // `pivot_pos_before_begin`), so the remembered position is replaced too (reviewer's
            // fix after the owner's hand check).
            if let Some(mut state) = egui::AreaState::load(ctx, window_id) {
                state.set_left_top_pos(position);
                ctx.memory_mut(|memory| {
                    memory.areas_mut().set_state(
                        egui::LayerId::new(egui::Order::Foreground, window_id),
                        state,
                    );
                });
            }
        }
        // The "▼" lists of recent and own values (U12a, T141).
        let mut value_ui = ValueUi {
            values: &self.field_values,
            list: &mut window.value_list,
            actions: Vec::new(),
        };
        metadata_window.show(ctx, |ui| {
            let error_color = ui.visuals().error_fg_color;
            egui::Panel::bottom("metadata-window-buttons")
                .resizable(false)
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    ui.add_space(WINDOW_BUTTON_SPACING);
                    if let Some((current, total)) = batch_progress {
                        ui.label(editor_text(&EditorText::Writing { current, total }));
                    } else if saving {
                        ui.label(editor_text(&EditorText::Saving));
                    } else {
                        match &window.status {
                            EditorStatus::Idle => {}
                            EditorStatus::Saved(notices) => {
                                ui.label(editor_text(&EditorText::Saved));
                                for notice in notices {
                                    ui.label(notice);
                                }
                            }
                            EditorStatus::Batch(lines) | EditorStatus::Template(lines) => {
                                for line in lines {
                                    if line.error {
                                        ui.label(
                                            egui::RichText::new(&line.text).color(error_color),
                                        );
                                    } else {
                                        ui.label(&line.text);
                                    }
                                }
                            }
                            EditorStatus::Failed(message) => {
                                ui.label(egui::RichText::new(message).color(error_color));
                            }
                        }
                    }
                    if let Some(lines) = &apply_lines {
                        ui.label(
                            egui::RichText::new(editor_text(&EditorText::ApplyTitle)).strong(),
                        );
                        for line in lines {
                            ui.label(line);
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(editor_text(&EditorText::Write)).clicked() {
                                apply_answer = Some(true);
                            }
                            if ui.button(editor_text(&EditorText::Cancel)).clicked() {
                                apply_answer = Some(false);
                            }
                        });
                    } else if asking_save {
                        ui.label(editor_text(&EditorText::SaveQuestion));
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(editor_text(&EditorText::Save)).clicked() {
                                answer = Some(SaveAnswer::Save);
                            }
                            if ui.button(editor_text(&EditorText::Discard)).clicked() {
                                answer = Some(SaveAnswer::Discard);
                            }
                            if ui.button(editor_text(&EditorText::Cancel)).clicked() {
                                answer = Some(SaveAnswer::Cancel);
                            }
                        });
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            copy |= ui
                                .add_enabled(
                                    can_copy,
                                    egui::Button::new(editor_text(&EditorText::CopyAllFields)),
                                )
                                .clicked();
                            let mut paste_button = ui.add_enabled(
                                can_paste,
                                egui::Button::new(editor_text(&EditorText::PasteAllFields)),
                            );
                            if let Some(tooltip) = &paste_tooltip {
                                paste_button = paste_button
                                    .on_hover_text(tooltip)
                                    .on_disabled_hover_text(tooltip);
                            }
                            paste |= paste_button.clicked();
                            load_template |= ui
                                .add_enabled(
                                    can_template,
                                    egui::Button::new(editor_text(&EditorText::LoadTemplate)),
                                )
                                .clicked();
                            save_template |= ui
                                .add_enabled(
                                    can_template,
                                    egui::Button::new(editor_text(&EditorText::SaveAsTemplate)),
                                )
                                .clicked();
                            previous |= ui
                                .add_enabled(
                                    can_previous,
                                    egui::Button::new(editor_text(&EditorText::Previous)),
                                )
                                .clicked();
                            next |= ui
                                .add_enabled(
                                    can_next,
                                    egui::Button::new(editor_text(&EditorText::Next)),
                                )
                                .clicked();
                            save_and_next |= ui
                                .add_enabled(
                                    can_next,
                                    egui::Button::new(editor_text(&EditorText::SaveAndNext)),
                                )
                                .clicked();
                            if marked_count > 1 {
                                let button = ui.add_enabled(
                                    can_apply,
                                    egui::Button::new(editor_text(&EditorText::ApplyToMarked {
                                        images: marked_count,
                                    })),
                                );
                                let button = match apply_tooltip {
                                    Some(tooltip) => button.on_disabled_hover_text(tooltip),
                                    None => button,
                                };
                                apply |= button.clicked();
                            }
                            // Until the read is back, or when it failed, no "OK".
                            if has_form {
                                ok = ui
                                    .add_enabled(
                                        !locked && !template_waiting,
                                        egui::Button::new(editor_text(&EditorText::Ok)),
                                    )
                                    .clicked();
                            }
                            cancel = ui
                                .add_enabled(
                                    !saving,
                                    egui::Button::new(editor_text(&EditorText::Cancel)),
                                )
                                .clicked();
                        });
                    }
                    ui.add_space(WINDOW_BUTTON_SPACING);
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    // Under the title: how many images are marked (U12c-Q1), and that OK and
                    // Save write this image only (U12d-Q4).
                    if marked_count > 1 {
                        ui.label(editor_text(&EditorText::MarkedImages {
                            images: marked_count,
                        }));
                        ui.label(editor_text(&EditorText::ThisImageOnly));
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("metadata-window-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| match &mut window.body {
                            WindowBody::Loading => {
                                ui.label(panel_text(&PanelText::Loading));
                            }
                            WindowBody::ReadError(error) => {
                                ui.label(
                                    egui::RichText::new(panel_text(&PanelText::ReadError(
                                        error.clone(),
                                    )))
                                    .color(error_color),
                                );
                            }
                            WindowBody::Form(state) => {
                                let response = draw_window_form(
                                    ui,
                                    state,
                                    &window.errors,
                                    &warnings,
                                    !locked && !asking && !template_waiting,
                                    &shell,
                                    &layout,
                                    rating.as_ref(),
                                    !asking && !template_waiting,
                                    &mut window.section_heights,
                                    &mut value_ui,
                                );
                                choice = response.choice;
                                toggled_sections = response.toggled;
                                rating_choice = response.rating;
                            }
                        });
                });
        });

        // "Add to My Values" and "×" (U12a-Q3, T141), saved at once.
        let ValueUi { actions, .. } = value_ui;
        let mut values_changed = false;
        for action in actions {
            values_changed |= match action {
                ValueAction::AddOwn(field, values) => self.field_values.add_own(field, &values),
                ValueAction::RemoveOwn(field, value) => self.field_values.remove_own(field, &value),
            };
        }
        if values_changed {
            self.save_field_values();
        }
        // Remembered in settings.txt at exit, as the inspector's sections (U10-Q6).
        for section in toggled_sections {
            self.settings.shell.toggle_editor_section(section);
        }
        // A rating or label is queued at once (U10c-Q3); while the question is shown the rating
        // keys do nothing (the buttons are disabled then), nor while the template thread is waited
        // for (T301).
        if !asking && !template_waiting {
            let chosen: Vec<RatingKey> = rating_keys.into_iter().chain(rating_choice).collect();
            if !chosen.is_empty() {
                for action in chosen {
                    self.rate_window(&mut window, action);
                }
                ctx.request_repaint();
            }
        }
        if let (Some((conflict_index, value_index)), WindowBody::Form(state)) =
            (choice, &mut window.body)
        {
            state.form.choose(conflict_index, value_index);
        }
        // Copy, then paste, as the buttons and keys asked (T125). A paste is unsaved edits, as
        // typing gives; the status below is cleared when it changed the form. Only what the
        // layout shows is copied and pasted (U10b-Q4, T278).
        if let WindowBody::Form(state) = &mut window.body {
            if copy {
                self.copied_fields = Some(state.form.copy_shown(&window.file, &layout));
            }
            if paste && let Some(copied) = &self.copied_fields {
                state.form.paste_shown(copied, &layout);
                ctx.request_repaint();
            }
        }
        let form_after = match &window.body {
            WindowBody::Form(state) => Some(&state.form),
            WindowBody::Loading | WindowBody::ReadError(_) => None,
        };
        if form_after != form_before.as_ref() {
            // "Sparat." or an error no longer describes the form.
            window.status = EditorStatus::Idle;
        }
        // Load Template… and Save as Template… (U13-Q22, T301): their dialogs, then the request to
        // the template thread, whose answer `poll_template_io` takes.
        if load_template {
            self.window_template_load(&mut window);
            ctx.request_repaint();
        } else if save_template {
            self.window_template_save(&mut window, &layout);
            ctx.request_repaint();
        }
        // Escape while asking is the question's "Avbryt" (back to the window).
        if escape && asking_save && answer.is_none() {
            answer = Some(SaveAnswer::Cancel);
        }
        // The answer to the confirmation of "Apply to All Marked" (U12c-Q4, U12c-Q5, T126):
        // "Write" starts the batch, "Cancel" and Escape go back with the edits kept.
        if apply_lines.is_some() {
            if escape && apply_answer.is_none() {
                apply_answer = Some(false);
            }
            match apply_answer {
                Some(true) => {
                    if let Some(plan) = window.apply_question.take() {
                        window.errors.clear();
                        window.status = EditorStatus::Idle;
                        // Recent values once a write of the batch has succeeded (U12a-Q2, T141).
                        window.written = match &window.body {
                            WindowBody::Form(state) => state.form.written_values(),
                            WindowBody::Loading | WindowBody::ReadError(_) => Vec::new(),
                        };
                        let started = self.metadata.start_batch(
                            &window.path,
                            plan.this_image,
                            plan.others,
                            &mut self.metadata_worker,
                        );
                        if !started {
                            window.written.clear();
                        }
                        ctx.request_repaint();
                    }
                }
                Some(false) => window.apply_question = None,
                None => {}
            }
            self.metadata_window = Some(window);
            return;
        }
        // "Apply to {n} Marked": the confirmation is asked before anything is written; a field
        // error is shown under its field and named in the status line instead (U11c-Q9, T181).
        if apply && let WindowBody::Form(state) = &window.body {
            match ApplyPlan::new(&state.form, &window.path, &window.marked) {
                Ok(plan) => {
                    window.status = EditorStatus::Idle;
                    window.apply_question = Some(plan);
                }
                Err(errors) => {
                    window.status = not_saved_status(&errors, state.form.lists_with_errors());
                    window.errors = errors;
                }
            }
            ctx.request_repaint();
            self.metadata_window = Some(window);
            return;
        }
        // The answer to "Spara ändringarna?" (U12-Q4).
        if let (Some(answer), Some(leave)) = (answer, window.question) {
            window.question = None;
            let leave_now = match leave_decision(window.has_unsaved_edits(), answer, None) {
                LeaveDecision::Leave => Some(leave),
                LeaveDecision::Write => self.write_window(ctx, &mut window, leave),
                LeaveDecision::StayWithEdits | LeaveDecision::StayShowingNotices => None,
            };
            match leave_now {
                Some(leave) => self.leave_metadata_window(ctx, window, leave),
                None => self.metadata_window = Some(window),
            }
            return;
        }
        // A move, Escape or "Avbryt": with unsaved edits the question is asked first; without, the
        // move or the close is done at once. Escape and "Avbryt" do nothing while the write runs.
        let leave = if previous {
            Some(WindowLeave::Move { forward: false })
        } else if next {
            Some(WindowLeave::Move { forward: true })
        } else if (escape || cancel) && !saving && !asking {
            Some(WindowLeave::Close)
        } else {
            None
        };
        if let Some(leave) = leave {
            if window.has_unsaved_edits() {
                window.question = Some(leave);
                self.metadata_window = Some(window);
            } else {
                self.leave_metadata_window(ctx, window, leave);
            }
            return;
        }
        // "Spara och nästa" never asks: it writes the edits (when there are any) and moves on
        // success; with field errors, a failure or notices it stays as "Spara" does. OK writes and
        // closes (T107, unchanged).
        let write = if save_and_next {
            Some(WindowLeave::Move { forward: true })
        } else if ok {
            Some(WindowLeave::Close)
        } else {
            None
        };
        if let Some(then) = write
            && let Some(leave) = self.write_window(ctx, &mut window, then)
        {
            self.leave_metadata_window(ctx, window, leave);
            return;
        }
        self.metadata_window = Some(window);
    }

    /// Opens the template window, or keeps the open one (T293 point 3); with `path`, a window it
    /// newly opened then loads that file (Load's steps without the open dialog). `from_import`:
    /// opened with the import dialog's Edit… (T295) or Choose… (T297), set on a newly opened
    /// window.
    fn open_template_window(&mut self, path: Option<PathBuf>, from_import: bool) {
        let newly_opened = self.template_window.is_none();
        if newly_opened {
            // A new id each opening: the default size in the middle each time.
            self.template_opening = self.template_opening.wrapping_add(1);
        }
        let load = open_template(&mut self.template_window, path);
        if newly_opened && let Some(window) = self.template_window.as_mut() {
            window.from_import = from_import;
        }
        if let Some(path) = load {
            self.send_template_load(path);
        }
    }

    /// Edit… with an edit for this import that applies (U13-Q21, T298): opens the template window
    /// from the import dialog, or keeps the open one, as `open_template_window` does, and puts the
    /// edit's template in a newly opened window's form, its file the edit's file (the title and
    /// Save…'s suggested name). Nothing is read from the file. The load settles the form, so Close
    /// asks only after further changes; the edit stays the import's until it is dropped.
    fn open_template_window_with_edit(&mut self, edit: ImportTemplateEdit) {
        let newly_opened = self.template_window.is_none();
        if !newly_opened {
            return;
        }
        // A new id each opening: the default size in the middle each time.
        self.template_opening = self.template_opening.wrapping_add(1);
        open_template(&mut self.template_window, None);
        if let Some(window) = self.template_window.as_mut() {
            window.from_import = true;
            // The template was made by the form at Use for This Import, so every field loads.
            let _not_loaded = window.form.load(&edit.template);
            window.file = edit.file;
        }
    }

    /// Use for This Import (U13-Q21, T298): the template the form makes is kept as the open
    /// import's edit, with the import's current template file, and the window closes without the
    /// question (the changes are taken, not lost). A refusal is shown as Save… shows it and the
    /// window stays.
    fn template_use_for_import(&mut self) {
        let Some(window) = self.template_window.as_mut() else {
            return;
        };
        if !saved_sets_import_template(
            window.from_import,
            self.import_dialog.as_ref().map(ImportDialog::state),
        ) {
            return;
        }
        let template = match window.form.template() {
            Ok(template) => template,
            Err(refused) => {
                window.refused(&refused);
                return;
            }
        };
        let Some(dialog) = self.import_dialog.as_ref() else {
            return;
        };
        self.import_template_edit = Some(ImportTemplateEdit {
            file: dialog.form().template.clone(),
            template,
        });
        self.import_submit_error = None;
        self.template_window = None;
    }

    /// Sends a load of `path` to the template thread and waits for its answer; without the thread,
    /// or when it has stopped, the window says so at once.
    fn send_template_load(&mut self, path: PathBuf) {
        let Some(window) = self.template_window.as_mut() else {
            return;
        };
        window.errors.clear();
        match self.template_io.as_mut().map(|io| io.load(path.clone())) {
            Some(Ok(id)) => window.wait_for(id),
            Some(Err(_)) | None => window.load_stopped(&path),
        }
    }

    /// The metadata window's Load Template… (ADR 0017 U13-Q7, T301): the open dialog in the
    /// templates folder, no question first (the loaded fields are unsaved edits); the file chosen
    /// is sent to the template thread and the window waits for its answer, or says at once that
    /// the thread has stopped.
    fn window_template_load(&mut self, window: &mut MetadataWindow) {
        let Some(path) = template_file_dialog().pick_file() else {
            return;
        };
        match self.template_io.as_mut().map(|io| io.load(path.clone())) {
            Some(Ok(id)) => window.template_waiting = Some(id),
            Some(Err(_)) | None => {
                window.status = EditorStatus::Template(vec![error_line(template_text(
                    &TemplateText::LoadStopped {
                        file: file_name_text(&path),
                    },
                ))]);
            }
        }
    }

    /// The metadata window's Save as Template… (ADR 0017 U13-Q7, U13-Q25, T301): the template of
    /// the items `layout` shows (`window_template`), or its refusal shown in the window; then the
    /// template window's save dialog (no file name given, `.xmp` added, the question before
    /// replacing a file whose name `.xmp` was added to) and the save sent to the template thread.
    /// The form is not changed.
    fn window_template_save(&mut self, window: &mut MetadataWindow, layout: &EditorLayout) {
        let WindowBody::Form(state) = &window.body else {
            return;
        };
        let template = match window_template(&state.form, layout) {
            Ok(template) => template,
            Err(refused) => {
                window.template_refused(&refused);
                return;
            }
        };
        let Some(chosen) = template_file_dialog().save_file() else {
            return;
        };
        let path = with_xmp_extension(&chosen);
        if path != chosen
            && path.exists()
            && !template_question(
                TemplateText::ReplaceQuestion {
                    file: file_name_text(&path),
                },
                TemplateText::Replace,
            )
        {
            return;
        }
        // The errors of an earlier refusal no longer hold: the shown fields have none now.
        window.errors.clear();
        match self
            .template_io
            .as_mut()
            .map(|io| io.save(path.clone(), template))
        {
            Some(Ok(id)) => window.template_waiting = Some(id),
            Some(Err(_)) | None => {
                window.status = EditorStatus::Template(window_save_status(&path, None));
            }
        }
    }

    /// Takes the template thread's answers (T293 point 2): the answer to the import's read of its
    /// template goes to the import (T295), the answer to the right-click menu's Apply Template to
    /// its wait, acted on once the metadata window is closed (T303), the answer to the metadata
    /// window's Load Template… or Save as Template… to that window (T301), the others to the
    /// template window; an answer that
    /// arrives after the window or the import dialog was closed, or the metadata window moved to
    /// another image, is dropped. A save in a window opened from the import dialog makes the
    /// saved file the import's template. Repaints while a window or the import waits.
    fn poll_template_io(&mut self, ctx: &egui::Context) {
        let Some(io) = &self.template_io else {
            return;
        };
        let events: Vec<TemplateEvent> = std::iter::from_fn(|| io.try_recv()).collect();
        for event in events {
            if let Some(wait) = self.import_template_wait.take() {
                if let Some(answer) = wait.answer(&event) {
                    self.import_template_read(&wait.path, answer);
                    ctx.request_repaint();
                    continue;
                }
                self.import_template_wait = Some(wait);
            }
            // The read of Apply Template's file (T303), held until it is acted on below.
            let event = match (self.apply_template_wait.as_mut(), event) {
                (Some(wait), TemplateEvent::Loaded { id, result, .. })
                    if wait.answer.is_none() && id == wait.id =>
                {
                    wait.answer = Some(result);
                    ctx.request_repaint();
                    continue;
                }
                (_, event) => event,
            };
            // Taken before the window is drawn, so the draw's check for a changed form does not
            // clear the status the answer sets.
            let event = match self.metadata_window.as_mut() {
                Some(window) => match window.template_answer(event, &self.settings.editor_layout) {
                    Some(event) => event,
                    None => {
                        ctx.request_repaint();
                        continue;
                    }
                },
                None => event,
            };
            let Some(window) = self.template_window.as_mut() else {
                continue;
            };
            let Some(answered) = window.answer(event) else {
                continue;
            };
            ctx.request_repaint();
            if let Answered::Saved(path) = answered
                && saved_sets_import_template(
                    window.from_import,
                    self.import_dialog.as_ref().map(ImportDialog::state),
                )
                && let Some(dialog) = self.import_dialog.as_mut()
            {
                // Changing the template never rescans (T294). The saved file now holds the edit
                // for this import, so it is dropped, also when the file was already the chosen
                // one (U13-Q21, T298).
                dialog.edit(|form| form.template = Some(path), Instant::now());
                self.import_template_edit = None;
                self.import_submit_error = None;
            }
        }
        // Apply Template's answer is acted on once the metadata window is closed (no question over
        // the window; T303).
        if self.metadata_window.is_none()
            && self
                .apply_template_wait
                .as_ref()
                .is_some_and(|wait| wait.answer.is_some())
            && let Some(wait) = self.apply_template_wait.take()
        {
            self.apply_template_answer(wait);
            ctx.request_repaint();
        }
        if self.import_template_wait.is_some()
            || self.apply_template_wait.is_some()
            || self
                .template_window
                .as_ref()
                .is_some_and(|window| window.waiting.is_some())
            || self
                .metadata_window
                .as_ref()
                .is_some_and(|window| window.template_waiting.is_some())
        {
            ctx.request_repaint_after(WINDOW_POLL_INTERVAL);
        }
    }

    /// Load… (T293 point 7): the question when the form has changes, then the open dialog; the
    /// file chosen is sent to the template thread.
    fn template_load(&mut self) {
        let Some(window) = self.template_window.as_ref() else {
            return;
        };
        if window.form.changed()
            && !template_question(TemplateText::DiscardQuestion, TemplateText::Discard)
        {
            return;
        }
        if let Some(path) = template_file_dialog().pick_file() {
            self.send_template_load(path);
        }
    }

    /// Save… (T293 point 8): the template the form makes, or its refusal shown; then the save
    /// dialog, the question before replacing a file whose name `.xmp` was added to, and the save
    /// sent to the template thread.
    fn template_save(&mut self) {
        let Some(window) = self.template_window.as_mut() else {
            return;
        };
        let template = match window.form.template() {
            Ok(template) => template,
            Err(refused) => {
                window.refused(&refused);
                return;
            }
        };
        window.errors.clear();
        let mut dialog = template_file_dialog();
        if let Some(name) = window.file.as_deref().and_then(Path::file_name) {
            dialog = dialog.set_file_name(name.to_string_lossy());
        }
        let Some(chosen) = dialog.save_file() else {
            return;
        };
        let path = with_xmp_extension(&chosen);
        if path != chosen
            && path.exists()
            && !template_question(
                TemplateText::ReplaceQuestion {
                    file: file_name_text(&path),
                },
                TemplateText::Replace,
            )
        {
            return;
        }
        match self.template_io.as_mut().map(|io| io.save(path, template)) {
            Some(Ok(id)) => window.wait_for(id),
            Some(Err(_)) | None => window.save_stopped(),
        }
    }

    /// Close, the window's × and Escape (T293 point 9): the question when the form has changes,
    /// then the window closed and its form dropped.
    fn template_close(&mut self) {
        let Some(window) = self.template_window.as_ref() else {
            return;
        };
        if window.form.changed()
            && !template_question(TemplateText::DiscardQuestion, TemplateText::Discard)
        {
            return;
        }
        self.template_window = None;
    }

    /// The template window (ADR 0017 U13c, U13-Q13, T293): modal, resizable, opened in the middle
    /// of the program's window; the form scrolls in one or two columns above the status lines and
    /// the buttons Clear Form, Load…, Save…, Use for This Import (from an import dialog, T298) and
    /// Close. While a load or save is waited for, the form and the buttons are greyed and Escape
    /// and × do nothing.
    fn draw_template_window(&mut self, ctx: &egui::Context) {
        let Some(mut window) = self.template_window.take() else {
            return;
        };
        if std::mem::take(&mut window.value_list_escape) {
            window.value_list = None;
        }
        let escape = std::mem::take(&mut window.escape);
        let waiting = window.waiting.is_some();
        let sections = template_rows(&self.settings.editor_layout);
        let mut clear = false;
        let mut load = false;
        let mut save = false;
        let mut use_for_import = false;
        let mut close = false;
        let mut open = true;
        // Use for This Import (U13-Q21, T298): only in a window opened from an import dialog that
        // is editing or previewing.
        let use_for_import_shown = saved_sets_import_template(
            window.from_import,
            self.import_dialog.as_ref().map(ImportDialog::state),
        );

        // Modal: a backdrop under the window in the same order, so neither the program nor an
        // import dialog (a window at `Order::Middle`) behind it takes a click.
        let screen = ctx.content_rect();
        let backdrop_id = egui::Id::unique("template-window-backdrop");
        egui::Area::new(backdrop_id)
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let response = ui.allocate_response(screen.size(), egui::Sense::click_and_drag());
                ui.painter().rect_filled(response.rect, 0.0, BACKDROP);
            });
        let window_id = egui::Id::unique(("template-window", self.template_opening));
        // The window stays directly above its backdrop, also after a click on the backdrop.
        ctx.set_sublayer(
            egui::LayerId::new(egui::Order::Foreground, backdrop_id),
            egui::LayerId::new(egui::Order::Foreground, window_id),
        );
        let size = template_window_size(screen.size());
        let title = window.title();
        let mut value_ui = ValueUi {
            values: &self.field_values,
            list: &mut window.value_list,
            actions: Vec::new(),
        };
        egui::Window::new(title)
            .id(window_id)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(true)
            .open(&mut open)
            .min_size(TEMPLATE_WINDOW_MIN.min(size))
            .default_size(size)
            .default_pos(screen.center() - size / 2.0)
            .show(ctx, |ui| {
                let error_color = ui.visuals().error_fg_color;
                egui::Panel::bottom("template-window-buttons")
                    .resizable(false)
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        ui.add_space(WINDOW_BUTTON_SPACING);
                        for line in &window.status {
                            let text = if line.error {
                                egui::RichText::new(&line.text).color(error_color)
                            } else {
                                egui::RichText::new(&line.text)
                            };
                            ui.add(egui::Label::new(text).wrap());
                        }
                        ui.add_enabled_ui(!waiting, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                clear =
                                    ui.button(template_text(&TemplateText::ClearForm)).clicked();
                                load = ui.button(template_text(&TemplateText::Load)).clicked();
                                save = ui.button(template_text(&TemplateText::Save)).clicked();
                                if use_for_import_shown {
                                    use_for_import = ui
                                        .button(template_text(&TemplateText::UseForImport))
                                        .clicked();
                                }
                                close = ui.button(template_text(&TemplateText::Close)).clicked();
                            });
                        });
                        ui.add_space(WINDOW_BUTTON_SPACING);
                    });
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("template-window-scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.add_enabled_ui(!waiting, |ui| {
                                    draw_template_sections(
                                        ui,
                                        &sections,
                                        &mut window.form,
                                        &window.errors,
                                        &mut window.section_heights,
                                        &mut value_ui,
                                    );
                                });
                            });
                    });
            });
        window.form.notice_typing();

        // "Add to My Values" and "×" (U12a-Q3, T141), saved at once as in the metadata window. A
        // save of a template adds nothing to the recent values.
        let ValueUi { actions, .. } = value_ui;
        let mut values_changed = false;
        for action in actions {
            values_changed |= match action {
                ValueAction::AddOwn(field, values) => self.field_values.add_own(field, &values),
                ValueAction::RemoveOwn(field, value) => self.field_values.remove_own(field, &value),
            };
        }
        if values_changed {
            self.save_field_values();
        }

        let closing = (escape || close || !open) && !waiting;
        self.template_window = Some(window);
        if waiting {
            return;
        }
        if clear && let Some(window) = self.template_window.as_mut() {
            window.clear_form();
        } else if load {
            self.template_load();
        } else if save {
            self.template_save();
        } else if use_for_import {
            self.template_use_for_import();
        } else if closing {
            self.template_close();
        } else {
            return;
        }
        ctx.request_repaint();
    }

    /// Draws the modal filter window (S4-Q1, S4-Q3) over a backdrop: its rows, Add Condition,
    /// Clear, OK (only while every row is complete) and Cancel. Escape, the close button and a
    /// change of the active tab are Cancel.
    fn draw_filter_window(&mut self, ctx: &egui::Context) {
        let Some(mut window) = self.filter_window.take() else {
            return;
        };
        if !filter_window_tab_matches(&window, &self.tabs) || window.escape {
            self.close_filter_window(ctx);
            return;
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let list_groups = window.draft.list_groups();
        let screen = ctx.content_rect();
        let backdrop_id = egui::Id::unique("filter-window-backdrop");
        let window_id = egui::Id::unique("filter-window");
        let backdrop_layer = egui::LayerId::new(egui::Order::Foreground, backdrop_id);
        ctx.memory_mut(|memory| memory.set_modal_layer(backdrop_layer));
        egui::Area::new(backdrop_id)
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let response = ui.allocate_response(screen.size(), egui::Sense::click_and_drag());
                ui.painter().rect_filled(response.rect, 0.0, BACKDROP);
            });
        ctx.set_sublayer(
            backdrop_layer,
            egui::LayerId::new(egui::Order::Foreground, window_id),
        );
        let width = screen.width().min(760.0);
        let mut open = true;
        let mut cancel = false;
        let mut apply = None;
        egui::Window::new(filter_text(FilterText::Title))
            .id(window_id)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .default_width(width)
            .default_pos(screen.center_top() + egui::vec2(-width / 2.0, 48.0))
            .open(&mut open)
            .show(ctx, |ui| {
                let mut remove = None;
                egui::ScrollArea::vertical()
                    .max_height(screen.height() * 0.65)
                    .show(ui, |ui| {
                        if window.draft.rows().is_empty() {
                            ui.label(filter_text(FilterText::NoConditions));
                        }
                        for (index, row) in window.draft.rows_mut().iter_mut().enumerate() {
                            ui.push_id(index, |ui| {
                                if draw_filter_row(ui, row, tab) {
                                    remove = Some(index);
                                }
                            });
                        }
                    });
                if let Some(index) = remove {
                    window.draft.remove(index);
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button(filter_text(FilterText::AddCondition)).clicked() {
                        window.draft.add();
                    }
                    if ui.button(filter_text(FilterText::Clear)).clicked() {
                        window.draft.clear();
                    }
                    let rows = window.draft.result();
                    if ui
                        .add_enabled(rows.is_ok(), egui::Button::new(filter_text(FilterText::Ok)))
                        .clicked()
                    {
                        apply = rows.ok();
                    }
                    cancel = ui.button(filter_text(FilterText::Cancel)).clicked();
                });
            });
        if cancel || !open {
            self.close_filter_window(ctx);
        } else if let Some(rows) = apply {
            if filter_window_tab_matches(&window, &self.tabs) {
                self.set_rows(rows);
            }
            self.close_filter_window(ctx);
        } else {
            if window.draft.list_groups() != list_groups {
                ctx.request_repaint();
            }
            self.filter_window = Some(window);
        }
    }

    /// Closes the filter window, dropping its draft, with its lists and focus.
    fn close_filter_window(&mut self, ctx: &egui::Context) {
        self.filter_window = None;
        egui::Popup::close_all(ctx);
        if let Some(id) = ctx.memory(|memory| memory.focused()) {
            ctx.memory_mut(|memory| memory.surrender_focus(id));
        }
        ctx.request_repaint();
    }

    /// Whether a dialog holds the program: the metadata window (modal, D16), the template window
    /// (modal, T293), the filter and capture-time windows, the settings window, a shown import
    /// dialog, the question of "Open in {name}" above 100 images (T202), or the confirmation of a
    /// delete (T189), the last two also while they wait for another dialog to close.
    fn dialog_open(&self) -> bool {
        self.other_dialog_open() || matches!(self.delete, DeleteStep::Confirming(_))
    }

    /// Whether a dialog other than the confirmation of a delete is open: the metadata window, the
    /// template window (T293), the filter and capture-time windows, the settings window, a shown import
    /// dialog, the question of "Open in {name}" (its step `Confirming`, T202), or the summary of
    /// a capture-time batch (T389) unless it waits for a confirmation already drawn. The
    /// confirmation waits while one is (T189); the two never wait for each other.
    fn other_dialog_open(&self) -> bool {
        (self.capture_summary.is_some() && !self.capture_summary_waits())
            || self.metadata_window.is_some()
            || self.template_window.is_some()
            || self.filter_window.is_some()
            || self.capture_window.is_some()
            || self.settings_window.is_some()
            || (self.import_dialog.is_some() && !self.import_hidden)
            || matches!(self.open, OpenStep::Confirming(_))
    }

    /// Whether the question of "Open in {name}" is shown this frame (ADR 0019 §2.5, T202): the
    /// step is `Confirming` and neither the metadata window, the template window (T293), the
    /// filter or capture-time window, the settings window nor a shown import dialog is open. Written out
    /// on its own: `other_dialog_open` is true while the
    /// question itself is `Confirming`. Unlike the delete's, it does not depend on the active tab
    /// (the request holds its own paths).
    fn open_window_shown(&self) -> bool {
        matches!(self.open, OpenStep::Confirming(_))
            && self.metadata_window.is_none()
            && self.template_window.is_none()
            && self.filter_window.is_none()
            && self.capture_window.is_none()
            && self.settings_window.is_none()
            && !(self.import_dialog.is_some() && !self.import_hidden)
    }

    /// Whether the confirmation of a delete is shown this frame: the step is `Confirming`, no
    /// other dialog is open, and the active tab is still of the delete's folder (T189 point 5).
    fn delete_window_shown(&self) -> bool {
        matches!(self.delete, DeleteStep::Confirming(_))
            && !self.other_dialog_open()
            && self.delete_tab_active()
    }

    /// Whether the active tab is of the folder the delete was asked for in (`same_folder`); the
    /// confirmation never asks about a tab that is not shown (T189 point 5).
    fn delete_tab_active(&self) -> bool {
        match (
            self.tabs.active().and_then(|tab| tab.folder.as_deref()),
            self.delete_folder.as_deref(),
        ) {
            (Some(open), Some(folder)) => same_folder(open, folder),
            _ => false,
        }
    }

    /// Keeps the window's state for `settings.txt` (ADR 0017 §2.5, T109): full screen, maximized,
    /// and the last normal position and size. Nothing is taken while the window is minimized.
    fn remember_window(&mut self, ctx: &egui::Context) {
        let (outer, inner, maximized, fullscreen, scale, minimized) = ctx.input(|input| {
            let viewport = input.viewport();
            (
                viewport.outer_rect,
                viewport.inner_rect,
                viewport.maximized,
                viewport.fullscreen,
                viewport.native_pixels_per_point,
                viewport.minimized,
            )
        });
        if minimized == Some(true) {
            return;
        }
        // The preview's full screen is not the window's state (T111): nothing is taken while the
        // preview is shown, nor after it closed until the system reports the window as it was.
        if self.window_before.is_some() {
            return;
        }
        if let Some((expected, frames)) = self.window_settling {
            if fullscreen != Some(expected) && frames > 0 {
                self.window_settling = Some((expected, frames - 1));
                return;
            }
            self.window_settling = None;
        }
        let shell = &mut self.settings.shell;
        if let Some(fullscreen) = fullscreen {
            shell.fullscreen = fullscreen;
        }
        if shell.fullscreen {
            return;
        }
        if let Some(maximized) = maximized {
            shell.window_maximized = maximized;
        }
        if shell.window_maximized {
            return;
        }
        if let (Some(outer), Some(inner), Some(scale)) = (outer, inner, scale) {
            shell.window = Some(WindowRect {
                x: outer.min.x.round() as i32,
                y: outer.min.y.round() as i32,
                width: inner.width().round().max(0.0) as u32,
                height: inner.height().round().max(0.0) as u32,
                scale,
            });
        }
    }

    /// Ctrl+O, F11 and the hide key (ADR 0017 §2.4, T109), and their menu items.
    fn shell_action(&mut self, ctx: &egui::Context, action: ShellAction) {
        match action {
            ShellAction::OpenFolder => self.open_folder_dialog(),
            ShellAction::ToggleFullscreen => {
                let now = ctx
                    .input(|input| input.viewport().fullscreen)
                    .unwrap_or(self.settings.shell.fullscreen);
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!now));
            }
            ShellAction::ToggleColumns => {
                self.settings.shell.columns_hidden = !self.settings.shell.columns_hidden;
            }
        }
    }

    /// Does what a key of the key map does (ADR 0017 §2.4, U8, T280), as the key it replaces did
    /// before the map; the caller has made sure no text field has the keyboard. Kept as before: in
    /// the preview Open Folder, Import, Close Tab and Full Screen do nothing (U3-Q1); a dialog
    /// that holds the program blocks the preview's own keys, the moves, Delete, Reload Folder,
    /// Open in and the inspector; Reload Folder, Open in and the rotations act once while held,
    /// and Reload Folder not when the library took its key this frame (U4-Q1).
    fn key_map_action(
        &mut self,
        ctx: &egui::Context,
        action: KeyAction,
        in_preview: bool,
        repeat: bool,
        anchor: Option<[f64; 2]>,
    ) -> KeyDone {
        use KeyAction as A;
        let mut done = KeyDone::default();
        if let Some(rating) = action.rating_key() {
            let (scroll, moves) = self.rate(rating);
            done.scroll_to = scroll;
            self.queue_moves(MoveKind::Reject, moves);
            return done;
        }
        if in_preview
            && !self.dialog_open()
            && let Some(command) = action.command()
        {
            self.exposure.pick_event(PickEvent::Command(command));
        }
        match action {
            A::OpenFolder | A::Import | A::CloseTab | A::FullScreen if in_preview => {}
            A::OpenFolder => self.shell_action(ctx, ShellAction::OpenFolder),
            A::FullScreen => self.shell_action(ctx, ShellAction::ToggleFullscreen),
            A::Import => {
                self.open_import();
                done.import_opened = true;
            }
            A::CloseTab => self.tab_action(TabAction::Close),
            A::HideColumns if !in_preview => self.shell_action(ctx, ShellAction::ToggleColumns),
            A::Inspector if !in_preview => {
                if !self.dialog_open() {
                    self.act(Action::ToggleInfo, None);
                    ctx.request_repaint();
                }
            }
            // The preview's own keys (U3-Q2, U3-Q3, U6, U7b, U7d).
            A::HideColumns
            | A::Inspector
            | A::MarkedOnly
            | A::ClippedHighlights
            | A::DeepShadows
            | A::FocusMarking
            | A::FocusPoint
            | A::FineDetails
            | A::Sharpening
            | A::Shadows
            | A::ExposureBrighter
            | A::ExposureDarker
            | A::ResetExposure
            | A::AutoExposure
            | A::CameraBrightness
            | A::NextChannel
            | A::PreviousChannel
            | A::AutoWhiteBalance
            | A::PickGray
            | A::ResetAdjustments
            | A::Compare
            | A::HoldImage
            | A::SwapImages
            | A::AboveBelow
            | A::LockZoom
            | A::ShowExport => {
                if !self.dialog_open() {
                    match action {
                        A::HideColumns => toggle_preview_hidden(&mut self.settings.shell),
                        A::Inspector => toggle_preview_column(&mut self.settings.shell),
                        A::MarkedOnly => self.toggle_only_marked(),
                        A::ClippedHighlights => self.toggle_clip_highlights(),
                        A::DeepShadows => self.toggle_clip_shadows(),
                        A::FocusMarking => self.toggle_focus_marking(),
                        A::FocusPoint => self.toggle_focus_point(),
                        A::FineDetails => self.toggle_fine_details(),
                        A::Sharpening => self.toggle_sharpening(),
                        A::Shadows => self.exposure.toggle_shadows(repeat),
                        A::ExposureBrighter => self.step_exposure(1),
                        A::ExposureDarker => self.step_exposure(-1),
                        A::ResetExposure => self.reset_exposure_steps(),
                        A::AutoExposure => self.exposure.toggle_mode(ExposureMode::Auto, repeat),
                        A::CameraBrightness => {
                            self.exposure.toggle_mode(ExposureMode::Camera, repeat)
                        }
                        A::NextChannel => self.exposure.step_channel(true, repeat),
                        A::PreviousChannel => self.exposure.step_channel(false, repeat),
                        A::AutoWhiteBalance => self
                            .exposure
                            .toggle_auto_white_balance(repeat, &self.last_white_balance.mode),
                        A::PickGray => self
                            .exposure
                            .toggle_pick(repeat, self.last_white_balance.can_pick),
                        A::ResetAdjustments => self.reset_adjustments(),
                        A::Compare => self.toggle_compare(),
                        A::HoldImage => self.hold_current_image(),
                        A::SwapImages => self.swap_images(),
                        A::AboveBelow => self.toggle_compare_layout(),
                        A::LockZoom => self.toggle_compare_lock(),
                        A::ShowExport => self.toggle_show_export(),
                        _ => {}
                    }
                    ctx.request_repaint();
                }
            }
            // P goes through its command (nothing while the setting is off); Ctrl+Z with nothing
            // to undo says so (U9-Q6, U9-Q8, T174); Delete through its command (B4, T189).
            A::MovePicked | A::UndoMove | A::Delete => {
                if !self.dialog_open() {
                    match action {
                        A::MovePicked => self.run_command(ctx, Command::MovePicked),
                        A::UndoMove => self.undo_move(),
                        _ => self.run_command(ctx, Command::DeleteToRecycleBin),
                    }
                    ctx.request_repaint();
                }
            }
            A::ReloadFolder => {
                if !repeat && !self.dialog_open() && !self.library_took_f5 {
                    self.run_command(ctx, Command::ReloadFolder);
                    ctx.request_repaint();
                }
            }
            // The first program of the list, or the Settings window while the list is empty
            // (ADR 0019 §2.2, T202).
            A::OpenIn => {
                if !repeat && !self.dialog_open() {
                    let command = if self.settings.external_programs.is_empty() {
                        Command::OpenInAnother
                    } else {
                        Command::OpenIn(0)
                    };
                    self.run_command(ctx, command);
                    ctx.request_repaint();
                }
            }
            // The images a rating key acts on (ADR 0024 §2.1, O-Q1, T237).
            A::RotateLeft | A::RotateRight => {
                if !repeat {
                    self.rotate(ctx, action == A::RotateRight);
                }
            }
            A::Metadata => {
                self.act(Action::OpenMetadata, anchor);
                ctx.request_repaint();
            }
            A::Search => done.scroll_to = self.focus_search(ctx),
            A::FilterWindow => done.scroll_to = self.open_filter_window(ctx),
            A::SelectAll => select_all(self.tabs.active_mut()),
            A::Preview => {
                if in_preview {
                    done.scroll_to = Some(self.switch_mode(ViewMode::Grid));
                } else if self
                    .tabs
                    .active()
                    .is_some_and(|tab| tab.mode == ViewMode::Grid)
                {
                    self.switch_mode(ViewMode::Loupe);
                }
            }
            A::Fit => self.act(Action::Fit, anchor),
            A::ZoomToggle => self.act(Action::ToggleZoom, anchor),
            A::ZoomIn => self.act(Action::ZoomStep(1), anchor),
            A::ZoomOut => self.act(Action::ZoomStep(-1), anchor),
            A::ZoomAtPointer => self.act(Action::ToggleAnchor, anchor),
            A::RawJpeg => self.act(Action::ToggleMode, anchor),
            // Done above through `rating_key`.
            A::Stars0
            | A::Stars1
            | A::Stars2
            | A::Stars3
            | A::Stars4
            | A::Stars5
            | A::LabelRed
            | A::LabelYellow
            | A::LabelGreen
            | A::LabelBlue
            | A::LabelPurple
            | A::ClearLabel
            | A::Reject => {}
        }
        done
    }

    /// "Öppna mapp" (Ctrl+O, ADR 0017 §2.1, T109): the folder dialog, starting in the active
    /// tab's folder; the chosen folder opens as a dropped folder does (GR12, GR13). Not while a
    /// dialog holds the program.
    fn open_folder_dialog(&mut self) {
        if self.dialog_open() {
            return;
        }
        let start = self.tabs.active().and_then(|tab| tab.folder.clone());
        if let Some(folder) = pick_folder(
            shell_text(ShellText::OpenFolderTitle),
            NO_FOLDER_TEXT,
            start.as_ref(),
        ) {
            self.open(&folder, true);
        }
    }

    /// Visa ▸ Tema (ADR 0017 §2.5, T109): applied at once and saved.
    fn set_theme(&mut self, ctx: &egui::Context, theme: Theme) {
        self.settings.shell.theme = theme;
        ctx.set_theme(egui_theme(theme));
        if let Some(path) = &self.settings_path
            && let Err(error) =
                save_settings_with_library(path, &self.settings, &self.library.saved())
        {
            eprintln!("rawstride: the theme could not be saved: {error}");
        }
    }

    /// Visa ▸ Vänster kolumn, and Visa ▸ Inspektör and `I` for the right column (T110): opens or
    /// collapses the column; a hidden pair is shown again with that column open.
    fn toggle_column(&mut self, left: bool) {
        let shell = &mut self.settings.shell;
        let column = if left {
            &mut shell.left_column
        } else {
            &mut shell.right_column
        };
        if shell.columns_hidden {
            shell.columns_hidden = false;
            *column = ColumnState::Open;
        } else {
            *column = column.toggled();
        }
    }

    /// Follows the inspector's image every frame, also while the inspector is collapsed, so the
    /// Exif summary and the metadata cache know how long the image has been the current one
    /// (ADR 0017 §2.1, T110). Each section asks for its read only while the right column and the
    /// section are open (in the preview: the preview's column and its Info, T111); the metadata
    /// waits while the metadata window is open. Called after the frame's keys, so an image changed
    /// by a key is followed in the same frame.
    fn follow_inspector(&mut self, ctx: &egui::Context) {
        let cwd = std::env::current_dir().ok();
        let image = inspector_subject(self.tabs.active(), cwd.as_deref());
        let shell = self.settings.shell.clone();
        let column_open = !shell.columns_hidden && shell.right_column == ColumnState::Open;
        // In the preview its own column's Info is read with the same rules, and there is no
        // metadata section (T111).
        let in_preview = self.in_preview();
        let info_shown = if in_preview {
            preview_info_shown(&shell)
        } else {
            column_open && shell.inspector_info == ColumnState::Open
        };
        let now = Instant::now();
        let exif_wait = self
            .exif
            .request(image.as_deref(), info_shown, now, &mut self.exif_reader);
        if self.exif.set_xmp_taken(
            image
                .as_deref()
                .and_then(|path| self.metadata.xmp_capture_time(path)),
        ) {
            ctx.request_repaint();
        }
        let metadata_wait = self.metadata.inspector_request(
            image.as_deref(),
            !in_preview && column_open && shell.inspector_metadata == ColumnState::Open,
            self.metadata_window.is_some(),
            now,
            &mut self.metadata_worker,
        );
        // The Histogram section reads with the same rules, in the tab's display mode (T144).
        let histogram_wait = self.histograms.request(
            image.as_deref(),
            self.display_mode,
            !in_preview && column_open && shell.inspector_histogram == ColumnState::Open,
            now,
            &mut self.histogram_reader,
        );
        let camera_data_shown = if in_preview {
            preview_parts(&shell).column == Some(ColumnState::Open)
                && shell.preview_camera_data == ColumnState::Open
        } else {
            column_open && shell.inspector_camera_data == ColumnState::Open
        };
        let camera_image = image.as_deref().filter(|_| camera_data_shown);
        let camera_wait = self
            .metadata
            .camera_data_request(camera_image.as_slice(), &mut self.metadata_worker);
        if let Some(wait) = exif_wait
            .into_iter()
            .chain(metadata_wait)
            .chain(histogram_wait)
            .chain(camera_wait)
            .min()
        {
            ctx.request_repaint_after(wait);
        }
    }

    /// What the Histogram section shows for `image` (ADR 0017 §2.6, U7-Q7, T142): the statistics
    /// the view core gave in the last rendered preview frame, when that frame showed this image;
    /// "Reading …" until then.
    fn histogram_for(&self, image: Option<&Path>) -> HistogramPanel {
        let statistics = match (&self.last_statistics, image) {
            (Some((path, statistics)), Some(image)) if path == image => statistics.as_ref(),
            _ => None,
        };
        histogram_panel(statistics, self.settings.shell.histogram_scale)
    }

    /// Whether the active tab shows the preview (ADR 0017 §2.2, T111).
    fn in_preview(&self) -> bool {
        self.tabs
            .active()
            .is_some_and(|tab| tab.mode == ViewMode::Loupe)
    }

    /// The window follows the preview (U3-Q1, U3-Q6, T111): when the preview opens, the window's
    /// state is kept and the window goes full screen; when it closes, the window returns to that
    /// state (full screen if F11 had made it so, else maximized or its position and size).
    /// `switch_mode` opens and closes the preview; this follows it at the end of the frame, also
    /// when a file path opened the preview.
    fn sync_preview_window(&mut self) {
        match (self.in_preview(), self.window_before) {
            (true, None) => {
                self.window_before = Some(WindowBefore::of(&self.settings.shell));
                self.window_settling = None;
                self.viewport_commands
                    .push(egui::ViewportCommand::Fullscreen(true));
            }
            (false, Some(before)) => {
                self.window_before = None;
                self.window_settling = Some((before.fullscreen, WINDOW_SETTLE_FRAMES));
                match before.restore() {
                    Restore::StayFullscreen => {}
                    Restore::Maximized => {
                        self.viewport_commands
                            .push(egui::ViewportCommand::Fullscreen(false));
                        self.viewport_commands
                            .push(egui::ViewportCommand::Maximized(true));
                    }
                    Restore::Placed(window) => {
                        self.viewport_commands
                            .push(egui::ViewportCommand::Fullscreen(false));
                        self.viewport_commands
                            .push(egui::ViewportCommand::OuterPosition(egui::pos2(
                                window.x as f32,
                                window.y as f32,
                            )));
                        self.viewport_commands
                            .push(egui::ViewportCommand::InnerSize(egui::vec2(
                                window.width as f32,
                                window.height as f32,
                            )));
                    }
                    Restore::Normal => {
                        self.viewport_commands
                            .push(egui::ViewportCommand::Fullscreen(false));
                    }
                }
            }
            _ => {}
        }
    }

    /// `S` and the filmstrip's toggle: "only the marked" on ↔ off (U3-Q3, T111).
    fn toggle_only_marked(&mut self) {
        let shell = &mut self.settings.shell;
        shell.filmstrip_marked = !shell.filmstrip_marked;
    }

    /// `J`, View ▸ Show Clipped Highlights and the Clipping section's check box: the overlay
    /// that marks the clipped highlights on the image, on ↔ off (ADR 0017 §2.6, U7b-Q5, T148).
    fn toggle_clip_highlights(&mut self) {
        let shell = &mut self.settings.shell;
        shell.clip_highlights = !shell.clip_highlights;
    }

    /// `Shift+J`, View ▸ Show Deep Shadows and the Clipping section's check box: the overlay
    /// that marks the deepest shadows on the image, on ↔ off (U7b-Q5, T148).
    fn toggle_clip_shadows(&mut self) {
        let shell = &mut self.settings.shell;
        shell.clip_shadows = !shell.clip_shadows;
    }

    /// `E` and View ▸ Show Focus Marking: the edges of high local contrast marked in green on the
    /// image, on ↔ off (ADR 0017 §2.6, U9-Q1, T168).
    fn toggle_focus_marking(&mut self) {
        let shell = &mut self.settings.shell;
        shell.focus_marking = !shell.focus_marking;
    }

    /// `Shift+E` and View ▸ Show Focus Point: the camera's focus point drawn on the image,
    /// on ↔ off (ADR 0027 §3.9, W9-Q8, T367). Kept between sessions; it can be on together with the
    /// focus marking.
    fn toggle_focus_point(&mut self) {
        let shell = &mut self.settings.shell;
        shell.focus_point = !shell.focus_point;
    }

    /// `D` and View ▸ Show Fine Details: below 50 %, the RAW view made from the full-resolution
    /// rendering, on ↔ off (ADR 0027 §3.1, W2-Q4, T314). Not a setting: it lasts for the session.
    fn toggle_fine_details(&mut self) {
        self.fine_details = !self.fine_details;
    }

    /// `U` and View ▸ Show Sharpening: the view sharpened with the values of the page Preview,
    /// on ↔ off (ADR 0027 §3.3, W3-Q5, T318). Not a setting: it lasts for the session.
    fn toggle_sharpening(&mut self) {
        self.sharpening = !self.sharpening;
    }

    /// `Backspace` and View ▸ Reset Adjustments: turn off the preview's adjustments and return
    /// the channel view to Color and white balance to As Shot (ADR 0027 A-Q3, W3-Q8, W4-Q5,
    /// W6-Q6). It changes no setting.
    fn reset_adjustments(&mut self) {
        self.fine_details = false;
        self.sharpening = false;
        self.exposure.reset([&self.core, &self.second_core]);
    }

    /// Whether any adjustment of the preview is on, which Reset Adjustments turns off (W3-Q8).
    fn any_adjustment_on(&self) -> bool {
        self.fine_details
            || self.sharpening
            || self.exposure.exposure_mode != ExposureMode::Off
            || self.exposure.shadows
            || self.exposure.channel_on()
            || wb_on(&self.last_white_balance)
            || self.last_exposure_steps != 0
    }

    /// Apply a manual step to both sides if the current side accepts it (W5-Q3).
    fn step_exposure(&self, delta: i32) {
        if self.core.step_exposure(delta) && self.compare.is_some() {
            self.second_core.step_exposure(delta);
        }
    }

    fn reset_exposure_steps(&self) {
        self.core.reset_exposure_steps();
        self.second_core.reset_exposure_steps();
    }

    /// View ▸ Buttons on Thumbnails: the four buttons on a thumbnail in the contact sheet, on ↔
    /// off (ADR 0017 §2.8, U15-Q7, T245). The settings file is written when the program closes.
    fn toggle_thumbnail_buttons(&mut self) {
        let shell = &mut self.settings.shell;
        shell.thumbnail_buttons = !shell.thumbnail_buttons;
    }

    /// View ▸ Edit Marks on Thumbnails (ADR 0029 P-Q25, T415).
    fn toggle_edit_marks(&mut self) {
        let shell = &mut self.settings.shell;
        shell.edit_marks = !shell.edit_marks;
    }

    fn toggle_exports_as_images(&mut self) {
        let shell = &mut self.settings.shell;
        shell.exports_as_images = !shell.exports_as_images;
        self.exports_stale = true;
    }

    fn toggle_show_export(&mut self) {
        self.show_export = !self.show_export;
        self.loupe_follows_visible();
        self.refresh_held_export();
    }

    /// Tells the view cores whether a clipping map is wanted (U7b-Q8, T148): the first exactly
    /// when the preview is shown and at least one overlay is on, the second when the compare is
    /// open as well (U6-Q9: the marks on both sides, T153). Called every frame.
    fn wish_clipping_map(&self) {
        let shell = &self.settings.shell;
        let wanted = self.in_preview() && (shell.clip_highlights || shell.clip_shadows);
        self.core.set_clipping_wanted(wanted);
        self.second_core
            .set_clipping_wanted(wanted && self.compare.is_some());
    }

    /// Tells the view cores whether a focus map is wanted (U9a, T168): the first exactly when the
    /// preview is shown and the focus marking is on, the second when the compare is open as well
    /// (U9-Q4: the marks on both sides). Called every frame.
    fn wish_focus_map(&self) {
        let wanted = self.in_preview() && self.settings.shell.focus_marking;
        self.core.set_focus_wanted(wanted);
        self.second_core
            .set_focus_wanted(wanted && self.compare.is_some());
    }

    /// Tells the view cores whether fine details applies (ADR 0027 W2, T314): the first exactly
    /// when the preview is shown and fine details is on, the second when the compare is open as
    /// well. Called every frame.
    fn wish_fine_details(&self) {
        let wanted = self.in_preview() && self.fine_details;
        self.core.set_fine_details(wanted);
        self.second_core
            .set_fine_details(wanted && self.compare.is_some());
    }

    /// Tells the view cores the sharpening (ADR 0027 W3-Q5, T318): the first gets the saved
    /// values exactly when the preview is shown and sharpening is on, the second when the compare
    /// is open as well; otherwise `None`. Called every frame, so values saved on the page Preview
    /// apply at once.
    fn wish_sharpening(&self) {
        let wanted =
            (self.in_preview() && self.sharpening).then_some(self.settings.shell.sharpening);
        self.core.set_sharpening(wanted);
        self.second_core
            .set_sharpening(wanted.filter(|_| self.compare.is_some()));
    }

    /// Update the visible cores' adjustment requests and clear manual steps on preview exit.
    fn wish_exposure(&mut self) {
        let in_preview = self.in_preview();
        self.exposure.wish(
            in_preview,
            self.compare.is_some(),
            self.settings.shell.shadows_amount,
            [&self.core, &self.second_core],
            [
                &self.last_white_balance.mode,
                self.compare
                    .as_ref()
                    .map_or(&WbMode::Shot, |open| &open.last_white_balance_mode),
            ],
        );
    }

    /// The indexes the compare would open with, `(held, current)` (U6-Q4, T151's
    /// `open_indexes` on the stepped list); `None` outside the preview, with fewer than two
    /// images in the stepped list, or when the current image is not in it.
    fn compare_open_indexes(&self) -> Option<(usize, usize)> {
        let only_marked = self.settings.shell.filmstrip_marked;
        let tab = self
            .tabs
            .active()
            .filter(|tab| tab.mode == ViewMode::Loupe)?;
        open_indexes(&tab.preview_list(only_marked), tab.current)
    }

    /// `C` and View ▸ Compare: opens the compare, or closes it (U6-Q4, U6-Q11, T153).
    fn toggle_compare(&mut self) {
        if self.compare.is_some() {
            self.close_compare();
        } else {
            self.open_compare();
        }
    }

    /// Opens the compare (U6-Q4): first the current image moves to the next of the stepped list
    /// (the previous at the end) as a filmstrip click moves it; then, only if that step happened,
    /// the image it left is held and given to the second view core. When the step did not happen
    /// (the refilter before it dropped the target), the compare stays closed (U6-Q11, T165).
    /// Nothing with fewer than two images in the stepped list.
    fn open_compare(&mut self) {
        let Some((held, current)) = self.compare_open_indexes() else {
            return;
        };
        let Some((held, folder)) = self
            .tabs
            .active()
            .and_then(|tab| Some((tab.files.get(held)?.clone(), tab.folder.clone())))
        else {
            return;
        };
        self.loupe_move(LoupeMove::To(current));
        if self.tabs.active().is_none_or(|tab| tab.current != current) {
            return;
        }
        self.compare = Some(CompareOpen {
            compare: Compare::new(held.clone()),
            tab: self.tabs.active_index(),
            folder,
            view_pending: true,
            mode_sent: None,
            view_sent: None,
            held_size_known: false,
            held_shown_path: None,
            held_shown_modified: None,
            last_held_path: None,
            last_white_balance_mode: WbMode::Shot,
        });
        self.hold_in_second_core(&held);
        self.reset_exposure_steps();
    }

    /// Closes the compare (U6-Q11): the current image stays in the preview, the second view core
    /// gets an empty list and its clipping marks are released (as the contact sheet does). Its
    /// dropped textures are taken back at the next sync of `second_textures`.
    fn close_compare(&mut self) {
        if self.compare.take().is_none() {
            return;
        }
        self.second_core.set_files(Vec::new(), 0);
        self.second_core.set_clipping_wanted(false);
        self.second_clip_overlay.release();
        self.second_core.set_focus_wanted(false);
        self.second_focus_overlay.release();
    }

    /// Closes the compare by itself (U6-Q11), checked every frame: when the preview is no longer
    /// shown, when the active tab's index or folder differs from those it was opened in, or when
    /// the held image is no longer among the tab's files or becomes a hidden export.
    fn follow_compare(&mut self) {
        let Some(open) = &self.compare else {
            return;
        };
        let valid = self.tabs.active_index() == open.tab
            && self.tabs.active().is_some_and(|tab| {
                tab.mode == ViewMode::Loupe
                    && tab.folder == open.folder
                    && open.compare.still_valid(&tab.files)
                    && !tab.exports_hidden.contains(open.compare.held())
            });
        if !valid {
            self.close_compare();
        }
    }

    /// Gives the second view core the held image, `held` as the tab names it: the path is
    /// resolved as the first core's are (`resolve_paths`). A changed path or rewritten export
    /// needs the locked view again once its size is known.
    fn hold_in_second_core(&mut self, held: &Path) {
        let cwd = std::env::current_dir().ok();
        let original = metadata_key(held, cwd.as_deref());
        let (path, modified) = self
            .shown_export(&original)
            .map_or((original, None), |(path, _, _, modified)| (path, modified));
        let Some(open) = &mut self.compare else {
            return;
        };
        if open.held_shown_path.as_ref() != Some(&path) {
            open.held_size_known = false;
            open.held_shown_path = Some(path.clone());
            open.held_shown_modified = modified;
            self.second_core.set_files(vec![path], 0);
        } else if open.held_shown_modified != modified {
            open.held_size_known = false;
            open.held_shown_modified = modified;
            self.second_core
                .set_files_reloading(vec![path.clone()], 0, vec![path]);
        }
    }

    fn refresh_held_export(&mut self) {
        if let Some(held) = self
            .compare
            .as_ref()
            .map(|open| open.compare.held().to_path_buf())
        {
            self.hold_in_second_core(&held);
        }
    }

    /// `K` and View ▸ Hold Current Image (U6-Q6, T153): the current image becomes the held one
    /// and the second view core gets it, with the current side's zoom and centre at the next
    /// frame. Nothing outside the compare, or when the current image is already held.
    fn hold_current_image(&mut self) {
        let Some(current) = self
            .tabs
            .active()
            .and_then(|tab| tab.files.get(tab.current).cloned())
        else {
            return;
        };
        let Some(open) = &mut self.compare else {
            return;
        };
        if open.compare.held() == current {
            return;
        }
        open.compare.hold(&current);
        open.view_pending = true;
        open.view_sent = None;
        open.held_size_known = false;
        self.hold_in_second_core(&current);
    }

    /// `Shift+K` and View ▸ Swap Images (U6-Q6, T153): T151's swap on the stepped list. First the
    /// current image moves to the held image's index as a filmstrip click moves it; then, only if
    /// that step happened, the old current image becomes the held one and is given to the second
    /// view core. When the step did not happen (the refilter before it dropped the target), the
    /// held image stays as it was (U6-Q11, T165). Nothing outside the compare or when
    /// `swap_target` gives `None` (the held image is not in the stepped list, or is the current
    /// image).
    fn swap_images(&mut self) {
        let only_marked = self.settings.shell.filmstrip_marked;
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let Some(open) = &self.compare else {
            return;
        };
        let list: Vec<(usize, &Path)> = tab
            .preview_list(only_marked)
            .into_iter()
            .filter_map(|index| Some((index, tab.files.get(index)?.as_path())))
            .collect();
        let Some((to, new_held)) = open.compare.swap_target(&list, tab.current) else {
            return;
        };
        self.loupe_move(LoupeMove::To(to));
        if self.tabs.active().is_none_or(|tab| tab.current != to) {
            return;
        }
        let Some(open) = &mut self.compare else {
            return;
        };
        open.compare.hold(&new_held);
        open.view_pending = true;
        open.view_sent = None;
        open.held_size_known = false;
        self.hold_in_second_core(&new_held);
    }

    /// `V` and View ▸ Above and Below (U6-Q7, T153): the compare's layout switched and
    /// remembered (`compare_above_below`). Nothing outside the compare.
    fn toggle_compare_layout(&mut self) {
        if self.compare.is_some() {
            let shell = &mut self.settings.shell;
            shell.compare_above_below = !shell.compare_above_below;
        }
    }

    /// `L` and View ▸ Lock Zoom and Position (U6-Q8, T154): the lock on ↔ off, remembered
    /// (`compare_locked`). Turned on, what was sent to the held side is forgotten, so it takes the
    /// current side's view at the next frame. Nothing outside the compare.
    fn toggle_compare_lock(&mut self) {
        let Some(open) = &mut self.compare else {
            return;
        };
        let shell = &mut self.settings.shell;
        shell.compare_locked = !shell.compare_locked;
        if shell.compare_locked {
            open.view_sent = None;
        }
    }

    /// The image area's two halves while comparing, `(held, current)`, in the remembered layout
    /// (U6-Q5, U6-Q7, T151's `sides`); `None` outside the compare.
    fn compare_sides(&self, area: egui::Rect) -> Option<(egui::Rect, egui::Rect)> {
        self.compare.as_ref()?;
        let layout = if self.settings.shell.compare_above_below {
            Layout::AboveBelow
        } else {
            Layout::SideBySide
        };
        Some(sides(area, layout))
    }

    /// The thumbnail worker in the preview (§5, U3-Q4, T111): it runs only while the filmstrip is
    /// shown and the shown image is drawn (`thumbnail_gate`); a step pauses it until the new image
    /// is drawn. Called at the end of the frame, with the status of the frame just drawn.
    fn gate_thumbnails(&mut self) {
        if !self.in_preview() {
            return;
        }
        let run = preview_parts(&self.settings.shell).filmstrip
            && thumbnail_gate(&self.last_frame_status) == ThumbGate::Run;
        if run {
            self.thumb_worker.resume();
        } else {
            self.thumb_worker.pause();
        }
    }

    /// The preview (ADR 0017 §2.2, U3-Q1, T111): only the title line (today's loupe status line
    /// with the RAW/JPEG control), the image area, the preview's right column and the filmstrip
    /// under both; `H` leaves the title line and the image.
    fn draw_preview(&mut self, ui: &mut egui::Ui, blocked: bool, commands: &mut Vec<Command>) {
        let parts = preview_parts(&self.settings.shell);
        egui::Panel::top("preview-title").show(ui, |ui| {
            self.draw_status_bar(ui, blocked, commands, None);
        });
        if parts.filmstrip {
            egui::Panel::bottom("filmstrip")
                .resizable(false)
                .show(ui, |ui| self.draw_filmstrip(ui, blocked));
        }
        match parts.column {
            Some(ColumnState::Open) => self.draw_preview_column(ui, blocked),
            // The strip is drawn whenever the column is collapsed; its button opens the column.
            Some(ColumnState::Collapsed)
                if collapsed_column(ui, "preview-column-collapsed", false) && !blocked =>
            {
                self.settings.shell.preview_column = ColumnState::Open;
            }
            Some(ColumnState::Collapsed) | None => {}
        }
        let fill = ui.visuals().panel_fill;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(fill))
            .show(ui, |ui| self.draw(ui, commands));
    }

    /// The preview's right column (§2.2, U3-Q2, U3-Q5, T111): resizable and collapsible as the
    /// main window's columns, with the shown image's file name, Info (T110's Exif rows from the
    /// same reader), Zoom (the zoom as a text, and buttons and a check box that call the same
    /// function as their keys), Histogram (the shown image's histogram and exposure
    /// statistics, §2.6, U7-Q7, T142) and Clipping (the two overlays' check boxes, which call the
    /// same functions as their keys, and the state of the clipping map, U7b-Q9, T148), and
    /// All Camera Data (ADR 0023 A2). Its search box keeps focus when clicked.
    fn draw_preview_column(&mut self, ui: &mut egui::Ui, blocked: bool) {
        let shell = self.settings.shell.clone();
        let window_width = ui.ctx().content_rect().width();
        let (min, max) = column_width_range(window_width);
        let cwd = std::env::current_dir().ok();
        let image = inspector_subject(self.tabs.active(), cwd.as_deref());
        let zoom = self.last_zoom;
        let histogram_path = if self.show_export {
            self.last_preview_path.as_deref()
        } else {
            image.as_deref()
        };
        let histogram = self.histogram_for(histogram_path);
        let mut anchor_at_pointer = self.anchor_at_pointer;
        // The check boxes show the overlays as they are; a click is done after the column is
        // drawn, by the keys' functions. The line under them is the last frame's clipping state,
        // and nothing when both overlays are off.
        let mut clip = [shell.clip_highlights, shell.clip_shadows];
        let mut clip_clicked = [false; 2];
        let clipping_state = if clip.contains(&true) {
            clipping_state_text(&self.last_clipping)
        } else {
            None
        };
        let exif = &self.exif;
        // The texts that name a key show the key map's keys (U8-Q8, T280).
        let map = &self.key_map;
        let collapse_hover = preview_text_with_key(
            PreviewText::CollapseColumn,
            map.first_key(KeyAction::Inspector),
        );
        let zoom_buttons = [
            (PreviewText::Fit, KeyAction::Fit, Action::Fit),
            (
                PreviewText::ToggleZoom,
                KeyAction::ZoomToggle,
                Action::ToggleZoom,
            ),
            (PreviewText::ZoomIn, KeyAction::ZoomIn, Action::ZoomStep(1)),
            (
                PreviewText::ZoomOut,
                KeyAction::ZoomOut,
                Action::ZoomStep(-1),
            ),
        ]
        .map(|(text, key_action, action)| {
            (
                preview_text_with_key(text, map.first_key(key_action)),
                action,
            )
        });
        let zoom_at_pointer = preview_text_with_key(
            PreviewText::ZoomAtPointer,
            map.first_key(KeyAction::ZoomAtPointer),
        );
        let clip_texts = [
            clipping_text_with_key(
                ClippingText::Highlights,
                map.first_key(KeyAction::ClippedHighlights),
            ),
            clipping_text_with_key(ClippingText::Shadows, map.first_key(KeyAction::DeepShadows)),
        ];
        let mut actions = Vec::new();
        let mut toggled = [false; 5];
        let mut band_focus = false;
        let mut camera_data_clicked = false;
        let colours = palette(shell.theme);
        let shown = egui::Panel::right("preview-column")
            .resizable(true)
            .default_size(clamp_column_width(
                shell.preview_column_width as f32,
                window_width,
            ))
            .size_range(min..=max)
            .show(ui, |ui| {
                ui.add_enabled_ui(!blocked, |ui| {
                    let collapse = ui
                        .horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.small_button(shell_text(ShellText::CollapseRight))
                                    .on_hover_text(collapse_hover.as_str())
                                    .clicked()
                            })
                            .inner
                        })
                        .inner;
                    egui::ScrollArea::vertical()
                        .id_salt("preview-column-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let Some(path) = image.as_deref() else {
                                column_note(ui, &inspector_text(&InspectorText::NoImage));
                                return;
                            };
                            let file_name = path.file_name().map_or_else(
                                || path.display().to_string(),
                                |name| name.to_string_lossy().into_owned(),
                            );
                            ui.add(
                                egui::Label::new(egui::RichText::new(file_name).strong()).wrap(),
                            );
                            ui.add_space(PANEL_ROW_SPACING);
                            let info_title = inspector_text(&InspectorText::Info);
                            let camera_title = camera_data_text(&CameraDataText::Section);
                            let sections = [
                                (
                                    BandSection::PreviewInfo,
                                    shell.preview_info,
                                    info_title.as_str(),
                                ),
                                (
                                    BandSection::PreviewZoom,
                                    shell.preview_zoom,
                                    preview_text(PreviewText::ZoomSection),
                                ),
                                (
                                    BandSection::PreviewHistogram,
                                    shell.preview_histogram,
                                    histogram_text(HistogramText::Section),
                                ),
                                (
                                    BandSection::PreviewClipping,
                                    shell.preview_clipping,
                                    clipping_text(ClippingText::Section),
                                ),
                                (
                                    BandSection::PreviewCameraData,
                                    shell.preview_camera_data,
                                    camera_title.as_str(),
                                ),
                            ];
                            for ((section, state, title), toggled) in
                                sections.into_iter().zip(&mut toggled)
                            {
                                *toggled = draw_library_band(
                                    ui,
                                    section,
                                    state,
                                    title,
                                    "",
                                    &colours,
                                    &mut band_focus,
                                )
                                .toggled;
                                if state == ColumnState::Collapsed {
                                    ui.add_space(2.0);
                                    continue;
                                }
                                ui.add_space(PANEL_ROW_SPACING);
                                match section {
                                    BandSection::PreviewInfo => {
                                        draw_exif_rows(ui, &exif.shown(path))
                                    }
                                    BandSection::PreviewZoom => {
                                        if let Some((zoom, scale)) = zoom {
                                            ui.add(
                                                egui::Label::new(zoom_value_text(zoom, scale))
                                                    .wrap(),
                                            );
                                        }
                                        ui.horizontal_wrapped(|ui| {
                                            for (text, action) in &zoom_buttons {
                                                if ui.button(text.as_str()).clicked() {
                                                    actions.push(*action);
                                                }
                                            }
                                        });
                                        if with_field_border(ui, |ui| {
                                            ui.checkbox(
                                                &mut anchor_at_pointer,
                                                zoom_at_pointer.as_str(),
                                            )
                                        })
                                        .changed()
                                        {
                                            actions.push(Action::ToggleAnchor);
                                        }
                                    }
                                    BandSection::PreviewHistogram => draw_histogram(ui, &histogram),
                                    BandSection::PreviewClipping => {
                                        for ((on, clicked), text) in clip
                                            .iter_mut()
                                            .zip(clip_clicked.iter_mut())
                                            .zip(&clip_texts)
                                        {
                                            *clicked = with_field_border(ui, |ui| {
                                                ui.checkbox(on, text.as_str())
                                            })
                                            .changed();
                                        }
                                        if let Some(text) = clipping_state {
                                            ui.add(egui::Label::new(text).wrap());
                                        }
                                    }
                                    BandSection::PreviewCameraData => {
                                        camera_data_clicked = draw_camera_data(
                                            ui,
                                            self.metadata.camera_data(path),
                                            &mut self.preview_camera_view,
                                            "camera-data-search-preview",
                                            &mut self.search_took_key,
                                        );
                                    }
                                    _ => {}
                                }
                                ui.add_space(PANEL_ROW_SPACING);
                            }
                        });
                    collapse
                })
                .inner
            });
        self.settings.shell.preview_column_width =
            shown.response.rect.width().round().max(0.0) as u32;
        self.library_has_focus |= band_focus;
        if blocked {
            return;
        }
        let clicked = shown.inner
            || toggled.contains(&true)
            || !actions.is_empty()
            || clip_clicked.contains(&true)
            || camera_data_clicked;
        if shown.inner {
            self.settings.shell.preview_column = ColumnState::Collapsed;
        }
        let [info, zoom, histogram, clipping, camera_data] = toggled;
        if info {
            self.settings.shell.preview_info = self.settings.shell.preview_info.toggled();
        }
        if zoom {
            self.settings.shell.preview_zoom = self.settings.shell.preview_zoom.toggled();
        }
        if histogram {
            self.settings.shell.preview_histogram = self.settings.shell.preview_histogram.toggled();
        }
        if clipping {
            self.settings.shell.preview_clipping = self.settings.shell.preview_clipping.toggled();
        }
        if camera_data {
            self.settings.shell.preview_camera_data =
                self.settings.shell.preview_camera_data.toggled();
        }
        // The check boxes call the same functions as J and Shift+J.
        if clip_clicked[0] {
            self.toggle_clip_highlights();
        }
        if clip_clicked[1] {
            self.toggle_clip_shadows();
        }
        // Each button and the check box call the same function as their key; a zoom uses the
        // image's centre, as from the menu (T109).
        for action in actions {
            self.act(action, None);
        }
        if clicked {
            let ctx = ui.ctx();
            if let Some(id) = ctx.memory(|memory| memory.focused()) {
                ctx.memory_mut(|memory| memory.surrender_focus(id));
            }
        }
    }

    /// The filmstrip (§2.2, §5, U3-Q3, U3-Q4, T111): the toggle "only the marked" at its left
    /// end, then one row of cells of the tab's visible list (or only the marked images) in the
    /// contact sheet's order, drawn as the contact sheet draws them, scrolled so the current image
    /// is in view after every step; the mouse wheel scrolls it sideways and a click shows that
    /// image (a step: the marking is kept). Thumbnails come from the contact sheet's worker, grid
    /// and textures, for the cells in view plus a margin, and only while the thumbnail gate lets
    /// the worker run.
    fn draw_filmstrip(&mut self, ui: &mut egui::Ui, blocked: bool) {
        let ctx = ui.ctx().clone();
        let only_marked = self.settings.shell.filmstrip_marked;
        let Some((current, list)) = self
            .tabs
            .active()
            .map(|tab| (tab.current, tab.preview_list(only_marked)))
        else {
            return;
        };
        let count = list.len();
        let cwd = std::env::current_dir().ok();
        // The held image of the compare, whose cell gets a dashed frame (U6-Q10, T153).
        let held = self
            .compare
            .as_ref()
            .map(|open| open.compare.held().to_path_buf());
        let only_marked_text = preview_text_with_key(
            PreviewText::OnlyMarked,
            self.key_map.first_key(KeyAction::MarkedOnly),
        );
        let mut toggle = false;
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!blocked, |ui| {
                toggle = ui
                    .selectable_label(only_marked, only_marked_text.as_str())
                    .on_hover_text(preview_text(PreviewText::OnlyMarkedHover))
                    .clicked();
            });
            let height = FILMSTRIP_IMAGE_HEIGHT + FILMSTRIP_LABEL_HEIGHT;
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(0.0), height),
                egui::Sense::click(),
            );
            let width = rect.width();
            // Scrolled to the current image after every step, the list's change included; the
            // wheel scrolls sideways in between.
            let followed = (current, count);
            if self.filmstrip_followed != Some(followed) {
                self.filmstrip_followed = Some(followed);
                if let Some(position) = list.iter().position(|&index| index == current) {
                    self.filmstrip_offset =
                        scroll_target(count, position, self.filmstrip_offset, width);
                }
            }
            if response.hovered() && !blocked {
                let delta = ctx.input(|input| input.smooth_scroll_delta);
                self.filmstrip_offset -= delta.x + delta.y;
            }
            self.filmstrip_offset = clamp_offset(self.filmstrip_offset, count, width);
            let offset = self.filmstrip_offset;

            // The thumbnails of the cells in view plus a margin (§5), only while the worker may
            // run (the status of the last drawn frame; the gate is set again after this frame).
            let keep = filmstrip_range(count, offset, width, FILMSTRIP_MARGIN);
            let keep_files = list.get(keep).unwrap_or(&[]);
            // Only these cells are copied out of the tab (file index, path, marked), not its
            // whole list of files: this runs on every frame of a step.
            let cells: Vec<(usize, PathBuf, bool)> = self
                .tabs
                .active()
                .map(|tab| {
                    keep_files
                        .iter()
                        .filter_map(|&index| {
                            let path = tab.files.get(index)?.clone();
                            Some((index, path, tab.selection.is_marked(index)))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let cell_of = |index: usize| cells.iter().find(|(file, _, _)| *file == index);
            if thumbnail_gate(&self.last_frame_status) == ThumbGate::Run {
                self.thumb_worker
                    .set_visible(index_span(keep_files.iter().copied()));
                // The contact sheet's cell size, so the same cached thumbnails are used.
                let cell = request_cell(self.thumb_size, ctx.pixels_per_point());
                for index in self.thumb_grid.to_request_indexes(keep_files, cell) {
                    if let Some((_, path, _)) = cell_of(index) {
                        if self.added_files.contains(path) {
                            self.added_files.note_requested(path, file_stamp(path));
                        }
                        let orientation = read_orientation(&self.metadata, cwd.as_deref(), path);
                        self.thumb_worker.request(ThumbnailRequest {
                            generation: self.thumb_generation,
                            index,
                            path: path.clone(),
                            cell,
                            orientation,
                        });
                        self.thumb_grid.mark_requested(index, cell);
                    }
                }
                self.poll_thumbnails(&ctx);
                for index in self.thumb_grid.forget_not_in(keep_files) {
                    self.thumb_textures.remove(&index);
                }
                if keep_files
                    .iter()
                    .any(|&index| matches!(self.thumb_grid.state(index), CellState::Requested))
                {
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
            }

            let painter = ui.painter_at(rect);
            let lab = style_lab_current();
            let image = image_area_from(lab.as_ref());
            let marked_width = lab.unwrap_or_default().marked_width;
            painter.rect_filled(rect, 0.0, image.background);
            let stride = FILMSTRIP_CELL_WIDTH + FILMSTRIP_SPACING;
            let shown = filmstrip_range(count, offset, width, 0);
            for (position, &index) in shown.clone().zip(list.get(shown).unwrap_or(&[])) {
                let Some((_, path, marked)) = cell_of(index) else {
                    continue;
                };
                let left = rect.min.x + position as f32 * stride - offset;
                let cell_rect = egui::Rect::from_min_size(
                    egui::pos2(left, rect.min.y),
                    egui::vec2(FILMSTRIP_CELL_WIDTH, height),
                );
                let image_rect = egui::Rect::from_min_size(
                    cell_rect.min,
                    egui::vec2(FILMSTRIP_CELL_WIDTH, FILMSTRIP_IMAGE_HEIGHT),
                );
                let label_rect = egui::Rect::from_min_max(
                    egui::pos2(cell_rect.min.x, image_rect.max.y),
                    cell_rect.max,
                );
                let marks = if self.settings.shell.edit_marks {
                    edit_marks(&self.image_edits(path))
                } else {
                    EditMarks::default()
                };
                let marks_rect = paint_cell(
                    &painter,
                    CellRects {
                        cell: cell_rect,
                        image: image_rect,
                        label: label_rect,
                    },
                    path,
                    shown_rating(&self.metadata, cwd.as_deref(), path),
                    marks,
                    *marked,
                    index == current,
                    false,
                    self.thumb_grid.state(index),
                    self.thumb_textures.get(&index),
                    &image,
                    marked_width,
                );
                if let Some(rect) = marks_rect
                    && response
                        .hover_pos()
                        .is_some_and(|point| rect.contains(point))
                {
                    response.clone().on_hover_text(edit_marks_hover_text(marks));
                }
                if held.as_deref() == Some(path.as_path()) {
                    let frame = cell_rect.shrink(HELD_FRAME_INSET);
                    painter.extend(egui::Shape::dashed_line(
                        &[
                            frame.left_top(),
                            frame.right_top(),
                            frame.right_bottom(),
                            frame.left_bottom(),
                            frame.left_top(),
                        ],
                        egui::Stroke::new(2.0, MARKED_BLUE),
                        HELD_FRAME_DASH,
                        HELD_FRAME_GAP,
                    ));
                }
            }
            if response.clicked()
                && !blocked
                && let Some(pointer) = response.interact_pointer_pos()
            {
                clicked = hit_test(count, offset, pointer.x - rect.min.x)
                    .and_then(|position| list.get(position).copied());
            }
        });
        if toggle {
            self.toggle_only_marked();
            if let Some(id) = ctx.memory(|memory| memory.focused()) {
                ctx.memory_mut(|memory| memory.surrender_focus(id));
            }
        }
        // A click is a step to that image (point 7 of T111): it never changes the marking.
        if let Some(index) = clicked
            && index != current
        {
            self.loupe_move(LoupeMove::To(index));
            ctx.request_repaint();
        }
    }

    /// Escape in the contact sheet: clears the marking.
    fn clear_selection(&mut self) {
        if let Some(tab) = self.tabs.active_mut() {
            tab.selection.clear();
        }
    }

    /// The images a rating key or a move acts on: the marked images in the grid, else the current
    /// one (ADR 0014 §2.6, §2.7), as the tab names them; none when the current image is not shown.
    fn key_targets(&self) -> Vec<PathBuf> {
        self.tabs
            .active()
            .filter(|tab| tab.position().is_some())
            .map(|tab| {
                tab.selection
                    .targets(&tab.visible, tab.current, tab.mode)
                    .into_iter()
                    .filter_map(|index| tab.files.get(index).cloned())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A rating or label key, or its menu item: the marked images in the grid, else the current
    /// one (ADR 0014 §2.6); nothing when the current image is not shown. An accepted key removes
    /// the images that stopped matching at once (§2.2, amendment 1); a refused key changes
    /// nothing. Returns `Some` with the position the contact sheet scrolls to when the visible
    /// list changed, and, for X with "Move Rejected and Picked Images to Subfolders" on (ADR 0017
    /// U9-Q6, T174), the images to move: those now rejected that have a `_rejected` target, each
    /// with its rating before the key. An X that clears a reject moves nothing.
    fn rate(&mut self, action: RatingKey) -> (Option<Option<usize>>, MoveImages) {
        let paths = self.key_targets();
        if paths.is_empty() {
            return (None, Vec::new());
        }
        // The targets as the metadata cache keys them, with their ratings before the key.
        let before: Vec<(PathBuf, Rating)> =
            if action == RatingKey::Reject && self.settings.shell.move_to_subfolders {
                resolve_paths(&paths)
                    .map(|resolved| {
                        resolved
                            .into_iter()
                            .map(|path| {
                                let rating = self.metadata.current_rating(&path);
                                (path, rating)
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
        match self.metadata.set_ratings(&paths, action) {
            Ok(_) => {
                let moves = before
                    .into_iter()
                    .filter(|(path, _)| self.metadata.current_rating(path).stars == Some(-1))
                    .filter_map(|(path, rating)| {
                        target_folder(&path, MoveKind::Reject)
                            .map(|target| (path, target, Some(rating)))
                    })
                    .collect();
                return (self.after_rating(), moves);
            }
            Err(RatingRefused::Unsupported) => {
                self.message = Some(UNSUPPORTED_TEXT.to_owned());
            }
            Err(error) => self.message = Some(error.to_string()),
        }
        (None, Vec::new())
    }

    /// Ctrl+← or Ctrl+→, or Image ▸ Rotate Left or Rotate Right (ADR 0024 §2.1, §2.5, O-Q1, O-Q8;
    /// T237): the targets of a rating key turn 90° anticlockwise or clockwise (`clockwise`), shown
    /// at once and written through the ordered queue; nothing when there is no target. The
    /// images whose own value is not known yet are read by the orientation reader (on the UI
    /// thread when it has stopped). A turn changes no marking, filter or current image, and
    /// moves nothing; a refused turn says why.
    fn rotate(&mut self, ctx: &egui::Context, clockwise: bool) {
        let targets = self.key_targets();
        if targets.is_empty() {
            return;
        }
        match self.metadata.turn(&targets, clockwise) {
            Ok(asks) => {
                for path in asks {
                    if self.orientation_reader.request(path.clone()) {
                        self.orientation_reads = self.orientation_reads.saturating_add(1);
                    } else {
                        self.metadata
                            .embedded_read(&path, embedded_orientation(&path));
                    }
                }
            }
            Err(RatingRefused::Unsupported) => {
                self.message = Some(ROTATION_UNSUPPORTED_TEXT.to_owned());
            }
            Err(error) => self.message = Some(error.to_string()),
        }
        // Keys are handled after `follow_orientations`: the turn reaches the view and the
        // thumbnail in the next frame, at once.
        ctx.request_repaint();
    }

    /// P or Image ▸ Move to Picked (ADR 0017 §2.6, U9-Q6, T174): with the setting on, the key's
    /// targets with a `_picked` target are moved there, with no rating change; with it off,
    /// nothing.
    fn move_picked(&mut self) {
        if !self.settings.shell.move_to_subfolders {
            return;
        }
        let paths = self.key_targets();
        if paths.is_empty() {
            return;
        }
        match resolve_paths(&paths) {
            Ok(resolved) => {
                let images = resolved
                    .into_iter()
                    .filter_map(|path| {
                        target_folder(&path, MoveKind::Pick).map(|target| (path, target, None))
                    })
                    .collect();
                self.queue_moves(MoveKind::Pick, images);
            }
            Err(error) => self.message = Some(error),
        }
    }

    /// A batch of moves of `kind` waits behind the running batch or undo; it is sent by
    /// `follow_moves`. An image a waiting or the running batch holds already is left out (T178
    /// point 7), and nothing is queued for no images. A running undo is not checked: its images
    /// are in `_rejected` or `_picked`, where `target_folder` gives no target.
    fn queue_moves(&mut self, kind: MoveKind, images: MoveImages) {
        let running = match &self.moves.running {
            Some(MoveRun::Batch { batch, .. }) => Some(batch),
            _ => None,
        };
        let images: MoveImages = images
            .into_iter()
            .filter(|(image, _, _)| {
                !running
                    .into_iter()
                    .chain(&self.moves.waiting)
                    .any(|batch| batch.contains(image))
            })
            .collect();
        if !images.is_empty() {
            self.moves.waiting.push_back(Batch::new(kind, images));
        }
    }

    /// Image ▸ "Move Rejected and Picked Images to Subfolders" on ↔ off (U9-Q5, T174), saved at
    /// once as the sort is.
    fn toggle_move_to_subfolders(&mut self) {
        self.settings.shell.move_to_subfolders = !self.settings.shell.move_to_subfolders;
        if let Some(path) = &self.settings_path
            && let Err(error) =
                save_settings_with_library(path, &self.settings, &self.library.saved())
        {
            eprintln!("rawstride: the move setting could not be saved: {error}");
        }
    }

    /// Ctrl+Z or Edit ▸ Undo Move (U9-Q8, T174): the newest step of the undo list is moved back
    /// by `follow_moves`. While a batch or an undo runs or waits, the status line says so and
    /// nothing is queued (U9-Q11, T183); nothing to undo shows so.
    fn undo_move(&mut self) {
        // Nothing is moved back while a delete is under way (ADR 0018 §2.10, T189 point 7).
        if self.delete.busy() {
            self.message = Some(delete_running_text().to_owned());
            return;
        }
        if self.moves.busy() {
            self.message = Some(move_running_text().to_owned());
            return;
        }
        match self.moves.undo.pop() {
            Some(step) => {
                self.moves.running = Some(MoveRun::Undo(
                    step.into_iter()
                        .map(|moved| UndoImage {
                            moved,
                            id: None,
                            answer: None,
                        })
                        .collect(),
                ));
            }
            None => self.message = Some(nothing_to_undo_text().to_owned()),
        }
    }

    /// The moves' follow-up of a frame, right after the metadata cache's `poll` (T174): the
    /// answers go to the running batch or undo (an answer of another request is ignored); a
    /// finished one is acted on and the next waiting batch starts; the images not yet sent are
    /// sent. A frame is asked for while one runs.
    fn follow_moves(&mut self, ctx: &egui::Context) {
        for answer in self.metadata.take_moves() {
            match (answer, &mut self.moves.running) {
                (MoveAnswer::Moved { id, image, result }, Some(MoveRun::Batch { batch, ids }))
                    if ids.contains(&id) =>
                {
                    batch.answered(&image, result)
                }
                (MoveAnswer::MovedBack { id, result, .. }, Some(MoveRun::Undo(images))) => {
                    if let Some(entry) = images
                        .iter_mut()
                        .find(|entry| entry.id == Some(id) && entry.answer.is_none())
                    {
                        entry.answer = Some(result);
                    }
                }
                _ => {}
            }
        }
        loop {
            if self.moves.running.is_none() {
                // A waiting batch waits while a delete is under way (ADR 0018 §2.10, T189).
                if self.delete.busy() {
                    break;
                }
                match self.moves.waiting.pop_front() {
                    Some(batch) => {
                        self.moves.running = Some(MoveRun::Batch {
                            batch,
                            ids: HashSet::new(),
                        });
                    }
                    None => break,
                }
            }
            self.send_moves();
            if !self.moves.running.as_ref().is_some_and(MoveRun::done) {
                break;
            }
            match self.moves.running.take() {
                Some(MoveRun::Batch { batch, .. }) => self.batch_done(ctx, batch),
                Some(MoveRun::Undo(images)) => self.undo_done(ctx, images),
                None => break,
            }
        }
        if self.moves.busy() {
            ctx.request_repaint_after(MOVE_POLL_INTERVAL);
        }
    }

    /// Sends what the running batch or undo has not sent yet (T174 point 4): a batch's image waits
    /// while a rating write for it is queued or sent without its answer (`Batch::to_send` with
    /// `is_pending`, T178 point 6; the answers, and a failed write's rollback, are applied in the
    /// metadata cache's `poll`, before this); an image of an X batch that is no longer rejected
    /// (its write failed, or a later key cleared the reject) is skipped, with no message; a full
    /// queue leaves the rest for the next frame; a stopped worker answers at once as failed.
    fn send_moves(&mut self) {
        let worker = &mut self.metadata_worker;
        match &mut self.moves.running {
            Some(MoveRun::Batch { batch, ids }) => {
                let metadata = &self.metadata;
                let extensions: Vec<String> = rawstride_raw::SUPPORTED_EXTENSIONS
                    .iter()
                    .map(|extension| (*extension).to_owned())
                    .collect();
                for (image, target) in batch.to_send(|path| metadata.is_pending(path)) {
                    if batch.kind() == MoveKind::Reject
                        && metadata.current_rating(&image).stars != Some(-1)
                    {
                        batch.skip(&image);
                        continue;
                    }
                    match MetadataSubmit::move_image(
                        worker,
                        image.clone(),
                        target,
                        extensions.clone(),
                        self.settings.shell.companion_suffixes.clone(),
                    ) {
                        Ok(id) => {
                            ids.insert(id);
                            batch.sent(&image);
                        }
                        Err(rawstride_metadata::SubmitError::QueueFull) => break,
                        Err(rawstride_metadata::SubmitError::Stopped) => {
                            batch.answered(&image, Err(worker_stopped_text().to_owned()));
                        }
                    }
                }
            }
            Some(MoveRun::Undo(images)) => {
                for entry in images
                    .iter_mut()
                    .filter(|entry| entry.id.is_none() && entry.answer.is_none())
                {
                    match MetadataSubmit::move_back(worker, entry.moved.moved.clone()) {
                        Ok(id) => entry.id = Some(id),
                        Err(rawstride_metadata::SubmitError::QueueFull) => break,
                        Err(rawstride_metadata::SubmitError::Stopped) => {
                            entry.answer = Some(Err(worker_stopped_text().to_owned()));
                        }
                    }
                }
            }
            None => {}
        }
    }

    /// Gives every tab of each of `folders` a new list of files (ADR 0017 U9b, T174): `list` makes
    /// a tab's new files, in the tab's own form, and the file to make current. The active tab,
    /// found by `same_folder`, gets the real `ratings_ready`, the others `false` (as
    /// `Tabs::follow_sort` does). Returns whether a folder was the active tab's, and the errors.
    fn replace_tab_files(
        &mut self,
        folders: &[PathBuf],
        list: impl Fn(&Tab) -> Result<(Vec<PathBuf>, Option<PathBuf>), String>,
    ) -> (bool, Vec<String>) {
        let ready = self.ratings_ready();
        let active_folder = self.tabs.active().and_then(|tab| tab.folder.clone());
        let cwd = std::env::current_dir().ok();
        for folder in folders {
            // Moving or deleting files can change the edit marks (T415).
            without_folder(&mut self.editor_files, folder);
            self.exports_stale = true;
        }
        let rating_of = tab_rating(&self.metadata, cwd.as_deref());
        let mut active = false;
        let mut errors = Vec::new();
        for folder in folders {
            let is_active = active_folder
                .as_deref()
                .is_some_and(|open| same_folder(open, folder));
            for tab in self.tabs.tabs_of_folder_mut(folder) {
                match list(tab) {
                    Ok((files, current)) => {
                        tab.replace_files(
                            files,
                            current.as_deref(),
                            is_active && ready,
                            &rating_of,
                        );
                    }
                    Err(error) => errors.push(error),
                }
            }
            active |= is_active;
        }
        // An image moved or deleted counts as read for the capture-time window.
        self.capture_read_arrived |= active;
        (active, errors)
    }

    /// Lists every tab of each of `folders` again with `Tab::relist` (ADR 0026 §2 point 4, the
    /// owner 2026-11-21, T242): the files still there keep their order and the new ones are
    /// placed in the sort (or wait for their key), instead of the whole order being applied
    /// again. `current` (a resolved path: the image an undo brings back) is made current in each
    /// tab that lists it, also when the listing brought nothing new (`relist_tab`). The active
    /// tab's folder, found by `same_folder`, gets the real `ratings_ready`, the others `false`
    /// (as `replace_tab_files`), and the contact sheet's note becomes the anchor first. A tab
    /// without a folder keeps its files; a listing that fails leaves its tab as it was. Returns
    /// whether a folder was the active tab's, and the errors.
    fn relist_folder_tabs(
        &mut self,
        folders: &[PathBuf],
        current: Option<&Path>,
    ) -> (bool, Vec<String>) {
        let active_folder = self.tabs.active().and_then(|tab| tab.folder.clone());
        let is_active = |folder: &Path| {
            active_folder
                .as_deref()
                .is_some_and(|open| same_folder(open, folder))
        };
        let active = folders.iter().any(|folder| is_active(folder));
        if active {
            self.anchor_from_note();
        }
        let ready = self.ratings_ready();
        let order = self.settings.shell.sort;
        let cwd = std::env::current_dir().ok();
        for folder in folders {
            // Refresh the edit marks after relisting these folders (T415).
            without_folder(&mut self.editor_files, folder);
            self.exports_stale = true;
        }
        let rating_of = tab_rating(&self.metadata, cwd.as_deref());
        let pending = tab_pending(&self.metadata, cwd.as_deref());
        let mut errors = Vec::new();
        for folder in folders {
            let ready = is_active(folder) && ready;
            for tab in self.tabs.tabs_of_folder_mut(folder) {
                let Some(tab_folder) = tab.folder.clone() else {
                    continue;
                };
                // While an import runs, the images it has not shown yet are left out (T260).
                let listed = match list_folder(&tab_folder) {
                    Ok((files, _)) => leave_out_waiting(self.import_tabs.as_ref(), files),
                    Err(error) => {
                        errors.push(error);
                        continue;
                    }
                };
                // The image to make current, in the tab's own form.
                let tab_current = match current {
                    Some(current) => match resolve_paths(&listed) {
                        Ok(resolved) => listed
                            .iter()
                            .zip(&resolved)
                            .find(|(_, path)| path.as_path() == current)
                            .map(|(file, _)| file.clone()),
                        Err(error) => {
                            errors.push(error);
                            continue;
                        }
                    },
                    None => None,
                };
                let relisted = relist_tab(
                    tab,
                    listed,
                    tab_current.as_deref(),
                    &pending,
                    order,
                    ready,
                    &rating_of,
                    &modified_time,
                );
                self.capture_read_arrived |= is_active(folder) && !relisted.gone.is_empty();
            }
        }
        (active, errors)
    }

    /// Lists every tab open on one of `folders` again (ADR 0017 U9b, T183): after a batch or an
    /// undo, the tabs of the `_rejected` and `_picked` folders the files went to or left. Listing
    /// again, not dropping single files, also covers a folder spelt differently from the moved
    /// paths and files a failed move back left behind. Each tab gets the listing through
    /// `relist_folder_tabs` (ADR 0026 §2 point 4, T242): the files it shows keep their order and
    /// the new ones are placed in the sort; no file is made current; a tab without a folder keeps
    /// its files. Then the active tab is loaded again when it was one of them (its new files'
    /// ratings are not in the metadata cache), and the sort is followed. With no tab open on any
    /// of `folders`, nothing is done. Returns the errors.
    fn relist_tabs(&mut self, ctx: &egui::Context, folders: &[PathBuf]) -> Vec<String> {
        let open: Vec<PathBuf> = folders
            .iter()
            .filter(|folder| {
                self.tabs.tabs().iter().any(|tab| {
                    tab.folder
                        .as_deref()
                        .is_some_and(|open| same_folder(open, folder))
                })
            })
            .cloned()
            .collect();
        if open.is_empty() {
            return Vec::new();
        }
        let (active, errors) = self.relist_folder_tabs(&open, None);
        if active {
            self.load_active_tab();
        }
        self.follow_sort(ctx);
        errors
    }

    /// A batch of moves has all its answers (T174 point 5): every tab of the moved images' folders
    /// drops the moved files, the active one's view cores and thumbnails follow, the tabs open on
    /// the folders the files went to are listed again (T183), the step goes on the undo list, and
    /// the failures are shown and listed. A failed image keeps its new rating. With nothing to
    /// show and no other batch waiting (`running` is already taken, so `busy` means a waiting
    /// batch), the text of Ctrl+Z pressed while the moves ran is cleared; while one waits, it
    /// stays, since Ctrl+Z still does nothing.
    fn batch_done(&mut self, ctx: &egui::Context, batch: Batch) {
        let result = batch.finish();
        let moved_from: HashSet<PathBuf> = result
            .moved
            .iter()
            .flat_map(|image| image.moved.iter().map(|moved| moved.from.clone()))
            .collect();
        let folders = image_folders(result.moved.iter().map(|image| image.image.as_path()));
        let (active, mut errors) = self.replace_tab_files(&folders, |tab| {
            let resolved = resolve_paths(&tab.files)?;
            let files = tab
                .files
                .iter()
                .zip(resolved)
                .filter(|(_, path)| !moved_from.contains(path))
                .map(|(file, _)| file.clone())
                .collect();
            Ok((files, None))
        });
        if active {
            self.active_reordered();
        }
        errors.extend(self.relist_tabs(ctx, &moved_to_folders(&result.moved)));
        self.moves.undo.push(result.moved);
        let now = ClockTime::now();
        for error in &errors {
            self.tasks.add_error(error, now);
        }
        for (image, reason) in &result.failed {
            self.tasks
                .add_error(&move_failed_text(&image_name(image), reason), now);
        }
        match result.failed.as_slice() {
            [] => {
                if let Some(error) = errors.last() {
                    self.message = Some(error.clone());
                } else if !self.moves.busy() && self.message.as_deref() == Some(move_running_text())
                {
                    self.message = None;
                }
            }
            [(image, reason)] => {
                self.message = Some(move_failed_text(&image_name(image), reason));
            }
            [.., (image, reason)] => {
                self.message = Some(moves_failed_text(
                    result.failed.len(),
                    &image_name(image),
                    reason,
                ));
            }
        }
    }

    /// An undo has all its answers (T174 point 6): the ratings before an X are restored, every
    /// tab of the images' folders lists its folder again with the first restored image current
    /// (`relist_folder_tabs`: the files brought back are placed in the sort and nothing else
    /// moves, ADR 0026 §2 point 4, T242), and the active tab's view cores and thumbnails follow (its
    /// ratings are read again when a file of the tab is not in the metadata cache, T251), and the
    /// contact sheet always scrolls to the image brought back (the owner 2026-11-21, T242 point
    /// 9.2); then the tabs open on the folders the files left are listed again (T183), keeping
    /// their top image, while the undo's scroll wins in its frame. A failed image stays where
    /// it is, and the step is not pushed back. The status line is set last.
    fn undo_done(&mut self, ctx: &egui::Context, images: Vec<UndoImage>) {
        let mut restored = Vec::new();
        let mut failed = Vec::new();
        for entry in images {
            match entry.answer {
                Some(Ok(())) => restored.push(entry.moved),
                Some(Err(reason)) => failed.push((entry.moved.image, reason)),
                None => {}
            }
        }
        let mut errors = Vec::new();
        for image in &restored {
            if let Some(rating) = &image.restore
                && let Err(error) = self.metadata.restore_rating(&image.image, rating.clone())
            {
                errors.push(error.to_string());
            }
        }
        let folders = image_folders(restored.iter().map(|image| image.image.as_path()));
        let first = restored.first().map(|image| image.image.clone());
        // The files brought back are placed in each tab's order and nothing else moves (ADR 0026
        // §2 point 4, T242); a file whose key is not read yet waits at the end.
        let (active, list_errors) = self.relist_folder_tabs(&folders, first.as_deref());
        errors.extend(list_errors);
        if active {
            // The relist listed the folder from disk, so it may also have brought in files
            // another program added while the listing was held (T251): any file of the tab not
            // in the metadata cache means its ratings are read again.
            match self.tabs.active().map(|tab| resolve_paths(&tab.files)) {
                Some(Ok(files)) if files.iter().all(|file| self.metadata.has_image(file)) => {
                    // Restored files lost their filter values when they left the tab. Deliver
                    // their kept XMP reads again, as on a relist (ADR 0020 C2).
                    if let Err(error) = self.metadata.add_files(files, &mut self.metadata_worker) {
                        errors.push(error);
                    }
                    self.active_reordered();
                    // The frame already took its XMP answers before following the undo.
                    ctx.request_repaint();
                }
                // The tab was loaded again since the move, or a file came: its ratings are read
                // again.
                Some(_) => self.load_active_tab(),
                None => self.active_reordered(),
            }
            // An undo always scrolls to the image brought back (the owner 2026-11-21, ADR 0026
            // §2 point 5, T242 point 9.2): the anchor taken by the relist is dropped, in both
            // branches. A new anchor taken by `relist_tabs` below loses to this scroll in its
            // frame. In the preview nothing changes.
            self.grid_anchor = None;
            if self
                .tabs
                .active()
                .is_some_and(|tab| tab.mode == ViewMode::Grid)
            {
                self.scroll_request = self.tabs.active().and_then(Tab::position);
            }
        }
        if !folders.is_empty() {
            self.follow_sort(ctx);
        }
        errors.extend(self.relist_tabs(ctx, &moved_to_folders(&restored)));
        let now = ClockTime::now();
        for error in &errors {
            self.tasks.add_error(error, now);
        }
        for (image, reason) in &failed {
            self.tasks
                .add_error(&undo_failed_text(&image_name(image), reason), now);
        }
        // A restored rating or a folder listing that failed is shown as `batch_done` does (T178).
        self.message = Some(match (failed.last(), errors.last()) {
            (Some((image, reason)), _) => undo_failed_text(&image_name(image), reason),
            (None, Some(error)) => error.clone(),
            (None, None) => undone_text(restored.len()),
        });
    }

    /// Delete or Image ▸ Delete to Recycle Bin (ADR 0018 §2.1, B4, T189): while a move or an undo
    /// runs or waits, or a delete is under way, the status line says so and nothing else is done;
    /// otherwise the key's targets (`key_targets`, B-Q2) are prepared by `follow_deletes`, and the
    /// active tab's folder is kept. No targets, nothing.
    fn delete_images(&mut self) {
        if self.moves.busy() {
            self.message = Some(delete_while_moving_text().to_owned());
            return;
        }
        if self.delete.busy() {
            self.message = Some(delete_running_text().to_owned());
            return;
        }
        let paths = self.key_targets();
        if paths.is_empty() {
            return;
        }
        let Some(folder) = self.tabs.active().and_then(|tab| tab.folder.clone()) else {
            return;
        };
        match resolve_paths(&paths) {
            Ok(images) => {
                self.delete = DeleteStep::Preparing { images, id: None };
                self.delete_folder = Some(folder);
                self.delete_rejected = false;
            }
            Err(error) => self.message = Some(error),
        }
    }

    /// Image ▸ Delete Rejected Images (ADR 0018 §2.1, B-Q9, B5, T190): the same guards as
    /// `delete_images`; then, when the active tab's folder read failed, that error in the status
    /// line; when its ratings are otherwise not ready, `ratings_not_ready_text`; with no rejected
    /// image in the tab's whole list (a filter hides none), `no_rejected_text`. Otherwise the
    /// rejected images are prepared as Delete's targets are, with `delete_rejected` set.
    fn delete_rejected(&mut self) {
        if self.moves.busy() {
            self.message = Some(delete_while_moving_text().to_owned());
            return;
        }
        if self.delete.busy() {
            self.message = Some(delete_running_text().to_owned());
            return;
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let Some(folder) = tab.folder.clone() else {
            return;
        };
        if let Some(error) = self.metadata.read_error() {
            self.message = Some(editor_text(&EditorText::MetadataError { error }));
            return;
        }
        if !self.ratings_ready() {
            self.message = Some(ratings_not_ready_text().to_owned());
            return;
        }
        let shown: Vec<_> = tab
            .files
            .iter()
            .filter(|path| !tab.exports_hidden.contains(*path))
            .cloned()
            .collect();
        let files = match resolve_paths(&shown) {
            Ok(files) => files,
            Err(error) => {
                self.message = Some(error);
                return;
            }
        };
        let metadata = &self.metadata;
        let images = rejected_images(&files, |path| {
            metadata.current_rating(path).stars == Some(-1)
        });
        if images.is_empty() {
            self.message = Some(no_rejected_text().to_owned());
            return;
        }
        self.delete = DeleteStep::Preparing { images, id: None };
        self.delete_folder = Some(folder);
        self.delete_rejected = true;
    }

    /// The delete is over or dropped: the step is `Idle`, and what belongs to it is cleared.
    fn delete_idle(&mut self) {
        self.delete = DeleteStep::Idle;
        self.delete_folder = None;
        self.delete_rejected = false;
        self.delete_partners.clear();
        self.delete_ids.clear();
        self.delete_focus_cancel = false;
        self.delete_button = None;
    }

    /// The delete's follow-up of a frame, right after `follow_moves` (T189 point 5): the answers
    /// go to the step (an answer of another request is ignored); a prepare not yet taken is sent;
    /// the running batch's images with no rating write waiting are sent, and a finished batch is
    /// acted on. A frame is asked for while the step is `Preparing` or `Running`.
    fn follow_deletes(&mut self, ctx: &egui::Context) {
        for answer in self.metadata.take_deletes() {
            match answer {
                DeleteAnswer::Prepared { id, images } => {
                    if matches!(
                        self.delete,
                        DeleteStep::Preparing { id: Some(sent), .. } if sent == id
                    ) {
                        self.delete_prepared(images);
                    }
                }
                DeleteAnswer::Deleted { id, image, result } => {
                    if let DeleteStep::Running(batch) = &mut self.delete
                        && self.delete_ids.contains(&id)
                    {
                        batch.answered(&image, result);
                    }
                }
            }
        }
        let suffixes = &self.settings.shell.companion_suffixes;
        let worker = &mut self.metadata_worker;
        let mut stopped = false;
        match &mut self.delete {
            DeleteStep::Preparing {
                images,
                id: id @ None,
            } => {
                // The images are cloned, so a full queue keeps them for the next frame.
                match MetadataSubmit::prepare_delete(
                    worker,
                    images.clone(),
                    image_extensions(),
                    suffixes.clone(),
                ) {
                    Ok(sent) => *id = Some(sent),
                    Err(rawstride_metadata::SubmitError::QueueFull) => {}
                    Err(rawstride_metadata::SubmitError::Stopped) => stopped = true,
                }
            }
            DeleteStep::Running(batch) => {
                let metadata = &self.metadata;
                let rejected_only = self.delete_rejected;
                let partners = self.delete_partners.as_slice();
                // Delete Rejected Images (T190 point 6): an image also waits while one of its
                // partners has a rating write pending, so its reject is known before it is sent.
                let waiting = |path: &Path| {
                    metadata.is_pending(path)
                        || (rejected_only
                            && partners_of(partners, path)
                                .iter()
                                .any(|partner| metadata.is_pending(partner)))
                };
                for image in batch.to_send(waiting) {
                    // Delete Rejected Images: an image whose reject, or a partner's, was cleared
                    // since (a key during the delete, or its write failed and was rolled back) is
                    // not sent (T190 points 4 and 6), as `send_moves` skips an X image no longer
                    // rejected. The batch's images and the partners are the tab's own resolved
                    // paths.
                    if rejected_only
                        && std::iter::once(&image)
                            .chain(partners_of(partners, &image))
                            .any(|path| metadata.current_rating(path).stars != Some(-1))
                    {
                        batch.skip(&image);
                        continue;
                    }
                    match MetadataSubmit::delete_image(
                        worker,
                        image.clone(),
                        image_extensions(),
                        suffixes.clone(),
                    ) {
                        Ok(id) => {
                            self.delete_ids.insert(id);
                            batch.sent(&image);
                        }
                        Err(rawstride_metadata::SubmitError::QueueFull) => break,
                        Err(rawstride_metadata::SubmitError::Stopped) => {
                            let error = DeleteError {
                                file: image.clone(),
                                reason: DeleteRefusal::Failed(worker_stopped_text().to_owned()),
                                left: Vec::new(),
                                deleted: Vec::new(),
                            };
                            batch.answered(&image, Err(error));
                        }
                    }
                }
            }
            DeleteStep::Idle | DeleteStep::Preparing { .. } | DeleteStep::Confirming(_) => {}
        }
        if stopped {
            self.delete_idle();
            self.message = Some(worker_stopped_text().to_owned());
        }
        if matches!(&self.delete, DeleteStep::Running(batch) if batch.done())
            && let DeleteStep::Running(batch) = std::mem::take(&mut self.delete)
        {
            self.deletes_done(ctx, batch);
        }
        if matches!(
            self.delete,
            DeleteStep::Preparing { .. } | DeleteStep::Running(_)
        ) {
            ctx.request_repaint_after(MOVE_POLL_INTERVAL);
        }
    }

    /// The worker's answer to the prepare (T189 point 5): dropped, with nothing shown, when the
    /// active tab is no longer of the delete's folder; otherwise its plan. With no image to delete
    /// the status line names the refused ones (or is left as it is when there are none) and the
    /// step is `Idle`; else the confirmation asks. For Delete Rejected Images (T190) the images no
    /// longer rejected are left out first (none left: `no_rejected_text`), and a rejected image
    /// whose RAW+JPEG partner is not rejected is refused (`refuse_unrejected_partners`, B-Q16).
    fn delete_prepared(&mut self, prepared: Vec<PreparedDelete>) {
        if !self.delete_tab_active() {
            self.delete_idle();
            return;
        }
        let prepared = if self.delete_rejected {
            match self.still_rejected(prepared) {
                Ok((prepared, _)) if prepared.is_empty() => {
                    self.message = Some(no_rejected_text().to_owned());
                    self.delete_idle();
                    return;
                }
                Ok((prepared, partners)) => {
                    self.delete_partners = partners;
                    prepared
                }
                Err(error) => {
                    self.message = Some(error);
                    self.delete_idle();
                    return;
                }
            }
        } else {
            prepared
        };
        let plan = plan_delete(prepared, is_image_file);
        if plan.images.is_empty() {
            if let Some((image, reason)) = plan.refused.first() {
                self.message = Some(delete_refused_text(
                    plan.refused.len(),
                    &image_name(image),
                    reason,
                ));
            }
            self.delete_idle();
            return;
        }
        self.delete = DeleteStep::Confirming(plan);
        self.delete_focus_cancel = true;
        // Set again when this confirmation is drawn; an earlier delete's id must not count as
        // drawn for the capture-time summary (T389).
        self.delete_button = None;
    }

    /// The prepare's answers of Delete Rejected Images that are still rejected, with the partners
    /// not rejected refused (T190 points 3 and 4). Whether a file is rejected is read through the
    /// active tab's own path for it: the tab file whose resolved path is `same_path` with it; a
    /// file not in the tab's list counts as not rejected. Also each kept image's partners
    /// (`image_partners` of its `Ok` group) as the tab's own resolved paths, for the check while
    /// the batch runs (point 6); a partner not found in the list (not possible after point 3) is
    /// kept as the worker gave it and so counts as not rejected then. An error when the paths
    /// cannot be resolved.
    fn still_rejected(
        &self,
        prepared: Vec<PreparedDelete>,
    ) -> Result<(Vec<PreparedDelete>, ImagePartners), String> {
        let files = match self.tabs.active() {
            Some(tab) => resolve_paths(&tab.files)?,
            None => Vec::new(),
        };
        let tab_path = |path: &Path| files.iter().find(|file| same_path(file, path));
        let metadata = &self.metadata;
        let is_rejected = |path: &Path| {
            tab_path(path).is_some_and(|file| metadata.current_rating(file).stars == Some(-1))
        };
        let prepared: Vec<PreparedDelete> = prepared
            .into_iter()
            .filter(|answer| is_rejected(&answer.image))
            .collect();
        let prepared = refuse_unrejected_partners(prepared, is_rejected, is_image_file);
        let partners = prepared
            .iter()
            .filter_map(|answer| {
                let group = answer.result.as_ref().ok()?;
                let partners = image_partners(&group.files, is_image_file)
                    .into_iter()
                    .map(|partner| tab_path(&partner).cloned().unwrap_or(partner))
                    .collect();
                Some((answer.image.clone(), partners))
            })
            .collect();
        Ok((prepared, partners))
    }

    /// The confirmation of a delete (T189 point 4), an `egui::Modal` drawn while the step is
    /// `Confirming` and no other dialog is open, and dropped when the active tab is no longer of
    /// the delete's folder: the question, the refused images and the image files that go along,
    /// and Delete and Cancel. Cancel has the focus on the first frame (B-Q4); Escape or a click
    /// outside is Cancel. Cancel → `Idle`; Delete → `Running`.
    fn draw_delete_window(&mut self, ctx: &egui::Context) {
        if !matches!(self.delete, DeleteStep::Confirming(_)) || self.other_dialog_open() {
            return;
        }
        // Another tab was made active while the confirmation waited for another dialog (which is
        // not modal) or on the frame it began: the confirmation is dropped, nothing shown.
        if !self.delete_tab_active() {
            self.delete_idle();
            return;
        }
        let DeleteStep::Confirming(plan) = &self.delete else {
            return;
        };
        let question = delete_confirm_text(plan.images.len(), plan.files, plan.bytes);
        let refused = plan.refused.first().map(|(image, reason)| {
            delete_refused_text(plan.refused.len(), &image_name(image), reason)
        });
        let partners = (!plan.partners.is_empty()).then(|| {
            let names: Vec<String> = plan.partners.iter().map(|file| image_name(file)).collect();
            delete_partners_text(&names)
        });
        let focus_cancel = std::mem::take(&mut self.delete_focus_cancel);
        let modal = egui::Modal::new(egui::Id::unique("delete-confirmation")).show(ctx, |ui| {
            ui.set_max_width(DELETE_WINDOW_WIDTH);
            ui.heading(delete_title_text());
            ui.add_space(PANEL_ROW_SPACING);
            ui.label(question);
            if let Some(text) = refused {
                ui.add_space(PANEL_ROW_SPACING);
                ui.label(text);
            }
            if let Some(text) = partners {
                ui.add_space(PANEL_ROW_SPACING);
                ui.label(text);
            }
            ui.add_space(PANEL_ROW_SPACING);
            ui.horizontal(|ui| {
                let delete = ui
                    .push_id("delete-confirmation-delete", |ui| {
                        ui.button(delete_button_text())
                    })
                    .inner;
                let cancel = ui
                    .push_id("delete-confirmation-cancel", |ui| {
                        ui.button(delete_cancel_text())
                    })
                    .inner;
                if focus_cancel {
                    cancel.request_focus();
                }
                (delete.id, delete.clicked(), cancel.clicked())
            })
            .inner
        });
        let (delete_id, delete, cancel) = modal.inner;
        self.delete_button = Some(delete_id);
        if delete {
            if let DeleteStep::Confirming(plan) = std::mem::take(&mut self.delete) {
                self.delete = DeleteStep::Running(DeleteBatch::new(plan.images));
            }
            ctx.request_repaint();
        } else if cancel || modal.should_close() {
            self.delete_idle();
        }
    }

    /// Image ▸ Open in {name} or Ctrl+E (ADR 0019 §2.2–§2.6, T202): the targets (`key_targets`:
    /// in the contact sheet the marked images, otherwise the current one, E-Q4), resolved, are
    /// opened in the program at `index` of the list. Only the image files as the tab lists them
    /// (E-Q5). A path error goes to the status line; a missing program to the status line and
    /// the Tasks error list (E-Q9); a command line too long to the status line (E-Q8); none of
    /// these touches a request that waits. Above 100 images the question asks first; otherwise
    /// the request waits for the images' writes (`follow_open`). A new request replaces one
    /// that waits (§2.4).
    fn open_in(&mut self, index: usize) {
        let Some(program) = self.settings.external_programs.get(index).cloned() else {
            return;
        };
        let paths = self.key_targets();
        if paths.is_empty() {
            return;
        }
        let images = match resolve_paths(&paths) {
            Ok(images) => images,
            Err(error) => {
                self.message = Some(error);
                return;
            }
        };
        if images.is_empty() {
            return;
        }
        if !program.path.is_file() {
            let text = program_missing_text(&program.name, &program.path.display().to_string());
            self.tasks.add_error(&text, ClockTime::now());
            self.message = Some(text);
            return;
        }
        let name = program.name.clone();
        match plan_open(program, images) {
            OpenPlan::TooLong { count, fit } => {
                self.message = Some(too_long_text(count, &name, fit));
            }
            OpenPlan::Ask(request) => {
                self.open = OpenStep::Confirming(request);
                self.open_focus_cancel = true;
                self.open_button = None;
            }
            OpenPlan::Start(request) => self.open_wait(request),
        }
    }

    /// The request waits for its images' writes (ADR 0019 §2.4): the step becomes `Waiting`,
    /// replacing a request that waited (it is dropped, not started), and while a write is waiting
    /// the status line says so, once here.
    fn open_wait(&mut self, request: OpenRequest) {
        let ready = request.ready(|path| self.metadata.write_pending(path));
        self.open = OpenStep::Waiting(request);
        self.open_focus_cancel = false;
        self.open_button = None;
        if !ready {
            self.message = Some(waiting_for_writes_text().to_owned());
        }
    }

    /// The question is cancelled (Cancel, Escape, Enter without the Open button's focus, or a
    /// click outside): the step is `Idle` and nothing is started. A "Waiting for writes …" left
    /// by a request the question replaced is cleared.
    fn open_cancelled(&mut self) {
        self.open = OpenStep::Idle;
        self.open_focus_cancel = false;
        self.open_button = None;
        if self.message.as_deref() == Some(waiting_for_writes_text()) {
            self.message = None;
        }
    }

    /// The question of "Open in {name}" above 100 images (ADR 0019 §2.5, E-Q8, T202), an
    /// `egui::Modal` drawn while `open_window_shown`: the question, and Open and Cancel. Cancel is
    /// the default and has the focus on the first frame; Escape or a click outside is Cancel.
    /// Cancel → `Idle`; Open → the request waits for its writes.
    fn draw_open_window(&mut self, ctx: &egui::Context) {
        if !self.open_window_shown() {
            return;
        }
        let OpenStep::Confirming(request) = &self.open else {
            return;
        };
        let question = open_many_question_text(request.images.len(), &request.program.name);
        let focus_cancel = std::mem::take(&mut self.open_focus_cancel);
        let modal = egui::Modal::new(egui::Id::unique("open-in-question")).show(ctx, |ui| {
            ui.set_max_width(OPEN_WINDOW_WIDTH);
            ui.label(question);
            ui.add_space(PANEL_ROW_SPACING);
            ui.horizontal(|ui| {
                let open = ui
                    .push_id("open-in-question-open", |ui| ui.button(open_button_text()))
                    .inner;
                let cancel = ui
                    .push_id("open-in-question-cancel", |ui| {
                        ui.button(open_cancel_text())
                    })
                    .inner;
                if focus_cancel {
                    cancel.request_focus();
                }
                (open.id, open.clicked(), cancel.clicked())
            })
            .inner
        });
        let (open_id, open, cancel) = modal.inner;
        self.open_button = Some(open_id);
        if open {
            if let OpenStep::Confirming(request) = std::mem::take(&mut self.open) {
                self.open_wait(request);
            }
            ctx.request_repaint();
        } else if cancel || modal.should_close() {
            self.open_cancelled();
        }
    }

    /// The follow-up of "Open in {name}" every frame, right after `follow_deletes` (ADR 0019
    /// §2.4, §2.6, T202). While a request waits it also waits while a move or an undo runs or
    /// waits, or a delete is under way (they wait for the same writes and run earlier in the
    /// frame); then, once no image has a write waiting, the request is taken. The images no
    /// longer files (moved or deleted meanwhile) are left out, each named in the Tasks error
    /// list; with none left nothing is started. Otherwise the program is started (E-Q7) and the
    /// status line says so, or the error goes to the status line and the Tasks error list (E-Q9).
    /// A write that failed meanwhile was reported by its own path; the program is started anyway.
    fn follow_open(&mut self, ctx: &egui::Context) {
        let OpenStep::Waiting(request) = &self.open else {
            return;
        };
        let held = self.moves.busy() || self.delete.busy();
        if held || !request.ready(|path| self.metadata.write_pending(path)) {
            ctx.request_repaint_after(MOVE_POLL_INTERVAL);
            return;
        }
        let OpenStep::Waiting(request) = std::mem::take(&mut self.open) else {
            return;
        };
        let OpenRequest { program, images } = request;
        let now = ClockTime::now();
        let mut left = Vec::with_capacity(images.len());
        for image in images {
            if image.is_file() {
                left.push(image);
            } else {
                self.tasks
                    .add_error(&image_gone_text(&image_name(&image)), now);
            }
        }
        if left.is_empty() {
            self.message = Some(nothing_to_open_text().to_owned());
            return;
        }
        let request = OpenRequest {
            program,
            images: left,
        };
        let name = &request.program.name;
        match start_program(&request) {
            Ok(()) => self.message = Some(opened_text(request.images.len(), name)),
            Err(error) => {
                let text = match error {
                    StartError::Missing => {
                        program_missing_text(name, &request.program.path.display().to_string())
                    }
                    StartError::Failed(reason) => start_failed_text(name, &reason),
                };
                self.tasks.add_error(&text, now);
                self.message = Some(text);
            }
        }
    }

    /// Image ▸ Show in File Explorer (ADR 0019 §2.8, E3, T203): the current image only, also with
    /// several images marked. A file that is no longer a file is said in the status line only and
    /// starts nothing, since Explorer would open another folder without a word; a failed start
    /// goes to the status line and the Tasks error list. Nothing is said when it starts.
    fn show_current_in_explorer(&mut self) {
        let Some(file) = self
            .tabs
            .active()
            .and_then(|tab| tab.files.get(tab.current))
        else {
            return;
        };
        let path = match resolve_paths(std::slice::from_ref(file)) {
            Ok(paths) => paths.into_iter().next(),
            Err(error) => {
                self.message = Some(error);
                return;
            }
        };
        let Some(path) = path else {
            return;
        };
        if !path.is_file() {
            self.message = Some(explorer_missing_text(&image_name(&path)));
            return;
        }
        if let Err(reason) = show_in_explorer(&path) {
            let text = explorer_failed_text(&reason);
            self.tasks.add_error(&text, ClockTime::now());
            self.message = Some(text);
        }
    }

    /// A batch of deletes has all its answers (T189 point 6): every tab of the deleted files'
    /// folders drops them, the active one's view cores and thumbnails follow, the metadata cache
    /// and the undo list of moves forget them, the failures and listing errors go to the Tasks
    /// list, and the status line is set last. The step is `Idle` after.
    fn deletes_done(&mut self, ctx: &egui::Context, batch: DeleteBatch) {
        let result = batch.finish();
        let deleted = &result.files;
        let folders = image_folders(deleted.iter().map(PathBuf::as_path));
        let (active, mut errors) = self.replace_tab_files(&folders, |tab| {
            let resolved = resolve_paths(&tab.files)?;
            let files = tab
                .files
                .iter()
                .zip(resolved)
                .filter(|(_, path)| !deleted.iter().any(|file| same_path(file, path)))
                .map(|(file, _)| file.clone())
                .collect();
            Ok((files, None))
        });
        if active {
            self.active_reordered();
        }
        self.metadata.forget_deleted(&result.files);
        self.moves.undo.forget_deleted(&result.files);
        let failure_text = |error: &DeleteError| {
            let name = image_name(&error.file);
            let reason = error.reason.to_string();
            if error.left.is_empty() {
                delete_failed_text(&name, &reason)
            } else {
                let left: Vec<String> = error
                    .left
                    .iter()
                    .map(|file| file.display().to_string())
                    .collect();
                delete_partly_failed_text(&name, &reason, &left)
            }
        };
        let now = ClockTime::now();
        for error in &errors {
            self.tasks.add_error(error, now);
        }
        for (_, error) in &result.failed {
            self.tasks.add_error(&failure_text(error), now);
        }
        // A folder listing that failed is shown as `batch_done` does when nothing failed.
        self.message = Some(match result.failed.as_slice() {
            [] => errors
                .pop()
                .unwrap_or_else(|| deleted_text(result.images.len())),
            [(_, error)] => failure_text(error),
            [.., (_, error)] => deletes_failed_text(
                result.failed.len(),
                &image_name(&error.file),
                &error.reason.to_string(),
            ),
        });
        self.delete_idle();
        ctx.request_repaint();
    }

    /// After accepted ratings: the images that stopped matching leave at once (§2.2, amendment
    /// 1). Returns `Some` with the position the contact sheet scrolls to when the visible list
    /// changed. Used by `rate` and when the metadata window closes after a rating (T124).
    fn after_rating(&mut self) -> Option<Option<usize>> {
        if self.rated_active() {
            let tab = self.tabs.active();
            let position = tab.and_then(Tab::position);
            match tab.map(|tab| tab.mode) {
                Some(ViewMode::Grid) => return Some(position),
                // The core gets the new visible list, so the next image comes from the
                // prefetched views (§4.4); nothing left to show: back to the grid (§2.3).
                Some(ViewMode::Loupe) => return Some(self.loupe_follows_visible()),
                None => {}
            }
        }
        None
    }

    /// A new filter from the command bar or Visa ▸ Filter (ADR 0014 §5.2): no widget keeps the
    /// keyboard focus, so arrows and digits work at once (§4.5), and the contact sheet scrolls to
    /// the current image.
    fn apply_filter(&mut self, ctx: &egui::Context, filter: Filter) {
        self.set_filter(filter);
        if let Some(id) = ctx.memory(|memory| memory.focused()) {
            ctx.memory_mut(|memory| memory.surrender_focus(id));
        }
        self.scroll_request = self.tabs.active().and_then(Tab::position);
    }

    fn capture_batch_available(&self) -> bool {
        !self.metadata.batch_running() && !self.capture_rereads_in_flight()
    }

    fn open_capture_window(&mut self) {
        let paths = self.key_targets();
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let Some(reference) = tab.files.get(tab.current) else {
            return;
        };
        let wanted = capture_window_requests(tab, &paths, &self.capture_reads.capture_in_flight);
        let mut dialog = CaptureDialog {
            window: CaptureWindow::new(paths, reference.clone()),
            index: self.tabs.active_index(),
            folder: tab.folder.clone(),
            focus_cancel: true,
            escape: false,
        };
        self.capture_read_arrived = false;
        self.request_captures(wanted);
        if let Some(tab) = self.tabs.active() {
            dialog.refresh(tab);
        }
        self.capture_window = Some(dialog);
    }

    fn draw_capture_window(&mut self, ctx: &egui::Context) {
        use CaptureWindowText as Text;

        let arrived = std::mem::take(&mut self.capture_read_arrived);
        let batch_available = self.capture_batch_available();
        let Some(dialog) = &mut self.capture_window else {
            return;
        };
        let Some(tab) = self
            .tabs
            .active()
            .filter(|_| dialog.tab_matches(&self.tabs))
        else {
            self.capture_window = None;
            return;
        };
        if arrived && dialog.window.reading().is_some() {
            dialog.refresh(tab);
        }
        let reading = dialog.window.reading();
        if reading.is_some() {
            ctx.request_repaint_after(CAPTURE_POLL_INTERVAL);
        }
        let focus_cancel = std::mem::take(&mut dialog.focus_cancel);
        let screen = ctx.content_rect();
        let modal = egui::Modal::new(egui::Id::unique("capture-time-adjustment")).show(ctx, |ui| {
            ui.set_max_width((screen.width() * 0.9).min(540.0));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.heading(capture_window_text(Text::Title));
            if let Some((read, total)) = reading {
                ui.label(reading_capture_times_text(read, total));
            } else {
                egui::ScrollArea::vertical()
                    .max_height(screen.height() * 0.75)
                    .show(ui, |ui| {
                        draw_capture_inputs(ui, &mut dialog.window);
                        if let Some(plan) = dialog.window.preview() {
                            draw_capture_plan(ui, plan);
                        }
                    });
            }
            ui.add_space(PANEL_ROW_SPACING);
            ui.horizontal_wrapped(|ui| {
                let apply = reading.is_none()
                    && ui
                        .add_enabled(
                            batch_available && dialog.window.can_apply(),
                            egui::Button::new(capture_window_text(Text::Apply)),
                        )
                        .clicked();
                // A fixed id: Apply, shown when the reads are done, would change an automatic one
                // and the button would lose the focus.
                let cancel = ui
                    .scope_builder(
                        egui::UiBuilder::new().scope_id(egui::Id::unique("capture-time-cancel")),
                        |ui| ui.button(capture_window_text(Text::Cancel)),
                    )
                    .inner;
                if focus_cancel {
                    cancel.request_focus();
                }
                (apply, cancel.clicked())
            })
            .inner
        });
        let (apply, cancel) = modal.inner;
        let dismiss = modal.should_close();
        if dialog.escape || cancel || dismiss {
            self.capture_window = None;
        } else if apply && let Some(mut submission) = dialog.window.apply() {
            match std::env::current_dir() {
                Ok(cwd) => {
                    for (path, _) in &mut submission.rows {
                        *path = resolve_path(&cwd, path);
                    }
                    if self
                        .metadata
                        .start_capture_batch(submission.rows, &mut self.metadata_worker)
                    {
                        self.capture_left_out = Some(submission.left_out);
                        self.capture_window = None;
                    }
                }
                Err(error) => {
                    self.message = Some(path_resolution_error_text(&error.to_string()));
                }
            }
            ctx.request_repaint();
        }
    }

    /// Whether a menu item can be chosen now (a disabled item is shown, not hidden).
    fn command_enabled(&self, command: Command) -> bool {
        let tab = self.tabs.active();
        let view = tab.map(|tab| tab.mode);
        if !command_available_in_view(command, view, self.last_white_balance.can_pick) {
            return false;
        }
        match command {
            Command::CloseTab
            | Command::NextTab
            | Command::PreviousTab
            | Command::SelectAll
            | Command::Search
            | Command::FilterWindow
            | Command::ClearSelection => tab.is_some(),
            Command::Metadata => {
                let cwd = std::env::current_dir().ok();
                metadata_subject(tab, cwd.as_deref()).is_some()
            }
            Command::Stars(_)
            | Command::Reject
            | Command::Label(_)
            | Command::ClearLabel
            | Command::RotateLeft
            | Command::RotateRight => tab.is_some_and(|tab| tab.position().is_some()),
            Command::AdjustCaptureTime => {
                self.capture_batch_available() && !self.key_targets().is_empty()
            }
            // Greyed while the setting is off (U9-Q6, T174).
            Command::MovePicked => {
                self.settings.shell.move_to_subfolders
                    && tab.is_some_and(|tab| tab.position().is_some())
            }
            // Greyed while the undo list is empty or a batch or an undo runs (U9-Q8).
            Command::UndoMove => !self.moves.undo.is_empty() && !self.moves.busy(),
            // Greyed without a current image, and in a tab without a folder, whose list is not
            // followed after a delete (T189). A running move or delete is said when chosen.
            Command::DeleteToRecycleBin => {
                tab.is_some_and(|tab| tab.position().is_some() && tab.folder.is_some())
            }
            // Greyed while the active tab has no folder (T190); a running move or delete, ratings
            // not read yet and no rejected image are said when chosen.
            Command::DeleteRejected => tab.is_some_and(|tab| tab.folder.is_some()),
            // Enabled with a current image and a program at that index (ADR 0019 §2.2, T202); a
            // missing `.exe` is said when chosen by its key and greyed in the menu.
            Command::OpenIn(index) => {
                tab.is_some_and(|tab| tab.position().is_some())
                    && usize::from(index) < self.settings.external_programs.len()
            }
            // Greyed while the active tab shows no current image (ADR 0019 §2.8, T203).
            Command::ShowInExplorer => tab.is_some_and(|tab| tab.position().is_some()),
            Command::ToggleView => tab.is_some_and(|tab| !tab.visible.is_empty()),
            // Compare opens with two images in the stepped list, and closes an open compare; the
            // other four act only in the compare (T153, T154).
            Command::Compare => self.compare.is_some() || self.compare_open_indexes().is_some(),
            Command::HoldImage | Command::SwapImages | Command::AboveBelow | Command::LockZoom => {
                self.compare.is_some()
            }
            // Greyed while no adjustment is on (ADR 0027 W3-Q8, T318); its key does not ask.
            Command::ResetAdjustments => self.any_adjustment_on(),
            Command::WhiteBalanceDaylight => self.last_white_balance.has_daylight,
            Command::Shadows
            | Command::ExposureBrighter
            | Command::ExposureDarker
            | Command::AutoExposure
            | Command::CameraBrightness => self.last_preview_source == Some(Source::Raw),
            Command::ResetExposure => {
                self.last_preview_source == Some(Source::Raw) && self.last_exposure_steps != 0
            }
            // Greyed without a folder and while files are moved or deleted (ADR 0026 F1, T242):
            // a reload then could list a file on its way.
            Command::ReloadFolder => reload_enabled(tab, self.moves.busy() || self.delete.busy()),
            // Greyed without a current image, while a batch of either kind runs, and while a
            // template chosen here is read (ADR 0017 U13-Q27, T303).
            Command::ApplyTemplate(_) | Command::ApplyTemplateFile => {
                tab.is_some_and(|tab| tab.position().is_some())
                    && !self.metadata.batch_running()
                    && self.apply_template_wait.is_none()
            }
            _ => true,
        }
    }

    /// Whether a check or radio item is on; `None` for a plain item.
    fn command_checked(&self, command: Command) -> Option<bool> {
        let shell = &self.settings.shell;
        match command {
            Command::ToggleAnchor => Some(self.anchor_at_pointer),
            Command::ClipHighlights => Some(shell.clip_highlights),
            Command::ClipShadows => Some(shell.clip_shadows),
            Command::FocusMarking => Some(shell.focus_marking),
            Command::FocusPoint => Some(shell.focus_point),
            Command::FineDetails => Some(self.fine_details),
            Command::Sharpening => Some(self.sharpening),
            Command::Shadows => Some(self.exposure.shadows),
            Command::AutoExposure => Some(self.exposure.exposure_mode == ExposureMode::Auto),
            Command::CameraBrightness => Some(self.exposure.exposure_mode == ExposureMode::Camera),
            Command::Channel(channel) => Some(self.exposure.channel_checked(channel)),
            Command::ResetAdjustments => None,
            Command::MoveToSubfolders => Some(shell.move_to_subfolders),
            Command::AboveBelow => Some(shell.compare_above_below),
            Command::LockZoom => Some(shell.compare_locked),
            Command::ShowExport => Some(self.show_export),
            Command::ToggleInfo => {
                Some(!shell.columns_hidden && shell.right_column == ColumnState::Open)
            }
            Command::ToggleColumns => Some(!shell.columns_hidden),
            Command::LeftColumn => {
                Some(!shell.columns_hidden && shell.left_column == ColumnState::Open)
            }
            Command::Fullscreen => Some(shell.fullscreen),
            Command::ThumbnailButtons => Some(shell.thumbnail_buttons),
            Command::EditMarks => Some(shell.edit_marks),
            Command::ExportsAsImages => Some(shell.exports_as_images),
            Command::Theme(theme) => Some(shell.theme == theme),
            Command::Sort(key) => Some(shell.sort.key == key),
            Command::SortDescending => Some(shell.sort.descending),
            _ => wb_checked(command, &self.last_white_balance),
        }
    }

    /// A command of the menu bar, the command bar or the status bar: what its key does, through
    /// the same function (ADR 0017 §2.1, T109). A zoom from the menu uses the image's centre.
    fn run_command(&mut self, ctx: &egui::Context, command: Command) {
        if !self.command_enabled(command) || self.dialog_open() {
            return;
        }
        self.exposure.pick_event(PickEvent::Command(command));
        match command {
            Command::OpenFolder => self.shell_action(ctx, ShellAction::OpenFolder),
            Command::ReloadFolder => self.reload_active_tab(ctx),
            Command::Import => self.open_import(),
            Command::MetadataTemplate => self.open_template_window(None, false),
            Command::CloseTab => self.tab_action(TabAction::Close),
            Command::NextTab => self.tab_action(TabAction::Next),
            Command::PreviousTab => self.tab_action(TabAction::Previous),
            Command::Settings => self.open_settings_window(SettingsPage::General),
            Command::CheckForUpdates => self.update_checks.open_window(start_check),
            Command::About => self.about_window = true,
            Command::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Command::SelectAll => select_all(self.tabs.active_mut()),
            Command::ClearSelection => self.clear_selection(),
            Command::Metadata => self.act(Action::OpenMetadata, None),
            Command::Search => {
                if let Some(position) = self.focus_search(ctx) {
                    self.scroll_request = position;
                }
            }
            Command::FilterWindow => {
                if let Some(position) = self.open_filter_window(ctx) {
                    self.scroll_request = position;
                }
            }
            Command::Stars(stars) => self.rate_from_menu(RatingKey::Stars(stars)),
            Command::Reject => self.rate_from_menu(RatingKey::Reject),
            Command::MovePicked => self.move_picked(),
            Command::MoveToSubfolders => self.toggle_move_to_subfolders(),
            Command::UndoMove => self.undo_move(),
            Command::Label(label) => self.rate_from_menu(RatingKey::Label(label)),
            Command::ClearLabel => self.rate_from_menu(RatingKey::ClearLabel),
            Command::RotateLeft => self.rotate(ctx, false),
            Command::RotateRight => self.rotate(ctx, true),
            Command::AdjustCaptureTime => self.open_capture_window(),
            Command::ToggleMode => self.act(Action::ToggleMode, None),
            Command::DeleteToRecycleBin => self.delete_images(),
            Command::DeleteRejected => self.delete_rejected(),
            Command::OpenIn(index) => self.open_in(usize::from(index)),
            // The Settings window opens on its page "External Programs", where a program is added
            // (ADR 0019 §2.2, E-Q3; its pages, U10b-Q6, T278).
            Command::OpenInAnother => self.open_settings_window(SettingsPage::ExternalPrograms),
            Command::ShowInExplorer => self.show_current_in_explorer(),
            Command::ToggleView => match self.tabs.active().map(|tab| tab.mode) {
                Some(ViewMode::Grid) => {
                    self.switch_mode(ViewMode::Loupe);
                }
                Some(ViewMode::Loupe) => self.scroll_request = self.switch_mode(ViewMode::Grid),
                None => {}
            },
            Command::Fit => self.act(Action::Fit, None),
            Command::ToggleZoom => self.act(Action::ToggleZoom, None),
            Command::ZoomIn => self.act(Action::ZoomStep(1), None),
            Command::ZoomOut => self.act(Action::ZoomStep(-1), None),
            Command::ToggleAnchor => self.act(Action::ToggleAnchor, None),
            Command::ClipHighlights => self.toggle_clip_highlights(),
            Command::ClipShadows => self.toggle_clip_shadows(),
            Command::FocusMarking => self.toggle_focus_marking(),
            Command::FocusPoint => self.toggle_focus_point(),
            Command::FineDetails => self.toggle_fine_details(),
            Command::Sharpening => self.toggle_sharpening(),
            Command::Shadows => self.exposure.toggle_shadows(false),
            Command::ExposureBrighter => self.step_exposure(1),
            Command::ExposureDarker => self.step_exposure(-1),
            Command::ResetExposure => self.reset_exposure_steps(),
            Command::AutoExposure => self.exposure.toggle_mode(ExposureMode::Auto, false),
            Command::CameraBrightness => self.exposure.toggle_mode(ExposureMode::Camera, false),
            Command::NextChannel => self.exposure.step_channel(true, false),
            Command::PreviousChannel => self.exposure.step_channel(false, false),
            Command::Channel(channel) => self.exposure.set_channel(channel),
            Command::WhiteBalanceShot => self.exposure.set_white_balance(WbMode::Shot),
            Command::AutoWhiteBalance => self
                .exposure
                .toggle_auto_white_balance(false, &self.last_white_balance.mode),
            Command::WhiteBalanceDaylight => self.exposure.set_white_balance(WbMode::Daylight),
            Command::PickGray => self
                .exposure
                .toggle_pick(false, self.last_white_balance.can_pick),
            Command::WhiteBalancePreset(place) => self
                .exposure
                .set_preset(place, &self.last_white_balance.presets),
            Command::ResetAdjustments => self.reset_adjustments(),
            Command::Compare => self.toggle_compare(),
            Command::HoldImage => self.hold_current_image(),
            Command::SwapImages => self.swap_images(),
            Command::AboveBelow => self.toggle_compare_layout(),
            Command::LockZoom => self.toggle_compare_lock(),
            Command::ShowExport => self.toggle_show_export(),
            Command::ToggleInfo => self.act(Action::ToggleInfo, None),
            Command::ToggleColumns => self.shell_action(ctx, ShellAction::ToggleColumns),
            Command::LeftColumn => self.toggle_column(true),
            Command::Fullscreen => self.shell_action(ctx, ShellAction::ToggleFullscreen),
            Command::ThumbnailButtons => self.toggle_thumbnail_buttons(),
            Command::EditMarks => self.toggle_edit_marks(),
            Command::ExportsAsImages => self.toggle_exports_as_images(),
            Command::Theme(theme) => self.set_theme(ctx, theme),
            Command::Sort(key) => self.set_sort(
                ctx,
                SortOrder {
                    key,
                    ..self.settings.shell.sort
                },
            ),
            Command::SortDescending => self.set_sort(
                ctx,
                SortOrder {
                    descending: !self.settings.shell.sort.descending,
                    ..self.settings.shell.sort
                },
            ),
            Command::ApplyTemplate(index) => {
                let path = self
                    .template_list
                    .borrow()
                    .as_ref()
                    .and_then(|files| files.get(usize::from(index)).cloned());
                if let Some(path) = path {
                    let targets = self.key_targets();
                    self.send_apply_template(path, &targets);
                }
            }
            Command::ApplyTemplateFile => self.apply_template_file(),
        }
    }

    /// Apply Template ▸ Choose File… (ADR 0017 U13-Q27, T303): the targets are taken before the
    /// open dialog opens; the file chosen is read as a listed one is, Cancel does nothing.
    fn apply_template_file(&mut self) {
        let targets = self.key_targets();
        if let Some(path) = template_file_dialog().pick_file() {
            self.send_apply_template(path, &targets);
        }
    }

    /// Sends the template file `path` chosen in Apply Template to the template thread and waits
    /// for it with `targets` (the right-click targets, ADR 0019 E-Q16) less the files without
    /// metadata support (T303). When it cannot be sent, the message box says the reader stopped.
    fn send_apply_template(&mut self, path: PathBuf, targets: &[PathBuf]) {
        let cwd = std::env::current_dir().ok();
        let (targets, left_out) = template_targets(targets, cwd.as_deref());
        match self.template_io.as_mut().map(|io| io.load(path.clone())) {
            Some(Ok(id)) => {
                self.apply_template_wait = Some(ApplyTemplateWait {
                    id,
                    path,
                    targets,
                    left_out,
                    answer: None,
                });
            }
            Some(Err(_)) | None => template_message(
                &template_name(&path),
                &template_text(&TemplateText::LoadStopped {
                    file: file_name_text(&path),
                }),
            ),
        }
    }

    /// Apply Template's answer from the template thread (ADR 0017 U13-Q27, T303), once the
    /// metadata window is closed: a message box when the file could not be read, holds no field,
    /// has a variable that cannot be read, or no target is left; otherwise the question, and on
    /// Apply the template batch, or the message box when a batch or the metadata window's save
    /// started meanwhile.
    fn apply_template_answer(&mut self, wait: ApplyTemplateWait) {
        let Some(answer) = wait.answer else {
            return;
        };
        let name = template_name(&wait.path);
        let read = match answer {
            Ok(read) => read,
            Err(error) => {
                template_message(
                    &name,
                    &load_failed_text(&file_name_text(&wait.path), &error),
                );
                return;
            }
        };
        if read.template.fields.is_empty() {
            template_message(
                &name,
                &template_text(&TemplateText::ApplyNoField { name: name.clone() }),
            );
            return;
        }
        if let Err(error) = read.template.check_variables() {
            template_message(&name, &apply_variables_text(&name, &error));
            return;
        }
        if wait.targets.is_empty() {
            template_message(&name, &template_text(&TemplateText::ApplyNoTarget));
            return;
        }
        let question = TemplateText::ApplyQuestion {
            name: name.clone(),
            images: wait.targets.len(),
            left_out: wait.left_out,
            not_loaded: not_loaded_lines(&read, &[]),
        };
        if !template_question(question, TemplateText::Apply) {
            return;
        }
        if self.metadata.start_template_batch(
            wait.targets,
            read.template,
            &mut self.metadata_worker,
        ) {
            self.template_batch_name = Some(name);
        } else {
            template_message(&name, &template_text(&TemplateText::ApplyBatchRunning));
        }
    }

    /// The status line's part while a template batch runs (ADR 0017 U13-Q27, T303): "Applying the
    /// template {i} of {n} …"; `None` otherwise.
    fn template_batch_status(&self) -> Option<String> {
        self.metadata
            .template_batch_progress()
            .map(|(current, total)| template_text(&TemplateText::Applying { current, total }))
    }

    /// The end of a template batch (ADR 0017 U13-Q27, T303), taken every frame, also while the
    /// metadata window is open: with nothing failed and no notice the status line says it was
    /// applied; otherwise a message box lists the summary and the status line gets the written
    /// count.
    fn finish_template_batch(&mut self) {
        let Some(summary) = self.metadata.take_template_batch_done() else {
            return;
        };
        let name = self.template_batch_name.take().unwrap_or_default();
        match template_batch_report(&name, &summary) {
            TemplateBatchReport::Applied(text) => self.message = Some(text),
            TemplateBatchReport::Listed { lines, message } => {
                self.message = Some(message);
                template_message(&name, &lines.join("\n"));
            }
        }
    }

    /// The status line's part while a capture-time batch runs (ADR 0020 C5-Q6, T389): "Changing
    /// capture times {i} of {n} …"; `None` otherwise.
    fn capture_batch_status(&self) -> Option<String> {
        self.metadata
            .capture_batch_progress()
            .map(|(current, total)| capturing_text(current, total))
    }

    /// The end of a capture-time batch (C5-Q9, T389), taken every frame after the sort kept it
    /// (`follow_sort`), also while another window is open: the status line alone, or the written
    /// count and the summary window, which replaces one still shown. The left-out images go
    /// with it.
    fn finish_capture_batch(&mut self, ctx: &egui::Context) {
        let Some(done) = self.capture_done.take() else {
            return;
        };
        let left_out = self.capture_left_out.take();
        match capture_end(done, left_out) {
            CaptureEnd::Changed(text) => self.message = Some(text),
            CaptureEnd::Summary { message, summary } => {
                self.message = Some(message);
                self.capture_summary = Some(summary);
                self.capture_summary_focus = true;
            }
        }
        // The status line was drawn earlier in this frame; the next one shows the message.
        ctx.request_repaint();
    }

    /// Whether the capture-time summary waits for a delete confirmation already drawn
    /// (C5-Q9, T389): of the two, the one shown first stays. `delete_button` is set when the
    /// confirmation is drawn and cleared when a new one begins.
    fn capture_summary_waits(&self) -> bool {
        summary_waits_for_delete(
            self.capture_summary.is_some(),
            matches!(self.delete, DeleteStep::Confirming(_)),
            self.delete_button.is_some(),
        )
    }

    /// Whether the capture-time summary is shown this frame (C5-Q9, T389): there is one, it does
    /// not wait for a delete confirmation already drawn, and none of the other dialogs
    /// (`other_dialog_open`, written out without the summary itself) is open. A delete
    /// confirmation not yet drawn waits for it.
    fn capture_summary_shown(&self) -> bool {
        self.capture_summary.is_some()
            && !self.capture_summary_waits()
            && self.metadata_window.is_none()
            && self.template_window.is_none()
            && self.filter_window.is_none()
            && self.capture_window.is_none()
            && self.settings_window.is_none()
            && !(self.import_dialog.is_some() && !self.import_hidden)
            && !matches!(self.open, OpenStep::Confirming(_))
    }

    /// The summary of a capture-time batch (C5-Q9, C5-Q10, T389), an `egui::Modal` as the
    /// confirmation of a delete: the written count, the lines of the images that need naming
    /// (refused and failed ones in the error colour), the already right count and the left-out
    /// images, scrolling when long; "Try Again" while an image failed with an error, greyed while
    /// a batch runs, and "OK", focused when the window first appears. Escape, a click outside or
    /// OK closes it; Try Again closes it once its batch has started.
    fn draw_capture_summary(&mut self, ctx: &egui::Context) {
        if !self.capture_summary_shown() {
            return;
        }
        let Some(summary) = &self.capture_summary else {
            return;
        };
        let lines = summary.lines.clone();
        let can_retry = !summary.retry.is_empty();
        let batch_running = self.metadata.batch_running();
        let focus_ok = std::mem::take(&mut self.capture_summary_focus);
        let screen = ctx.content_rect();
        let modal = egui::Modal::new(egui::Id::unique("capture-time-summary")).show(ctx, |ui| {
            ui.set_max_width((screen.width() * 0.9).min(540.0));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.heading(capture_summary_text(CaptureSummaryText::Title));
            ui.add_space(PANEL_ROW_SPACING);
            egui::ScrollArea::vertical()
                .max_height(screen.height() * 0.6)
                .show(ui, |ui| {
                    for line in lines {
                        if line.error {
                            ui.colored_label(ui.visuals().error_fg_color, line.text);
                        } else {
                            ui.label(line.text);
                        }
                    }
                });
            ui.add_space(PANEL_ROW_SPACING);
            ui.horizontal_wrapped(|ui| {
                let retry = can_retry.then(|| {
                    let button = ui
                        .push_id("capture-time-summary-retry", |ui| {
                            ui.add_enabled(
                                !batch_running,
                                egui::Button::new(capture_summary_text(
                                    CaptureSummaryText::TryAgain,
                                )),
                            )
                        })
                        .inner
                        .on_disabled_hover_text(capture_summary_text(
                            CaptureSummaryText::WaitForWrites,
                        ));
                    (button.id, button.clicked())
                });
                let ok = ui
                    .push_id("capture-time-summary-ok", |ui| {
                        ui.button(capture_summary_text(CaptureSummaryText::Ok))
                    })
                    .inner;
                if focus_ok {
                    ok.request_focus();
                }
                (retry, ok.id, ok.clicked())
            })
            .inner
        });
        let (retry, ok_id, ok) = modal.inner;
        self.capture_summary_buttons = std::iter::once(ok_id)
            .chain(retry.map(|(id, _)| id))
            .collect();
        if retry.is_some_and(|(_, clicked)| clicked) {
            let rows = self
                .capture_summary
                .as_ref()
                .map(|summary| summary.retry.clone())
                .unwrap_or_default();
            // The failed images only, each with the change and path it was sent with; the new
            // batch has no left-out images. Refused, the window stays open.
            if self
                .metadata
                .start_capture_batch(rows, &mut self.metadata_worker)
            {
                self.capture_left_out = None;
                self.capture_summary = None;
            }
            ctx.request_repaint();
        } else if ok || modal.should_close() {
            self.capture_summary = None;
        }
    }

    /// A rating item of the Bild menu: `rate`, with the contact sheet scrolled as after its key.
    fn rate_from_menu(&mut self, action: RatingKey) {
        let (scroll, moves) = self.rate(action);
        if let Some(Some(position)) = scroll {
            self.scroll_request = Some(position);
        }
        self.queue_moves(MoveKind::Reject, moves);
    }

    /// The menu bar (ADR 0017 §2.1, U1-Q1): the table `MENUS`, each item with its key.
    /// A choice in Visa ▸ Filter is returned in `filter_choice`. File ▸ "Add to Favourites" (after
    /// "Close Tab", U4-Q3, T135) returns the active tab's folder in `favourite`.
    fn draw_menu_bar(
        &self,
        ui: &mut egui::Ui,
        commands: &mut Vec<Command>,
        filter_choice: &mut Option<FilterMenuChoice>,
        favourite: &mut Option<PathBuf>,
    ) {
        egui::MenuBar::new().ui(ui, |ui| {
            for menu in MENUS {
                ui.menu_button(menu_text(menu.kind), |ui| {
                    for entry in menu.entries {
                        match entry {
                            MenuEntry::Item(_)
                            | MenuEntry::Separator
                            | MenuEntry::Submenu(..)
                            | MenuEntry::ExternalPrograms => {
                                self.menu_entry(ui, *entry, commands);
                                if matches!(
                                    entry,
                                    MenuEntry::Item(item) if item.command == Command::CloseTab
                                ) {
                                    let folder =
                                        self.tabs.active().and_then(|tab| tab.folder.clone());
                                    let button = egui::Button::new(library_text(
                                        LibraryText::AddToFavourites,
                                    ));
                                    if ui.add_enabled(folder.is_some(), button).clicked() {
                                        *favourite = folder;
                                    }
                                }
                            }
                            MenuEntry::Sort => {
                                ui.menu_button(shell_text(ShellText::SortMenu), |ui| {
                                    for key in SORT_KEYS {
                                        let item = MenuItem {
                                            command: Command::Sort(key),
                                            key: None,
                                        };
                                        self.menu_item(ui, item, commands);
                                    }
                                    ui.separator();
                                    let item = MenuItem {
                                        command: Command::SortDescending,
                                        key: None,
                                    };
                                    self.menu_item(ui, item, commands);
                                });
                            }
                            MenuEntry::Filter => {
                                let has_tab = self.tabs.active().is_some();
                                ui.add_enabled_ui(has_tab, |ui| {
                                    ui.menu_button(shell_text(ShellText::FilterMenu), |ui| {
                                        if let Some(filter) = self.filter_menu(ui) {
                                            *filter_choice = Some(filter);
                                        }
                                    });
                                });
                            }
                            // Only the right-click menu has Apply Template (U13-Q8, T303).
                            MenuEntry::Templates => {}
                            MenuEntry::PreviewWhiteBalance => {}
                        }
                    }
                });
            }
        });
    }

    /// One entry of the menu bar or of the right-click menu on images (ADR 0019 §2.9, T221): an
    /// item, a separator, a submenu or the external programs, drawn the same in both menus.
    fn menu_entry(&self, ui: &mut egui::Ui, entry: MenuEntry, commands: &mut Vec<Command>) {
        match entry {
            MenuEntry::Item(item) => self.menu_item(ui, item, commands),
            MenuEntry::Separator => {
                ui.separator();
            }
            MenuEntry::Submenu(kind, items) => {
                // The View menu's White Balance opens with its items greyed, as Exposure and
                // Channel do; the presets are the preview's current image's, listed only there.
                ui.menu_button(submenu_text(kind), |ui| {
                    for item in items {
                        self.menu_item(ui, *item, commands);
                    }
                    if kind == SubmenuKind::WhiteBalance && self.in_preview() {
                        self.white_balance_presets(ui, commands);
                    }
                });
            }
            MenuEntry::ExternalPrograms => self.external_programs_menu(ui, commands),
            MenuEntry::Templates => self.templates_menu(ui, commands),
            // The menu bar draws the filter and the sort itself; the right-click menu has neither.
            MenuEntry::Filter | MenuEntry::Sort | MenuEntry::PreviewWhiteBalance => {}
        }
    }

    /// List the current side's white balance presets after the fixed choices.
    fn white_balance_presets(&self, ui: &mut egui::Ui, commands: &mut Vec<Command>) {
        let presets = &self.last_white_balance.presets;
        if !presets.is_empty() {
            ui.separator();
        }
        for (index, preset) in presets.iter().enumerate() {
            let Ok(place) = u8::try_from(index) else {
                break;
            };
            let command = Command::WhiteBalancePreset(place);
            let button = egui::Button::new(preset.name.as_str())
                .selected(self.command_checked(command) == Some(true));
            if ui
                .add_enabled(self.command_enabled(command), button)
                .clicked()
            {
                commands.push(command);
            }
        }
    }

    /// The right-click menu's submenu Apply Template (ADR 0017 U13-Q8, U13-Q26, U13-Q27, T303):
    /// the templates folder's files by name without `.xmp`, read once per opening of the menu,
    /// then a separator and Choose File…; with no file only Choose File…. Every item is greyed
    /// while its commands are not enabled.
    fn templates_menu(&self, ui: &mut egui::Ui, commands: &mut Vec<Command>) {
        let enabled = self.command_enabled(Command::ApplyTemplateFile);
        ui.menu_button(shell_text(ShellText::ApplyTemplate), |ui| {
            let mut list = self.template_list.borrow_mut();
            let files = list.get_or_insert_with(|| {
                std::env::var_os("LOCALAPPDATA")
                    .map(|data| template_files(&templates_folder(Path::new(&data))))
                    .unwrap_or_default()
            });
            for (index, path) in files.iter().enumerate() {
                let Ok(number) = u16::try_from(index) else {
                    break;
                };
                if ui
                    .add_enabled(enabled, egui::Button::new(template_name(path)))
                    .clicked()
                {
                    commands.push(Command::ApplyTemplate(number));
                }
            }
            if !files.is_empty() {
                ui.separator();
            }
            let choose = egui::Button::new(command_text(Command::ApplyTemplateFile));
            if ui.add_enabled(enabled, choose).clicked() {
                commands.push(Command::ApplyTemplateFile);
            }
        });
    }

    /// The right-click menu on an image in the contact sheet or the preview (ADR 0019 §2.9,
    /// E-Q17, E-Q18): every entry of `IMAGE_CONTEXT_MENU`, with the menu bar's texts, keys and
    /// greying. Its commands go into the frame's `commands`, as the menu bar's do; the popup
    /// closes by itself after a click. White Balance is drawn only in the preview.
    fn image_context_menu(&self, ui: &mut egui::Ui, commands: &mut Vec<Command>) {
        for entry in image_context_entries(self.in_preview()) {
            self.menu_entry(ui, entry, commands);
        }
    }

    /// Image ▸ the external programs (ADR 0019 §2.2, E-Q3, E-Q9, T202): with an empty list "Open
    /// in Another Program…" with the key map's key of Open in (Ctrl+E by default, T280) on its
    /// right; otherwise "Open in {name}" per program in the list's order, the first with that key,
    /// greyed while its command is not enabled or its
    /// path is not a file (checked only while the menu is open).
    fn external_programs_menu(&self, ui: &mut egui::Ui, commands: &mut Vec<Command>) {
        let programs = &self.settings.external_programs;
        let key_of =
            |command| menu_key(MenuItem { command, key: None }, &self.key_map).map(key_text);
        if programs.is_empty() {
            let mut button = egui::Button::new(open_in_another_text());
            if let Some(key) = key_of(Command::OpenInAnother) {
                button = button.shortcut_text(key);
            }
            if ui
                .add_enabled(self.command_enabled(Command::OpenInAnother), button)
                .clicked()
            {
                commands.push(Command::OpenInAnother);
            }
            return;
        }
        for (index, program) in programs.iter().enumerate() {
            // At most `MAX_EXTERNAL_PROGRAMS` (5) programs, so this never fails.
            let Ok(number) = u8::try_from(index) else {
                continue;
            };
            let command = Command::OpenIn(number);
            let mut button = egui::Button::new(open_in_text(&program.name));
            // Only the first program's item has a key (`OpenIn(0)`).
            if let Some(key) = key_of(command) {
                button = button.shortcut_text(key);
            }
            let enabled = self.command_enabled(command) && program.path.is_file();
            if ui.add_enabled(enabled, button).clicked() {
                commands.push(command);
            }
        }
    }

    /// One menu item: its text, its key on the right, checked when it is a check or radio item
    /// that is on, disabled where it does nothing.
    fn menu_item(&self, ui: &mut egui::Ui, item: MenuItem, commands: &mut Vec<Command>) {
        let mut button = egui::Button::new(command_text(item.command));
        if let Some(key) = menu_key(item, &self.key_map) {
            button = button.shortcut_text(key_text(key));
        }
        if let Some(on) = self.command_checked(item.command) {
            button = button.selected(on);
        }
        if ui
            .add_enabled(self.command_enabled(item.command), button)
            .clicked()
        {
            commands.push(item.command);
        }
    }

    /// Visa ▸ Filter: "Visa alla", then the command bar's three lists as radio items (the
    /// condition only for a number of stars) and the label check boxes (ADR 0014 §5.2).
    fn filter_menu(&self, ui: &mut egui::Ui) -> Option<FilterMenuChoice> {
        let filter = self.tabs.active().map(|tab| tab.filter)?;
        if ui.button(shell_text(ShellText::ShowAll)).clicked() {
            return Some(FilterMenuChoice::ShowAll);
        }
        let command = Command::FilterWindow;
        let mut button = egui::Button::new(command_text(command));
        if let Some(key) = menu_key(MenuItem { command, key: None }, &self.key_map) {
            button = button.shortcut_text(key_text(key));
        }
        if ui.add(button).clicked() {
            return Some(FilterMenuChoice::Window);
        }
        let mut chosen = None;
        ui.separator();
        let counts_stars = matches!(filter.stars, StarFilter::Stars(_));
        ui.add_enabled_ui(counts_stars, |ui| {
            for condition in STAR_CONDITIONS {
                if with_field_border(ui, |ui| {
                    ui.radio(
                        filter.condition == condition,
                        star_condition_text(condition),
                    )
                })
                .clicked()
                {
                    chosen = Some(Filter {
                        condition,
                        ..filter
                    });
                }
            }
        });
        ui.separator();
        for stars in STAR_FILTERS {
            if with_field_border(ui, |ui| {
                ui.radio(filter.stars == stars, star_filter_text(stars))
            })
            .clicked()
            {
                chosen = Some(Filter { stars, ..filter });
            }
        }
        ui.separator();
        let all = LabelFilter::all();
        if with_field_border(ui, |ui| {
            ui.radio(filter.label.is_all(), label_filter_text(&all))
        })
        .clicked()
        {
            chosen = Some(Filter {
                label: all,
                ..filter
            });
        }
        for choice in LABEL_CHOICES {
            let mut ticked = filter.label.contains(choice);
            if with_field_border(ui, |ui| ui.checkbox(&mut ticked, label_choice_text(choice)))
                .changed()
            {
                let mut label = filter.label;
                label.toggle(choice);
                chosen = Some(Filter { label, ..filter });
            }
        }
        chosen.map(FilterMenuChoice::Filter)
    }

    /// The search box of the command bar (S3-Q1, S3-Q9): the delayed apply, Enter, Escape, the
    /// focus asked for by Ctrl+F, and the accent outline while the tab's search is active.
    fn draw_search_box(&mut self, ui: &mut egui::Ui, accent: egui::Color32) {
        let response = with_field_border(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.search_edit)
                    .id_salt("quick-search")
                    .desired_width(160.0)
                    .hint_text(shell_text(ShellText::SearchHint)),
            )
        });
        if !ui.is_enabled() {
            return;
        }
        if response.changed() {
            self.search_edited_at = Some(Instant::now());
        }
        let (enter, escape) = if response.lost_focus() {
            ui.input(|input| {
                (
                    input.key_pressed(egui::Key::Enter),
                    input.key_pressed(egui::Key::Escape),
                )
            })
        } else {
            (false, false)
        };
        self.search_took_key = enter || escape;
        if self.search_took_key {
            if escape {
                self.search_edit.clear();
            }
            self.apply_search_when_due(ui.ctx(), self.search_took_key);
            response.surrender_focus();
            if enter {
                self.scroll_request = self.tabs.active().and_then(Tab::position);
            }
        }
        if std::mem::take(&mut self.search_focus_wanted) {
            let mut state =
                egui::text_edit::TextEditState::load(ui.ctx(), response.id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::select_all_str(
                    &self.search_edit,
                )));
            state.store(ui.ctx(), response.id);
            response.request_focus();
        }
        if !response.has_focus()
            && self
                .tabs
                .active()
                .is_some_and(|tab| tab.meta_filter.is_active())
        {
            ui.painter().rect_stroke(
                response.rect,
                ui.visuals().widgets.inactive.corner_radius,
                egui::Stroke::new(1.5, accent),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// The command bar (ADR 0017 §2.1, T109): "Importera…", "Öppna mapp…", the active tab's
    /// filter (ADR 0014 §5.2, amendment 1) and the thumbnail size.
    fn draw_command_bar(&mut self, ui: &mut egui::Ui, commands: &mut Vec<Command>) {
        let accent = palette(self.settings.shell.theme).accent;
        let tab_filter = self.tabs.active().map(|tab| tab.filter);
        let mut new_filter = None;
        ui.horizontal_wrapped(|ui| {
            for command in [Command::Import, Command::OpenFolder] {
                if ui.button(command_text(command)).clicked() {
                    commands.push(command);
                }
            }
            ui.separator();
            ui.add_enabled_ui(tab_filter.is_some(), |ui| {
                let filter = tab_filter.unwrap_or_default();
                // The condition applies only to a number of stars; it keeps its value while
                // disabled.
                let counts_stars = matches!(filter.stars, StarFilter::Stars(_));
                let condition = ui
                    .add_enabled_ui(counts_stars, |ui| {
                        filter_combo(
                            ui,
                            "star-condition",
                            filter.condition,
                            &STAR_CONDITIONS,
                            star_condition_text,
                            counts_stars,
                            Some(CONDITION_COMBO_WIDTH),
                            accent,
                        )
                    })
                    .inner;
                if let Some(condition) = condition {
                    new_filter = Some(Filter {
                        condition,
                        ..filter
                    });
                }
                if let Some(stars) = filter_combo(
                    ui,
                    "star-filter",
                    filter.stars,
                    &STAR_FILTERS,
                    star_filter_text,
                    filter.stars != StarFilter::All,
                    None,
                    accent,
                ) {
                    new_filter = Some(Filter { stars, ..filter });
                }
                if let Some(label) = label_combo(ui, "label-filter", filter.label, accent) {
                    new_filter = Some(Filter { label, ..filter });
                }
                self.draw_search_box(ui, accent);
                let count = self
                    .tabs
                    .active()
                    .map_or(0, |tab| tab.meta_filter.condition_count());
                let mut button = egui::Button::new(filter_button_text(count));
                if count != 0 {
                    button = button.stroke(egui::Stroke::new(1.5, accent));
                }
                if ui.add(button).clicked() {
                    commands.push(Command::FilterWindow);
                }
            });
            ui.separator();
            // The sort order of every tab (ADR 0017 U14-Q7, T138): the key and the direction.
            let sort = self.settings.shell.sort;
            egui::ComboBox::from_id_salt("sort-key")
                .selected_text(sort_button_text(sort.key))
                .show_ui(ui, |ui| {
                    for key in SORT_KEYS {
                        if ui
                            .selectable_label(sort.key == key, sort_key_text(key))
                            .clicked()
                        {
                            commands.push(Command::Sort(key));
                        }
                    }
                });
            if ui
                .button(sort_direction_text(sort.descending))
                .on_hover_text(sort_direction_hover(sort.descending))
                .clicked()
            {
                commands.push(Command::SortDescending);
            }
            ui.separator();
            let slider = ui.add(
                egui::Slider::new(
                    &mut self.thumb_size,
                    MIN_THUMBNAIL_SIZE..=MAX_THUMBNAIL_SIZE,
                )
                .text(shell_text(ShellText::ThumbnailSize))
                .show_value(true),
            );
            // The slider does not keep the keyboard: arrows move in the contact sheet (§4.5).
            if slider.has_focus() && !slider.dragged() {
                slider.surrender_focus();
            }
            self.thumb_size = clamp_thumbnail_size(self.thumb_size);
        });
        if let Some(filter) = new_filter {
            self.apply_filter(ui.ctx(), filter);
        }
    }

    /// The status bar (ADR 0017 §2.1, T109): the RAW/JPEG control in the loupe (G4) and the
    /// line of the last frame, followed in the main window by any startup update notice (T432).
    /// The controls are disabled while a dialog holds the program.
    fn draw_status_bar(
        &self,
        ui: &mut egui::Ui,
        blocked: bool,
        commands: &mut Vec<Command>,
        notice_click: Option<&mut Option<NoticeClick>>,
    ) {
        ui.horizontal_wrapped(|ui| {
            if let Some(mode) = &self.status_bar.mode
                && ui
                    .add_enabled(!blocked, egui::Button::new(mode.as_str()))
                    .clicked()
            {
                commands.push(Command::ToggleMode);
            }
            if let Some(sharpen) = &self.status_bar.sharpen
                && ui
                    .add_enabled(
                        !blocked,
                        egui::Button::new(sharpen.text.as_str()).selected(sharpen.on),
                    )
                    .on_hover_text(sharpen.hover.as_str())
                    .clicked()
            {
                commands.push(Command::Sharpening);
            }
            if let Some(buttons) = &self.status_bar.exposure {
                let controls = [
                    (ExposureButton::Darker, Command::ExposureDarker, false),
                    (ExposureButton::Auto, Command::AutoExposure, buttons.auto_on),
                    (ExposureButton::Brighter, Command::ExposureBrighter, false),
                ];
                for ((button, command, selected), hover) in
                    controls.into_iter().zip(&buttons.hovers)
                {
                    if ui
                        .add_enabled(
                            !blocked && buttons.enabled,
                            egui::Button::new(exposure_button_label(button)).selected(selected),
                        )
                        .on_hover_text(hover.as_str())
                        .on_disabled_hover_text(hover.as_str())
                        .clicked()
                    {
                        commands.push(command);
                    }
                }
            }
            ui.label(egui::RichText::new(&self.status_bar.line).size(STATUS_TEXT_SIZE));
            if let (Some(click), Some(notice)) = (notice_click, self.update_checks.notice()) {
                ui.label(
                    egui::RichText::new(update_text(UpdateText::Notice {
                        latest: &version_text(notice.latest),
                    }))
                    .size(STATUS_TEXT_SIZE),
                );
                if ui
                    .add_enabled(
                        !blocked,
                        egui::Link::new(update_text(UpdateText::NoticePage)),
                    )
                    .clicked()
                {
                    *click = Some(NoticeClick::OpenPage);
                }
                if ui
                    .add_enabled(
                        !blocked,
                        egui::Button::new(update_text(UpdateText::HideNotice)).small(),
                    )
                    .on_hover_text(update_text(UpdateText::HideNoticeHover))
                    .clicked()
                {
                    *click = Some(NoticeClick::Hide);
                }
            }
        });
    }

    /// Does what was clicked in the library, a folder tab's right-click menu or File ▸ "Add to
    /// Favourites" (U4, T135). A changed list is saved at once; a section's state at exit, as the
    /// other sections'.
    fn library_action(&mut self, action: LibraryAction) {
        match action {
            LibraryAction::Open(folder) => {
                // As Ctrl+O (U4-Q6): not while a dialog holds the program.
                if !self.dialog_open() {
                    self.open(&folder, true);
                    // A folder that turned out to be gone is greyed now.
                    self.library.favourites.check_folders();
                    self.library.recent.check_folders();
                }
            }
            LibraryAction::Toggle(path) => {
                self.library.toggle(&path);
            }
            LibraryAction::AddFavourite(folder) => {
                if self.library.favourites.add(folder) {
                    self.save_library();
                }
            }
            LibraryAction::RemoveFavourite(folder) => {
                if self.library.favourites.remove(&folder) {
                    self.save_library();
                }
            }
            LibraryAction::ClearRecent => {
                self.library.recent.clear();
                self.save_library();
            }
            LibraryAction::Refresh => self.library.refresh(&read_drives()),
            LibraryAction::ToggleSection(section) => {
                let shell = &mut self.settings.shell;
                let state = match section {
                    LibrarySection::Folders => &mut shell.library_folders,
                    LibrarySection::Favourites => &mut shell.library_favourites,
                    LibrarySection::Recent => &mut shell.library_recent,
                };
                *state = state.toggled();
            }
        }
    }

    /// Does what was clicked in the Tasks area (U5, T140).
    fn task_action(&mut self, action: TaskAction) {
        match action {
            TaskAction::ToggleSection => {
                let state = &mut self.settings.shell.library_tasks;
                *state = state.toggled();
            }
            // The import dialog again (U5-Q2): the running or finished import's, or a new one
            // when it was closed.
            TaskAction::ShowImport => self.open_import(),
            // As the dialog's Cancel, without a question (U5-Q3): the files copied so far stay.
            TaskAction::Stop => {
                if self
                    .import_dialog
                    .as_ref()
                    .is_some_and(ImportDialog::cancel)
                {
                    self.import_worker.cancel();
                }
            }
            TaskAction::DismissImport => self.tasks.dismiss_import(),
            TaskAction::ClearErrors => self.tasks.clear_errors(),
        }
    }

    /// The side columns (ADR 0017 §2.1, U1-Q3, T109): each resizable between the minimum and 40 %
    /// of the window, collapsible to a strip with its open button, and both hidden with the hide
    /// key. The right one is the inspector (U2, T110); the left one is the library (U4, T135)
    /// and, under it, the Tasks area (U5, T140).
    fn draw_columns(&mut self, ui: &mut egui::Ui) {
        let shell = self.settings.shell.clone();
        if shell.columns_hidden {
            return;
        }
        let window_width = ui.ctx().content_rect().width();
        let (min, max) = column_width_range(window_width);
        let pending = pending_writes(
            self.metadata.pending_rating_writes(),
            self.metadata.pending_rotation_writes(),
            self.metadata.batch_progress(),
            self.metadata.editor_saving(),
        );
        match shell.left_column {
            ColumnState::Open => {
                // The library (U4, T135): what was clicked is done after the column is drawn.
                let mut library_actions = Vec::new();
                let mut task_actions = Vec::new();
                let active_folder = self
                    .tabs
                    .active()
                    .and_then(|tab| tab.folder.as_deref())
                    .map(folder_key);
                let library = &self.library;
                let tasks = &self.tasks;
                let refresh_hover =
                    refresh_hover_text(self.key_map.first_key(KeyAction::ReloadFolder));
                let shown = egui::Panel::left("left-column")
                    .resizable(true)
                    .default_size(clamp_column_width(
                        shell.left_column_width as f32,
                        window_width,
                    ))
                    .size_range(min..=max)
                    .show(ui, |ui| {
                        let collapse =
                            column_header(ui, ShellText::Library, ShellText::CollapseLeft);
                        draw_library(
                            ui,
                            library,
                            &shell,
                            active_folder.as_deref(),
                            &refresh_hover,
                            &mut library_actions,
                            &mut self.library_has_focus,
                        );
                        ui.add_space(PANEL_ROW_SPACING * 2.0);
                        draw_tasks(
                            ui,
                            tasks,
                            &shell,
                            &pending,
                            &mut task_actions,
                            &mut self.library_has_focus,
                        );
                        collapse
                    });
                // Reload Folder's keys (F5 by default) while the library has the pointer read the
                // drives again (U4-Q1); exactly, so a key with another modifier does not (T280).
                let ctx = ui.ctx().clone();
                let pointer_in_column = ctx
                    .pointer_hover_pos()
                    .is_some_and(|pos| shown.response.rect.contains(pos));
                let reload_keys = self.key_map.keys(KeyAction::ReloadFolder);
                let reload_pressed = ctx.input(|input| {
                    input.events.iter().any(|event| {
                        matches!(
                            event,
                            egui::Event::Key {
                                key,
                                pressed: true,
                                modifiers,
                                ..
                            } if reload_keys.contains(&Some(KeyChord {
                                key: *key,
                                ctrl: modifiers.ctrl || modifiers.command,
                                shift: modifiers.shift,
                                alt: modifiers.alt,
                            }))
                        )
                    })
                });
                if self.capture_window.is_none()
                    && pointer_in_column
                    && !ctx.egui_wants_keyboard_input()
                    && reload_pressed
                {
                    library_actions.push(LibraryAction::Refresh);
                    // The central area is drawn after this column: its key loop leaves this F5
                    // to the library (T242).
                    self.library_took_f5 = true;
                }
                self.settings.shell.left_column_width =
                    shown.response.rect.width().round().max(0.0) as u32;
                if shown.inner {
                    self.settings.shell.left_column = ColumnState::Collapsed;
                }
                for action in library_actions {
                    self.library_action(action);
                }
                for action in task_actions {
                    self.task_action(action);
                }
            }
            ColumnState::Collapsed => {
                if collapsed_column(ui, "left-column-collapsed", true) {
                    self.settings.shell.left_column = ColumnState::Open;
                }
            }
        }
        match shell.right_column {
            ColumnState::Open => {
                // The inspector (ADR 0017 §2.1, T110): the current image's file name, then Info,
                // Edits (T416), Metadata, All Camera Data (T371) and Histogram (T142) in one
                // scroll area.
                let cwd = std::env::current_dir().ok();
                let image = inspector_subject(self.tabs.active(), cwd.as_deref());
                let edits = if self.profiles_active() {
                    image.as_deref().map(|path| self.image_edits(path))
                } else {
                    None
                };
                // The inspector's own statistics, the preview's included (U7c-Q1, T144).
                let histogram = image.as_deref().map_or(HistogramPanel::Reading, |image| {
                    self.histograms.shown(
                        image,
                        self.display_mode,
                        self.settings.shell.histogram_scale,
                    )
                });
                let (exif, metadata) = (&self.exif, &self.metadata);
                let mut toggled = [false; 5];
                let shown = egui::Panel::right("right-column")
                    .resizable(true)
                    .default_size(clamp_column_width(
                        shell.right_column_width as f32,
                        window_width,
                    ))
                    .size_range(min..=max)
                    .show(ui, |ui| {
                        let collapse =
                            column_header(ui, ShellText::Inspector, ShellText::CollapseRight);
                        egui::ScrollArea::vertical()
                            .id_salt("inspector-scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                toggled = draw_inspector(
                                    ui,
                                    image.as_deref(),
                                    &shell,
                                    exif,
                                    metadata,
                                    edits.as_deref(),
                                    &histogram,
                                    &mut self.inspector_camera_view,
                                    &mut self.search_took_key,
                                    &mut self.library_has_focus,
                                );
                            });
                        collapse
                    });
                self.settings.shell.right_column_width =
                    shown.response.rect.width().round().max(0.0) as u32;
                if shown.inner {
                    self.settings.shell.right_column = ColumnState::Collapsed;
                }
                let sections = &mut self.settings.shell;
                let [info, edits, metadata, camera_data, histogram] = toggled;
                if info {
                    sections.inspector_info = sections.inspector_info.toggled();
                }
                if edits {
                    sections.inspector_edits = sections.inspector_edits.toggled();
                }
                if metadata {
                    sections.inspector_metadata = sections.inspector_metadata.toggled();
                }
                if camera_data {
                    sections.inspector_camera_data = sections.inspector_camera_data.toggled();
                }
                if histogram {
                    sections.inspector_histogram = sections.inspector_histogram.toggled();
                }
            }
            ColumnState::Collapsed => {
                if collapsed_column(ui, "right-column-collapsed", false) {
                    self.settings.shell.right_column = ColumnState::Open;
                }
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui, commands: &mut Vec<Command>) {
        let ctx = ui.ctx().clone();
        let failures = self.metadata.poll(&mut self.metadata_worker);
        // The embedded orientations read for turns that waited for them (T237).
        self.follow_embedded_reads(&ctx);
        // The XMP orientations read with the ratings, and the turns, go to the view and the
        // thumbnails (T232, T237).
        self.follow_orientations();
        self.follow_capture_reads();
        self.follow_capture_answers();
        // A kept histogram follows RawStride's own metadata writes of its file (U7c-Q7, T145).
        // RawStride's own write of a file another program added renews its stamp, so the write
        // does not make its thumbnail anew; a cell read while the safe write had renamed the
        // file away is made anew (T255). A failed write left the file as it was.
        let cwd = std::env::current_dir().ok();
        for written in self.metadata.take_written() {
            self.tabs.forget_iptc(cwd.as_deref(), &written.path);
            self.histograms.written(
                &written.path,
                written.succeeded,
                self.histogram_reader.reads(),
            );
            if !written.succeeded {
                continue;
            }
            let Some(kept) = self.added_files.kept_as(&written.path, cwd.as_deref()) else {
                continue;
            };
            self.added_files.restamp(&kept, file_stamp(&written.path));
            let index = self
                .tabs
                .active()
                .and_then(|tab| tab.files.iter().position(|file| *file == kept));
            if let Some(index) = index
                && matches!(self.thumb_grid.state(index), CellState::Failed(_))
            {
                self.thumb_worker.forget_path(&kept);
                self.thumb_grid.forget(index);
                self.added_files.made_anew(&kept);
                ctx.request_repaint();
            }
        }
        // Every failure also goes to the Tasks area's error list (U5-Q5).
        if !failures.is_empty() {
            let now = ClockTime::now();
            for failure in &failures {
                self.tasks.add_error(failure, now);
            }
        }
        if let Some(message) = failures.last() {
            // One line for every failure since the last rating key (ADR 0014 Q6).
            self.message = Some(
                self.metadata
                    .failure_text()
                    .unwrap_or_else(|| message.clone()),
            );
        }
        // The moves to subfolders and their undo follow the answers and are sent (T174).
        self.follow_moves(&ctx);
        // The delete to the Recycle Bin follows its answers and is sent (ADR 0018 B4, T189).
        self.follow_deletes(&ctx);
        // "Open in {name}" starts its program once the images' writes are done (ADR 0019 §2.4,
        // T202).
        self.follow_open(&ctx);
        // A rolled-back write does not refilter (ADR 0014 §2.2; the next move drops the image); the
        // ratings becoming ready does. New files are shown when their ratings are read (T251).
        self.follow_unread();
        self.refilter_when_ratings_change();
        self.follow_hidden_exports();
        // The sort order follows its keys as they are read (U14-Q4, T138).
        self.follow_sort(&ctx);
        self.follow_filter_values(&ctx);
        // A folder or a file dropped on the window opens in a new tab (owner decision 2026-11-08,
        // ADR 0010 Q3). An empty active tab is filled instead, and an already open folder is
        // activated (GR12). Modifier keys are not used: Windows does not report them reliably
        // while dragging from Explorer.
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .find(|p| !p.as_os_str().is_empty())
        });
        // Not while the metadata window holds the program (D16): its image must not change. A drop
        // on the preview closes it first, then opens as in the contact sheet (T111).
        if let Some(path) = dropped
            && self.metadata_window.is_none()
            && self.filter_window.is_none()
            && self.capture_window.is_none()
            && !matches!(self.delete, DeleteStep::Confirming(_))
            && !matches!(self.open, OpenStep::Confirming(_))
            && self.capture_summary.is_none()
        {
            if self.in_preview() {
                self.switch_mode(ViewMode::Grid);
            }
            self.open(&path, true);
        }
        let key_actions: Vec<(egui::Key, bool, bool, bool, bool)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        repeat,
                        ..
                    } => {
                        let ctrl = modifiers.ctrl || modifiers.command;
                        Some((*key, ctrl, modifiers.shift, modifiers.alt, *repeat))
                    }
                    _ => None,
                })
                .collect()
        });
        self.next_status = StatusBar::default();
        let titles = self.tabs.titles();
        let active = self.tabs.active_index();
        let mut selected = None;
        // A folder tab's right-click menu: "Add to Favourites" (U4-Q3, T135).
        let mut favourite = None;
        // The preview shows no folder tabs (U3-Q1, T111).
        let mode_before = self.tabs.active().map(|tab| tab.mode);
        if mode_before != Some(ViewMode::Loupe) {
            let tabs = self.tabs.tabs();
            egui::ScrollArea::horizontal()
                .id_salt("folder-tabs")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (index, title) in titles.iter().enumerate() {
                            let tab = ui.selectable_label(index == active, title);
                            if tab.clicked() {
                                selected = Some(index);
                            }
                            if let Some(folder) = tabs.get(index).and_then(|t| t.folder.as_ref()) {
                                tab.context_menu(|ui| {
                                    if ui
                                        .button(library_text(LibraryText::AddToFavourites))
                                        .clicked()
                                    {
                                        favourite = Some(folder.clone());
                                        ui.close();
                                    }
                                });
                            }
                        }
                    });
                });
        }
        if let Some(folder) = favourite {
            self.library_action(LibraryAction::AddFavourite(folder));
        }
        // The command bar or a menu command may have asked for a scroll (T109).
        let mut scroll_to = self.scroll_request.take();
        if let Some(index) = selected
            && index != self.tabs.active_index()
            && self.tabs.activate(index)
        {
            self.load_activated_tab();
        }
        let full = ui.available_rect_before_wrap();
        let import_status = self.hidden_import_status();
        // The status line is its own panel now (T109): the image area is the whole central area.
        let rect = full;
        let ppp = ctx.pixels_per_point();
        // The zoom keys act on the current image (U6-Q8): while comparing, around the pointer
        // only when it is on the current side. While locked, the held side follows it below
        // (T154).
        let key_rect = self
            .compare_sides(rect)
            .map_or(rect, |(_, current)| current);
        let key_anchor = self.anchor(ctx.input(|input| input.pointer.hover_pos()), key_rect, ppp);
        let mut dialog_consumes_keys = self.import_dialog.is_some() && !self.import_hidden;
        let mut start_import = false;
        let search_took_key = std::mem::take(&mut self.search_took_key);
        for (key, ctrl, shift, alt, repeat) in key_actions {
            if let Some(window) = &mut self.capture_window {
                if key == egui::Key::Escape {
                    window.escape = true;
                }
                // The widgets take their own keys; none go to the tab or image.
                continue;
            }
            if let Some(window) = &mut self.filter_window {
                // An open combo box takes Escape through egui's popup handling.
                if key == egui::Key::Escape && !ctrl && !alt && !egui::Popup::is_any_open(&ctx) {
                    window.escape = true;
                }
                continue;
            }
            // The confirmation of a delete takes every key while it is shown (T189 point 4):
            // Escape cancels, Enter cancels unless the Delete button has the focus (then egui
            // clicks it), every other key does nothing.
            if self.delete_window_shown() {
                let delete_focused = self
                    .delete_button
                    .is_some_and(|id| ctx.memory(|memory| memory.has_focus(id)));
                if key == egui::Key::Escape || (key == egui::Key::Enter && !delete_focused) {
                    self.delete_idle();
                }
                continue;
            }
            // The question of "Open in {name}" above 100 images takes every key while it is shown
            // (ADR 0019 §2.5, T202), as the delete's confirmation: Escape cancels, Enter cancels
            // unless the Open button has the focus (then egui clicks it), every other key does
            // nothing.
            if self.open_window_shown() {
                let open_focused = self
                    .open_button
                    .is_some_and(|id| ctx.memory(|memory| memory.has_focus(id)));
                if key == egui::Key::Escape || (key == egui::Key::Enter && !open_focused) {
                    self.open_cancelled();
                }
                continue;
            }
            // The summary of a capture-time batch takes every key while it is shown (T389), as the
            // delete's confirmation: Escape closes it, Enter presses the focused button (egui
            // clicks it) or closes it when neither has the focus, every other key does nothing.
            if self.capture_summary_shown() {
                let button_focused = self
                    .capture_summary_buttons
                    .iter()
                    .any(|id| ctx.memory(|memory| memory.has_focus(*id)));
                if key == egui::Key::Escape || (key == egui::Key::Enter && !button_focused) {
                    self.capture_summary = None;
                }
                continue;
            }
            // The template window is modal (T293 point 4): every key goes to it, so neither an
            // import dialog behind it nor the program gets one. Escape closes an open "▼" list
            // first, otherwise it is the window's Close.
            if let Some(window) = &mut self.template_window {
                if key == egui::Key::Escape && !ctrl && !alt {
                    if window.value_list.is_some() {
                        window.value_list_escape = true;
                    } else {
                        window.escape = true;
                    }
                }
                continue;
            }
            // The metadata window is modal (D16, T107): no key reaches the loupe, the contact
            // sheet or the tabs, and keys typed into its fields reach nothing else. Escape is its
            // "Avbryt"; Enter does not press OK.
            if let Some(window) = &mut self.metadata_window {
                if key == egui::Key::Escape && !ctrl && !alt {
                    // An open "▼" list takes Escape; the window's own Escape is not done (T141).
                    if window.value_list.is_some() {
                        window.value_list_escape = true;
                    } else {
                        window.escape = true;
                    }
                }
                continue;
            }
            if dialog_consumes_keys {
                match dialog_key_action(key, ctrl, alt) {
                    Some(DialogKey::Close)
                        if self
                            .import_dialog
                            .as_ref()
                            .is_some_and(ImportDialog::can_close) =>
                    {
                        self.close_import();
                    }
                    Some(DialogKey::Start) => start_import = true,
                    _ => {}
                }
                continue;
            }
            // While the Settings window is open no key of the key map and no fixed key acts
            // (ADR 0017 U8, T280): the window's own fields and buttons take the keys.
            if self.settings_window.is_some() {
                continue;
            }
            let in_preview = self.in_preview();
            let view = if in_preview {
                KeyView::Preview
            } else {
                KeyView::Sheet
            };
            let chord = KeyChord {
                key,
                ctrl,
                shift,
                alt,
            };
            let keyboard_taken = search_took_key
                || ctx.egui_wants_keyboard_input()
                || (self.library_has_focus && matches!(key, egui::Key::Enter | egui::Key::Space));
            // The key map first (ADR 0017 §2.4, U8-Q1–U8-Q13, T280): every changeable key is
            // looked up in it, so a key moved away from an action no longer does it. Never while a
            // text field has the keyboard: a key moved to a letter must not act while the user
            // types.
            if let Some(action) = self.key_map.action_of(chord, view) {
                if !keyboard_taken {
                    let done = self.key_map_action(&ctx, action, in_preview, repeat, key_anchor);
                    if let Some(position) = done.scroll_to {
                        scroll_to = position;
                    }
                    if done.import_opened {
                        dialog_consumes_keys = true;
                    }
                }
                continue;
            }
            // Then the fixed keys (U8-Q1, U8-Q2), which no action of the map can take.
            let in_grid = self
                .tabs
                .active()
                .is_some_and(|tab| tab.mode == ViewMode::Grid);
            match fixed_image_key(chord, view, keyboard_taken) {
                Some(FixedKey::NextTab) => self.tab_action(TabAction::Next),
                Some(FixedKey::PreviousTab) => self.tab_action(TabAction::Previous),
                Some(fixed @ (FixedKey::Navigate(nav) | FixedKey::Extend(nav))) if in_grid => {
                    let extend = matches!(fixed, FixedKey::Extend(_));
                    let visible_rows = ((rect.height() / (self.thumb_size as f32 + GRID_SPACING))
                        .floor() as usize)
                        .max(1);
                    self.grid_move(nav, extend, visible_rows);
                    scroll_to = self.tabs.active().and_then(Tab::position);
                }
                Some(FixedKey::OpenPreview) if in_grid => {
                    self.switch_mode(ViewMode::Loupe);
                }
                Some(FixedKey::ClearMarking) if in_grid => self.clear_selection(),
                Some(FixedKey::ClosePreview) => {
                    if key == egui::Key::Escape && self.exposure.picking {
                        self.exposure.pick_event(PickEvent::Escape);
                        ctx.request_repaint();
                    } else if self.compare.is_some() && key == egui::Key::Escape {
                        // Escape closes an open compare first and the current image stays in the
                        // preview (U6-Q11, T153); Enter closes the preview, and the compare with
                        // it (`follow_compare`).
                        self.close_compare();
                        ctx.request_repaint();
                    } else {
                        scroll_to = self.switch_mode(ViewMode::Grid);
                    }
                }
                Some(fixed) => {
                    // The steps and `=` in the preview; `Taken` does nothing (U3-Q1).
                    if let Some(action) = fixed_view_action(fixed)
                        && step_allowed(action, repeat, &self.last_frame_status)
                    {
                        self.act(action, key_anchor);
                    }
                }
                None => {}
            }
        }
        if start_import {
            self.request_import_start();
        }
        self.follow_hidden_exports();
        // The compare closes by itself when its preview, tab or held image is gone (T153); checked
        // here every frame, before anything of it is drawn.
        self.follow_compare();
        // The clipping map is wanted exactly when the preview is shown with an overlay on (T148).
        self.wish_clipping_map();
        // The focus map likewise, with the focus marking on (T168).
        self.wish_focus_map();
        // Fine details likewise, with it on (T314).
        self.wish_fine_details();
        // Sharpening likewise, with it on (T318).
        self.wish_sharpening();
        self.wish_exposure();
        // The preview opened or closed by a key this frame (T111): the next frame draws the new
        // layout, and the contact sheet scrolls to the last shown image there.
        let mode_after = self.tabs.active().map(|tab| tab.mode);
        if mode_after != mode_before {
            if mode_after == Some(ViewMode::Grid) {
                self.scroll_request = scroll_to;
            }
            ui.painter().rect_filled(
                full,
                0.0,
                image_area_from(style_lab_current().as_ref()).background,
            );
            ctx.request_repaint();
            return;
        }
        if self
            .tabs
            .active()
            .is_some_and(|tab| tab.mode == ViewMode::Grid)
        {
            // Ctrl + mouse wheel changes the size by one step per wheel notch. The raw wheel
            // events are used, not `zoom_delta()`, because egui spreads one notch over several
            // frames and each frame would otherwise be a step (owner feedback 2026-11-09).
            let (wheel, pointer) = ctx.input(|input| {
                let wheel: f32 = input
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        egui::Event::MouseWheel {
                            unit,
                            delta,
                            modifiers,
                            ..
                        } if modifiers.ctrl || modifiers.command => Some(match unit {
                            egui::MouseWheelUnit::Line => delta.y,
                            egui::MouseWheelUnit::Point => delta.y / 50.0,
                            egui::MouseWheelUnit::Page => delta.y * 3.0,
                        }),
                        _ => None,
                    })
                    .sum();
                (wheel, input.pointer.hover_pos())
            });
            // These dialogs also block the raw wheel events, which bypass egui's modal layer.
            if self.metadata_window.is_none()
                && self.capture_window.is_none()
                && !self.delete_window_shown()
                && !self.open_window_shown()
                && !self.capture_summary_shown()
                && pointer.is_some_and(|pointer| rect.contains(pointer))
            {
                self.wheel_notches += wheel;
                let steps = take_wheel_steps(&mut self.wheel_notches);
                for _ in 0..steps.unsigned_abs() {
                    self.thumb_size = step_thumbnail_size(self.thumb_size, steps.signum());
                }
            } else {
                self.wheel_notches = 0.0;
            }
            // No clipping marks in the contact sheet: their texture is released (T149), and so
            // the focus marking's (T168).
            self.clip_overlay.release();
            self.second_clip_overlay.release();
            self.focus_overlay.release();
            self.second_focus_overlay.release();
            // The second view core's textures are synced here too (T153): a compare that closed
            // with the preview emptied the core, and its dropped textures are taken back and its
            // views drained. With an empty list and nothing dropped it does nothing.
            let max_side = ctx.input(|i| i.max_texture_side);
            self.second_textures.sync(&ctx, &self.second_core, max_side);
            self.draw_grid(ui, full, rect, scroll_to, commands);
            return;
        }
        // The background first, then the image area (T152): the function draws one view core's
        // image into its rectangle; what belongs to the current image only is kept here.
        ui.painter().rect_filled(
            full,
            0.0,
            image_area_from(style_lab_current().as_ref()).background,
        );
        // The tab's current image comes from the tab, not from `frame.pos`: every step goes through
        // the tab and the core follows it (ADR 0014 §4.4). The total excludes hidden exports.
        let tab = self.tabs.active();
        let total = tab.map_or(0, Tab::shown_total);
        let counts = tab.and_then(|tab| self.tab_search_counts(tab));
        let reading_metadata = counts
            .filter(|counts| counts.done < counts.total)
            .filter(|_| tab.is_some_and(|tab| tab.visible.is_empty()))
            .map(|counts| reading_metadata_text(counts.done, counts.total));
        let cwd = std::env::current_dir().ok();
        let original = self
            .show_export
            .then(|| inspector_subject(tab, cwd.as_deref()))
            .flatten();
        let shown = ImageAreaShown {
            anchor_at_pointer: self.anchor_at_pointer,
            picking: self.exposure.picking,
            choice: ClipChoice {
                highlights: self.settings.shell.clip_highlights,
                shadows: self.settings.shell.clip_shadows,
            },
            focus: self.settings.shell.focus_marking,
            focus_point: self.settings.shell.focus_point,
            mark_colours: self.settings.shell.mark_colours,
            metadata: &self.metadata,
            rating_path: original.as_deref(),
            indicator_after: self.indicator_after,
            message: self.message.as_deref(),
            reading_metadata: reading_metadata.as_deref(),
            total,
            mode_key: self.key_map.first_key(KeyAction::RawJpeg),
            fine_key: self.key_map.first_key(KeyAction::FineDetails),
            sharpen_key: self.key_map.first_key(KeyAction::Sharpening),
            sharpening: self.settings.shell.sharpening,
            exposure_keys: ExposureKeys {
                brighter: self.key_map.first_key(KeyAction::ExposureBrighter),
                darker: self.key_map.first_key(KeyAction::ExposureDarker),
                auto: self.key_map.first_key(KeyAction::AutoExposure),
                camera: self.key_map.first_key(KeyAction::CameraBrightness),
            },
            shadows_key: self.key_map.first_key(KeyAction::Shadows),
            wb_key: self.key_map.first_key(KeyAction::AutoWhiteBalance),
            shadows_amount: self.settings.shell.shadows_amount,
            channel: self.exposure.channel,
            channel_key: self.key_map.first_key(KeyAction::NextChannel),
        };
        // While comparing, the image area is two halves (U6-Q5, T153): the held image left or on
        // top from the second view core, the current image right or below from the first.
        let halves = self.compare_sides(rect);
        let current_rect = halves.map_or(rect, |(_, current)| current);
        // The right-click menu on the image, on both sides of the compare, acting on the current
        // image as the keys do; none while a dialog holds the program (ADR 0019 §2.9, E-Q15,
        // E-Q16, T221).
        let context_menu = !self.dialog_open();
        let (frame, response, line_bottom) = draw_image_area(
            ui,
            &self.core,
            &self.core,
            &mut self.textures,
            &mut self.clip_overlay,
            &mut self.focus_overlay,
            current_rect,
            ui.scope_id().with("image"),
            &shown,
        );
        if self.last_preview_path != frame.path {
            self.exposure.pick_event(PickEvent::ImageChanged);
        }
        self.exposure
            .pick_event(PickEvent::FrameCanPick(frame.white_balance.can_pick));
        let mut held_area = None;
        match (halves, &mut self.compare) {
            (Some((held_rect, _)), Some(open)) => {
                if self.last_preview_path.is_some() && self.last_preview_path != frame.path {
                    self.second_core.reset_exposure_steps();
                }
                // The held side starts as the current one is shown: the display mode when the
                // compare opens and whenever `R` changes it (U6-Q9), the zoom and centre once
                // when it opens and when the held image changes. Unlocked, each side has its
                // own zoom and position after that (U6-Q8, free); locked, the held side is
                // given the current side's zoom and centre whenever they differ from what was
                // sent last (T151's `follow`, T154).
                if open.mode_sent != Some(frame.mode) {
                    self.second_core.set_mode(frame.mode);
                    open.mode_sent = Some(frame.mode);
                }
                let locked = self.settings.shell.compare_locked;
                if let Some((zoom, centre)) =
                    follow(locked, (frame.zoom, frame.centre), open.view_sent)
                {
                    self.second_core.set_view(zoom, centre);
                    open.view_sent = Some((zoom, centre));
                    open.view_pending = false;
                } else if open.view_pending {
                    self.second_core.set_view(frame.zoom, frame.centre);
                    open.view_pending = false;
                }
                // Locked, the mouse on the held side acts on the current side's core, at the same
                // offset in its half (the halves are equal), and the held side follows (T154).
                let held_mouse = if locked {
                    &self.core
                } else {
                    &self.second_core
                };
                let held_original = self
                    .show_export
                    .then(|| metadata_key(open.compare.held(), cwd.as_deref()));
                let held_shown = ImageAreaShown {
                    rating_path: held_original.as_deref(),
                    ..shown
                };
                let (held_frame, held, held_line_bottom) = draw_image_area(
                    ui,
                    &self.second_core,
                    held_mouse,
                    &mut self.second_textures,
                    &mut self.second_clip_overlay,
                    &mut self.second_focus_overlay,
                    held_rect,
                    ui.scope_id().with("held-image"),
                    &held_shown,
                );
                if open.last_held_path != held_frame.path {
                    self.exposure.pick_event(PickEvent::ImageChanged);
                    if open.last_held_path.is_some() {
                        self.core.reset_exposure_steps();
                    }
                }
                open.last_held_path.clone_from(&held_frame.path);
                if open.last_white_balance_mode != held_frame.white_balance.mode {
                    open.last_white_balance_mode
                        .clone_from(&held_frame.white_balance.mode);
                    ui.ctx().request_repaint();
                }
                // The held image's size became known: the view sent before it was clamped without
                // it (T150), so it is sent again at the next frame (T154).
                if !open.held_size_known && held_frame.size.is_some() {
                    open.held_size_known = true;
                    if locked {
                        open.view_sent = None;
                        ui.ctx().request_repaint();
                    }
                }
                // Each side's line at its top (U6-Q10), and the current side's frame.
                paint_side_text(ui, held_rect, &compare_side_text(&held_frame));
                paint_side_text(ui, current_rect, &compare_side_text(&frame));
                ui.painter().rect_stroke(
                    current_rect,
                    0.0,
                    egui::Stroke::new(2.0, MARKED_BLUE),
                    egui::StrokeKind::Inside,
                );
                held_area = Some((held_frame.white_balance.pick, held, held_line_bottom));
            }
            _ => {
                // Outside the compare the second view core holds nothing: its textures are
                // synced as the first's (T152), and it has no clipping or focus marks to keep.
                let max_side = ctx.input(|i| i.max_texture_side);
                self.second_textures.sync(&ctx, &self.second_core, max_side);
                self.second_clip_overlay.release();
                self.second_focus_overlay.release();
            }
        }
        if self.settings.shell.focus_point {
            let current = frame.path.as_deref();
            let held = self
                .compare
                .as_ref()
                .and_then(|open| open.last_held_path.as_deref())
                .filter(|path| Some(*path) != current);
            let paths = [current, held].into_iter().flatten().collect::<Vec<_>>();
            if let Some(wait) = self
                .metadata
                .focus_point_request(&paths, &mut self.metadata_worker)
            {
                ctx.request_repaint_after(wait);
            }
        }
        self.last_frame_status = frame.status.clone();
        self.last_preview_path.clone_from(&frame.path);
        self.last_preview_source = Some(frame.source);
        if self.last_white_balance.mode != frame.white_balance.mode {
            ui.ctx().request_repaint();
        }
        self.last_white_balance.clone_from(&frame.white_balance);
        if context_menu {
            response.context_menu(|ui| self.image_context_menu(ui, commands));
            if let Some((_, held, _)) = &held_area {
                held.context_menu(|ui| self.image_context_menu(ui, commands));
            }
        }
        // Even if the Pick Gray menu item is outside the image, its click toggles the mode.
        if self.exposure.picking
            && !commands.contains(&Command::PickGray)
            && ctx.input(|input| {
                input.pointer.button_clicked(egui::PointerButton::Primary)
                    && input.pointer.interact_pos().is_some_and(|pos| {
                        !current_rect.contains(pos)
                            && !halves.is_some_and(|(held_rect, _)| held_rect.contains(pos))
                    })
            })
        {
            self.exposure.pick_event(PickEvent::OutsideClick);
        }
        let current_pick =
            self.exposure
                .pick_at_click(&self.core, &response, frame.white_balance.pick);
        let held_pick = held_area.as_ref().map(|(pick, response, _)| {
            self.exposure
                .pick_at_click(&self.second_core, response, *pick)
        });
        paint_pick_line(
            ui,
            current_rect,
            line_bottom,
            self.exposure.picking,
            current_pick,
        );
        if let (Some((_, held, bottom)), Some(pick)) = (&held_area, held_pick) {
            paint_pick_line(ui, held.rect, *bottom, self.exposure.picking, pick);
        }
        self.last_exposure_steps = frame.exposure.steps;
        self.last_zoom = Some((frame.zoom, frame.scale));
        // The clipping state, for the preview column's Clipping section (T148).
        self.last_clipping = frame.clipping.clone();
        // The statistics of the shown image, for the Histogram sections (T142); the path as
        // `inspector_subject` resolves it, so the sections can tell whose they are.
        self.last_statistics = frame.path.as_deref().map(|path| {
            let path = match cwd.as_deref() {
                Some(cwd) => resolve_path(cwd, path),
                None => path.to_path_buf(),
            };
            (path, frame.statistics.clone())
        });
        // The inspector can reuse the preview's statistics (U7c-Q1, T144).
        self.display_mode = frame.mode;
        if let Some((path, Some(statistics))) = &self.last_statistics {
            self.histograms
                .preview_result(path, frame.source, statistics);
        }
        let metadata_path = frame
            .path
            .as_deref()
            .map(|path| original.as_deref().unwrap_or(path));
        let metadata_notice = self.metadata.notice(metadata_path);
        if self.metadata.is_loading(metadata_path) {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        // The status line is always shown in full, with the RAW/JPEG control (T110).
        let mut parts = vec![if matches!(frame.status, Status::Empty)
            && let Some(reading_metadata) = reading_metadata
        {
            reading_metadata
        } else {
            status_line(&frame, self.anchor_at_pointer, total)
        }];
        if self.show_export && frame.path.is_some() {
            let export = original.as_deref().and_then(|path| self.shown_export(path));
            parts.push(match export {
                Some((_, relative, program, _)) => export_shown_text(&relative, &program),
                None => no_export_text(),
            });
        }
        if let Some(unreadable) = counts
            .filter(|counts| counts.done == counts.total)
            .and_then(|counts| unreadable_images_text(counts.unreadable))
        {
            parts.push(unreadable);
        }
        if let Some(m) = &self.message {
            parts.push(m.clone());
        }
        if let Some(applying) = self.template_batch_status() {
            parts.push(applying);
        }
        if let Some(capturing) = self.capture_batch_status() {
            parts.push(capturing);
        }
        if let Some(sorting) = self.sort_status() {
            parts.push(sorting);
        }
        if let Some(notice) = &metadata_notice {
            parts.push(notice.clone());
        }
        if let Some(rating) = self.metadata.rating_summary(metadata_path) {
            parts.push(rating);
        }
        if let Some(status) = import_status {
            parts.push(status);
        }
        let line = status_line_text(&parts);
        let sharpen_key = self.key_map.first_key(KeyAction::Sharpening);
        let exposure_enabled = self.command_enabled(Command::ExposureBrighter);
        // The display-mode control (G4: a key and a control) sits in the status bar.
        self.next_status = StatusBar {
            line,
            mode: Some(mode_label_with_key(
                frame.mode,
                self.key_map.first_key(KeyAction::RawJpeg),
            )),
            sharpen: Some(SharpenButton {
                text: sharpen_button_label(sharpen_key),
                on: self.sharpening,
                hover: sharpening_values_text(sharpen_key, self.settings.shell.sharpening),
            }),
            exposure: Some(exposure_buttons(
                self.exposure.exposure_mode,
                exposure_enabled,
                [
                    self.key_map.first_key(KeyAction::ExposureDarker),
                    self.key_map.first_key(KeyAction::AutoExposure),
                    self.key_map.first_key(KeyAction::ExposureBrighter),
                ],
            )),
        };
    }
}

/// What the image area shows besides the view core's image (T152): the caller's state the
/// drawing reads.
struct ImageAreaShown<'a> {
    /// Zooming goes around the pointer (otherwise around the view's centre).
    anchor_at_pointer: bool,
    picking: bool,
    /// The clipping overlays that are on.
    choice: ClipChoice,
    /// The focus marking is on (T168).
    focus: bool,
    /// Show the camera's focus point (ADR 0027 W9a).
    focus_point: bool,
    /// The saved colours shared by the preview and both sides of Compare.
    mark_colours: MarkColours,
    /// The shown ratings and focus points.
    metadata: &'a MetadataCache,
    /// The original to rate while the view core shows an export (T421).
    rating_path: Option<&'a Path>,
    /// The loading indicator appears after this long (V2).
    indicator_after: Duration,
    /// The message shown in place of the status line when the area has no image.
    message: Option<&'a str>,
    /// The search progress shown when the preview is waiting with an empty list.
    reading_metadata: Option<&'a str>,
    /// The number of files the status line of an empty area counts.
    total: usize,
    /// The key map's key of RAW ↔ JPEG, for the error texts (T280).
    mode_key: Option<KeyChord>,
    /// The key map's key of fine details, for the hover text of its mark (T314).
    fine_key: Option<KeyChord>,
    /// The key map's key of sharpening, for the hover text of its mark (T318).
    sharpen_key: Option<KeyChord>,
    /// Sharpening's saved values, for the hover text of its mark (T318).
    sharpening: Sharpening,
    /// The keys of the exposure's commands, for the hover text of its mark (T335).
    exposure_keys: ExposureKeys,
    /// The key of Show Shadows, for the hover text of its mark (T335).
    shadows_key: Option<KeyChord>,
    wb_key: Option<KeyChord>,
    /// The shadows' saved amount, for the hover text of its mark (T335).
    shadows_amount: u8,
    /// The selected channel, for the channel view's mark (T347).
    channel: Channel,
    /// The key of Next Channel, for the hover text of the channel view's mark (T347).
    channel_key: Option<KeyChord>,
}

/// The pointer's place in the image area in view pixels, which a zoom goes around; `None` (the
/// view's centre) when `anchor_at_pointer` is off or the pointer is outside `rect`.
fn zoom_anchor(
    anchor_at_pointer: bool,
    pointer: Option<egui::Pos2>,
    rect: egui::Rect,
    ppp: f32,
) -> Option<[f64; 2]> {
    if !anchor_at_pointer {
        return None;
    }
    let p = pointer.filter(|p| rect.contains(*p))?;
    Some(pointer_in_view(p, rect, ppp))
}

fn pointer_in_view(pos: egui::Pos2, rect: egui::Rect, ppp: f32) -> [f64; 2] {
    [
        f64::from((pos.x - rect.min.x) * ppp),
        f64::from((pos.y - rect.min.y) * ppp),
    ]
}

/// Draws one view core's image area into `rect` (ADR 0017 §2.2, U6, T152): the mouse
/// (double-click = Z, drag = pan, wheel = zoom) under the interaction `id`, acting on
/// `mouse_core` (the same core, or the current side's while the compare is locked, T154), the
/// sync of the core's `textures`, the frame asked of the core, the image, the focus marking from
/// `focus_overlay` and over it the clipping marks from `clip_overlay`, the rating badge, and the error, indicator and empty-area texts. The
/// background is the caller's. Returns the core's frame, the area's response and the space
/// available above the marks and rating badge for the gray pick line.
#[allow(clippy::too_many_arguments)] // one core's area, the core its mouse acts on, its state
fn draw_image_area(
    ui: &egui::Ui,
    core: &ViewCore<NativeBackend>,
    mouse_core: &ViewCore<NativeBackend>,
    textures: &mut Textures,
    clip_overlay: &mut OverlayCache<egui::TextureHandle>,
    focus_overlay: &mut FocusCache<egui::TextureHandle>,
    rect: egui::Rect,
    id: egui::Id,
    shown: &ImageAreaShown<'_>,
) -> (Frame, egui::Response, f32) {
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
    if shown.picking && response.contains_pointer() {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    let pointer = response.hover_pos();
    let anchor = zoom_anchor(shown.anchor_at_pointer, pointer, rect, ppp);
    // mouse: double-click = Z, drag = pan, wheel = zoom
    if response.double_clicked() {
        mouse_core.toggle_zoom(anchor);
    } else if response.dragged() {
        let d = response.drag_delta();
        if d != egui::Vec2::ZERO {
            mouse_core.pan([f64::from(d.x * ppp), f64::from(d.y * ppp)]);
        }
    }
    if response.hovered() {
        let dy = ctx.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            mouse_core.zoom_by(wheel_factor(dy), anchor);
        }
    }
    // views to textures, then the frame
    let max_side = ctx.input(|i| i.max_texture_side);
    textures.sync(&ctx, core, max_side);
    let frame = core.frame(view_px(rect, ppp));
    // Clipped to `rect`, so one side of the compare never draws on the other (T153).
    let painter = ui.painter_at(rect);
    let image_shown = textures.paint(&painter, rect, ppp, &frame);
    // The focus marking over the image (ADR 0017 §2.6, U9a, T168), drawn as the clipping marks
    // below and before them, so a clipping mark is on top; from this frame's map and `Draw` only.
    match (&frame.focus, frame.draw) {
        (FocusState::Ready { map, uv }, Some(draw)) if image_shown && shown.focus => {
            let marks = focus_overlay.texture(map, shown.mark_colours.focus, max_side, |overlay| {
                ctx.load_texture(
                    "focus-marks",
                    egui::ColorImage::from_rgba_unmultiplied(overlay.size, &overlay.rgba),
                    egui::TextureOptions::NEAREST,
                )
            });
            if let Some((texture, uv_scale)) = marks {
                let draw = rawstride_viewcore::Draw {
                    uv: overlay_uv(*uv, uv_scale),
                    ..draw
                };
                painter.add(egui::Shape::mesh(rawstride_render::mesh(
                    &draw,
                    rect.min,
                    ppp,
                    texture.id(),
                )));
            }
        }
        _ => focus_overlay.release(),
    }
    // The clipping marks over the image (ADR 0017 §2.6, U7b, T149), from this frame's map and
    // `Draw` only, so they are never drawn on another image: the image's quad once more, with
    // the map's texture coordinates and nearest-neighbour sampling (sharp blocks, U7b-Q7).
    let choice = shown.choice;
    match (&frame.clipping, frame.draw) {
        (ClippingState::Ready { map, uv }, Some(draw)) if image_shown && choice.any() => {
            let marks =
                clip_overlay.texture(map, choice, shown.mark_colours, max_side, |overlay| {
                    ctx.load_texture(
                        "clipping-marks",
                        egui::ColorImage::from_rgba_unmultiplied(overlay.size, &overlay.rgba),
                        egui::TextureOptions::NEAREST,
                    )
                });
            if let Some((texture, uv_scale)) = marks {
                let draw = rawstride_viewcore::Draw {
                    uv: overlay_uv(*uv, uv_scale),
                    ..draw
                };
                painter.add(egui::Shape::mesh(rawstride_render::mesh(
                    &draw,
                    rect.min,
                    ppp,
                    texture.id(),
                )));
            }
        }
        _ => clip_overlay.release(),
    }
    let mut focus_text = None;
    if shown.focus_point
        && image_shown
        && let (Some(draw), Some(path), Some(size), Some(image_uv)) = (
            frame.draw,
            frame.path.as_deref(),
            frame.size,
            frame.image_uv,
        )
    {
        match shown.metadata.focus_point(path) {
            Some(FocusAnswer::Point(point)) => {
                let [x0, y0, x1, y1] = draw.dest.map(|value| value / ppp);
                let dest = egui::Rect::from_min_max(
                    rect.min + egui::vec2(x0, y0),
                    rect.min + egui::vec2(x1, y1),
                );
                if let Some(shape) = focus_shape(&point, size, image_uv, dest) {
                    let focus_painter = ui.painter_at(rect.intersect(dest));
                    let [r, g, b, a] = shown.mark_colours.focus_point.rgba();
                    let stroke = egui::Stroke::new(
                        FOCUS_POINT_STROKE_PX / ppp,
                        egui::Color32::from_rgba_unmultiplied(r, g, b, a),
                    );
                    match shape {
                        FocusShape::Frame(frame) => {
                            focus_painter.rect_stroke(frame, 0.0, stroke, egui::StrokeKind::Middle);
                        }
                        FocusShape::Spot(centre) => {
                            let spot = egui::Rect::from_center_size(
                                centre,
                                egui::Vec2::splat(FOCUS_SPOT_SIDE),
                            );
                            focus_painter.rect_stroke(spot, 0.0, stroke, egui::StrokeKind::Middle);
                        }
                    }
                } else {
                    focus_text = Some(focus_point_none_text());
                }
            }
            Some(FocusAnswer::NoPoint) => focus_text = Some(focus_point_none_text()),
            Some(FocusAnswer::Failed) => focus_text = Some(focus_point_failed_text()),
            None => {}
        }
    }
    // The row of adjustment marks at the bottom right (ADR 0027 §2.1, W2-Q5, T314; W3-Q6,
    // T318), from this frame's state, only while an image is drawn; the rating badge is at the
    // bottom left.
    let mut line_bottom = rect.max.y;
    if frame.draw.is_some() {
        let marks = adjustment_marks(
            &frame.fine,
            shown.fine_key,
            &frame.sharpen,
            shown.sharpen_key,
            shown.sharpening,
            (&frame.exposure, shown.exposure_keys),
            (&frame.shadows, shown.shadows_key, shown.shadows_amount),
            (&frame.white_balance, shown.wb_key),
            (&frame.channel, shown.channel, shown.channel_key),
        );
        if let Some(top) = paint_adjustment_marks(&painter, rect, &marks, &response) {
            line_bottom = top;
        }
    }
    // The rating badge is always shown (T110).
    if let Some(rating) = frame
        .path
        .as_deref()
        .map(|path| shown.rating_path.unwrap_or(path))
        .and_then(|path| shown.metadata.shown_rating(path))
        && (rating.stars.is_some() || rating.label.is_some())
    {
        line_bottom = line_bottom.min(paint_rating_badge(&painter, rect, rating));
    }
    if let Some(text) = focus_text {
        line_bottom = paint_bottom_line(&painter, rect, line_bottom, text);
    }
    let centre_text = |text: &str| {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(18.0),
            image_area::TEXT,
        );
    };
    match &frame.status {
        Status::Error(e) => centre_text(&error_text_with_key(e, frame.mode, shown.mode_key)),
        Status::Preparing {
            indicator: true, ..
        } => centre_text(&indicator_text(&frame)),
        Status::Preparing {
            since,
            indicator: false,
        } => {
            // wake up when the indicator is due (V2)
            let due = shown.indicator_after.saturating_sub(since.elapsed());
            ctx.request_repaint_after(due.max(Duration::from_millis(20)));
        }
        Status::Empty => match shown.reading_metadata.or(shown.message) {
            Some(message) => centre_text(message),
            None => centre_text(&status_line(&frame, true, shown.total)),
        },
        Status::Ready => {}
    }
    (frame, response, line_bottom)
}

/// The line at the top of one side of the compare (U6-Q10, T153): `text` centred at the top of
/// `rect`, on a dark plate so it can be read over the image; a text wider than the side wraps.
fn paint_side_text(ui: &egui::Ui, rect: egui::Rect, text: &str) {
    if text.is_empty() {
        return;
    }
    let painter = ui.painter_at(rect);
    let galley = painter.layout(
        text.to_owned(),
        egui::FontId::proportional(STATUS_TEXT_SIZE),
        image_area::TEXT,
        (rect.width() - 4.0 * SIDE_TEXT_MARGIN).max(0.0),
    );
    let size = galley.size();
    let plate = egui::Rect::from_min_size(
        egui::pos2(
            rect.center().x - size.x / 2.0 - SIDE_TEXT_MARGIN,
            rect.min.y + SIDE_TEXT_MARGIN,
        ),
        size + egui::vec2(2.0 * SIDE_TEXT_MARGIN, SIDE_TEXT_MARGIN),
    );
    painter.rect_filled(plate, 3.0, SIDE_TEXT_PLATE);
    painter.galley(
        egui::pos2(
            plate.min.x + SIDE_TEXT_MARGIN,
            plate.min.y + SIDE_TEXT_MARGIN / 2.0,
        ),
        galley,
        image_area::TEXT,
    );
}

/// The preview's row of adjustment marks (ADR 0027 §2.1, W2-Q5, T314): `marks` side by side at
/// the bottom right of `rect`, on the dark plate of the compare's side text, a paused one dimmed.
/// The hovered mark's text is shown as a tooltip at the pointer from the image area's own
/// `response`, not from a response of its own, so clicks, drags and the wheel still reach the
/// image area. Nothing without marks.
fn paint_adjustment_marks(
    painter: &egui::Painter,
    rect: egui::Rect,
    marks: &[AdjustmentMark],
    response: &egui::Response,
) -> Option<f32> {
    let wrap = (rect.width() - 4.0 * SIDE_TEXT_MARGIN).max(0.0);
    let laid: Vec<_> = marks
        .iter()
        .map(|mark| {
            let colour = if mark.dimmed {
                image_area::WEAK_TEXT
            } else {
                image_area::TEXT
            };
            let galley = painter.layout(
                mark.text.clone(),
                egui::FontId::proportional(STATUS_TEXT_SIZE),
                colour,
                wrap,
            );
            (mark, galley, colour)
        })
        .collect();
    let height = laid
        .iter()
        .map(|(_, galley, _)| galley.size().y)
        .reduce(f32::max)?;
    let gaps = laid.len().saturating_sub(1) as f32 * SIDE_TEXT_MARGIN;
    let width = laid
        .iter()
        .map(|(_, galley, _)| galley.size().x)
        .sum::<f32>()
        + gaps;
    let size = egui::vec2(width + 2.0 * SIDE_TEXT_MARGIN, height + SIDE_TEXT_MARGIN);
    let plate = egui::Rect::from_min_size(
        egui::pos2(
            rect.max.x - SIDE_TEXT_MARGIN - size.x,
            rect.max.y - SIDE_TEXT_MARGIN - size.y,
        ),
        size,
    );
    painter.rect_filled(plate, 3.0, SIDE_TEXT_PLATE);
    let pointer = response.hover_pos().filter(|p| plate.contains(*p));
    let mut hovered = None;
    let mut x = plate.min.x + SIDE_TEXT_MARGIN;
    for (mark, galley, colour) in laid {
        let w = galley.size().x;
        let half = SIDE_TEXT_MARGIN / 2.0;
        let hit = egui::Rect::from_x_y_ranges(x - half..=x + w + half, plate.y_range());
        if pointer.is_some_and(|p| hit.contains(p)) {
            hovered = Some(mark);
        }
        painter.galley(
            egui::pos2(x, plate.min.y + SIDE_TEXT_MARGIN / 2.0),
            galley,
            colour,
        );
        x += w + SIDE_TEXT_MARGIN;
    }
    if let Some(mark) = hovered {
        egui::Tooltip::for_widget(response).at_pointer().show(|ui| {
            ui.label(mark.hover.as_str());
        });
    }
    Some(plate.min.y)
}

fn paint_pick_line(ui: &egui::Ui, rect: egui::Rect, bottom: f32, picking: bool, pick: PickState) {
    let Some(text) = pick_line(picking, pick) else {
        return;
    };
    paint_bottom_line(&ui.painter_at(rect), rect, bottom, &text);
}

/// A centred text plate above `bottom`, returning the plate's top.
fn paint_bottom_line(painter: &egui::Painter, rect: egui::Rect, bottom: f32, text: &str) -> f32 {
    let galley = painter.layout(
        text.to_owned(),
        egui::FontId::proportional(STATUS_TEXT_SIZE),
        image_area::TEXT,
        (rect.width() - 4.0 * SIDE_TEXT_MARGIN).max(0.0),
    );
    let size = galley.size() + egui::vec2(2.0 * SIDE_TEXT_MARGIN, SIDE_TEXT_MARGIN);
    let plate = egui::Rect::from_min_size(
        egui::pos2(
            rect.center().x - size.x / 2.0,
            bottom - SIDE_TEXT_MARGIN - size.y,
        ),
        size,
    );
    painter.rect_filled(plate, 3.0, SIDE_TEXT_PLATE);
    painter.galley(
        plate.min + egui::vec2(SIDE_TEXT_MARGIN, SIDE_TEXT_MARGIN / 2.0),
        galley,
        image_area::TEXT,
    );
    plate.min.y
}

/// The range from the smallest to the largest file index (+1), for the thumbnail worker's
/// priority (ADR 0014 §4.2); empty without indexes.
fn index_span(indexes: impl Iterator<Item = usize> + Clone) -> std::ops::Range<usize> {
    match (indexes.clone().min(), indexes.max()) {
        (Some(first), Some(last)) => first..last.saturating_add(1),
        _ => 0..0,
    }
}

/// The folders of `images`, each once (compared as given), in the order first met (T174).
fn image_folders<'a>(images: impl Iterator<Item = &'a Path>) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    for folder in images.filter_map(Path::parent) {
        if !folders.iter().any(|known| known == folder) {
            folders.push(folder.to_path_buf());
        }
    }
    folders
}

/// Forget the cached names for every spelling of a changed folder (T415).
fn without_folder(entries: &mut Vec<(PathBuf, EditorFiles)>, folder: &Path) {
    entries.retain(|(known, _)| !same_folder(known, folder));
}

/// Keep cached names only for folders still open in a tab (T415).
fn keep_open_folders(entries: &mut Vec<(PathBuf, EditorFiles)>, open: &[PathBuf]) {
    entries.retain(|(known, _)| open.iter().any(|folder| same_folder(known, folder)));
}

/// The file name of `image` as the status line names it, or the whole path without one (T174).
fn image_name(image: &Path) -> String {
    image.file_name().map_or_else(
        || image.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Each image of a Delete Rejected Images batch with its partners, as the tab's resolved paths
/// (`Loupe::delete_partners`, T190 point 6).
type ImagePartners = Vec<(PathBuf, Vec<PathBuf>)>;

/// The partners kept for `image` (compared as `DeleteBatch` compares its images); none for an
/// image not listed.
fn partners_of<'a>(partners: &'a [(PathBuf, Vec<PathBuf>)], image: &Path) -> &'a [PathBuf] {
    partners
        .iter()
        .find(|(known, _)| known == image)
        .map_or(&[], |(_, files)| files.as_slice())
}

/// Whether `path` is an image file, one of `rawstride_raw::SUPPORTED_EXTENSIONS` without regard to case,
/// and not a companion file (T189's `plan_delete`).
fn is_image_file(path: &Path) -> bool {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .is_some_and(|extension| rawstride_raw::SUPPORTED_EXTENSIONS.contains(&extension.as_str()))
}

/// `rawstride_raw::SUPPORTED_EXTENSIONS` as the metadata worker's move and delete requests take them.
fn image_extensions() -> Vec<String> {
    rawstride_raw::SUPPORTED_EXTENSIONS
        .iter()
        .map(|extension| (*extension).to_owned())
        .collect()
}

/// The paths as the metadata cache keys them (`MetadataCache::begin_load`): relative paths are
/// taken from the current folder.
fn resolve_paths(files: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let cwd = std::env::current_dir().map_err(|e| path_resolution_error_text(&e.to_string()))?;
    Ok(files.iter().map(|path| resolve_path(&cwd, path)).collect())
}

/// The properties the default layout's form shows, left out of the window's other metadata (D16,
/// T107, T123; U10b-Q3, T278): every field's property once, also
/// `Iptc4xmpCore:CreatorContactInfo`, the read-only Urgency, Category and Supplemental Categories,
/// the structure lists (T136, T139, T143), `xmp:Rating` and `xmp:Label` (T124). Only the tests use
/// it; the window takes `shown_properties` of the layout in use.
#[cfg(test)]
fn window_editor_properties() -> Vec<&'static str> {
    EditorLayout::default().shown_properties()
}

/// A click on the Settings window's page Metadata Window (T278), applied to the chosen layout
/// after the rows are drawn.
enum LayoutClick {
    /// A section's check box: shown or hidden.
    SectionShown(EditorSection, bool),
    /// A section's Move Up.
    SectionUp(EditorSection),
    /// An item's check box: shown or hidden.
    ItemShown(EditorItem, bool),
    /// An item's Move Up, inside its section.
    ItemUp(EditorItem),
}

/// Moves or removes programs with their Settings drafts, rebuilding out-of-sync drafts (T412).
fn move_program_rows(
    programs: &mut Vec<ExternalProgram>,
    texts: &mut Vec<ProfileTexts>,
    move_up: Option<usize>,
    remove: Option<usize>,
) {
    let aligned = texts.len() == programs.len();
    if let Some(index) = move_up
        && let Some(above) = index.checked_sub(1)
        && index < programs.len()
    {
        programs.swap(above, index);
        if aligned {
            texts.swap(above, index);
        }
    }
    if let Some(index) = remove
        && index < programs.len()
    {
        programs.remove(index);
        if aligned {
            texts.remove(index);
        }
    }
    if !aligned {
        *texts = programs
            .iter()
            .map(|program| ProfileTexts::from_profile(&program.profile))
            .collect();
    }
}

fn settings_grid(id: &str) -> egui::Grid {
    egui::Grid::new(id).num_columns(2).spacing([12.0, 6.0])
}

fn draw_settings_note(ui: &mut egui::Ui, note: SettingsText) {
    ui.add(egui::Label::new(egui::RichText::new(settings_text(note)).small()).wrap());
}

fn draw_general_settings(ui: &mut egui::Ui, chosen: &mut Settings, suffixes: &mut String) {
    settings_grid("general-controls").show(ui, |ui| {
        let encoding = ui.add(egui::Label::new(settings_text(SettingsText::Encoding)));
        egui::ComboBox::from_id_salt("fallback-encoding")
            .selected_text(fallback_text(chosen.fallback))
            .show_ui(ui, |ui| {
                for fallback in FALLBACK_CHOICES {
                    ui.selectable_value(&mut chosen.fallback, fallback, fallback_text(fallback));
                }
            })
            .response
            .labelled_by(encoding.id);
        ui.end_row();

        let theme = ui.add(egui::Label::new(shell_text(ShellText::ThemeLabel)));
        egui::ComboBox::from_id_salt("theme")
            .selected_text(theme_text(chosen.shell.theme))
            .show_ui(ui, |ui| {
                for theme in THEMES {
                    ui.selectable_value(&mut chosen.shell.theme, theme, theme_text(theme));
                }
            })
            .response
            .labelled_by(theme.id);
        ui.end_row();

        // ADR 0017 U8-Q10, T281: read only by Save.
        let label = ui.add(egui::Label::new(settings_text(
            SettingsText::CompanionSuffixes,
        )));
        with_field_border(ui, |ui| ui.text_edit_singleline(suffixes)).labelled_by(label.id);
        ui.end_row();
    });
    draw_settings_note(ui, SettingsText::CompanionSuffixesNote);
    ui.add_space(PANEL_ROW_SPACING);
    with_field_border(ui, |ui| {
        ui.checkbox(
            &mut chosen.create_iim,
            settings_text(SettingsText::CreateIim),
        )
    });
    draw_settings_note(ui, SettingsText::CreateIimNote);
    ui.add_space(PANEL_ROW_SPACING);
    with_field_border(ui, |ui| {
        ui.checkbox(
            &mut chosen.check_updates_at_startup,
            update_text(UpdateText::StartupSetting),
        )
    });
    ui.add(
        egui::Label::new(egui::RichText::new(update_text(UpdateText::StartupSettingNote)).small())
            .wrap(),
    );
}

/// The section Sharpening of the Settings window's page Preview (ADR 0027 §3.3, W3-Q7, T317).
/// The amount moves in steps of 5, so a value from the file that is not a multiple of 5 is kept
/// until its slider is dragged. The radius is shown in pixels with one decimal and kept in tenths.
fn draw_sharpening_section(ui: &mut egui::Ui, sharpening: &mut Sharpening) {
    draw_settings_note(ui, SettingsText::SharpeningNote);
    ui.add_space(PANEL_ROW_SPACING);
    settings_grid("sharpening-controls").show(ui, |ui| {
        let amount = ui.add(egui::Label::new(settings_text(SettingsText::SharpenAmount)));
        ui.add(egui::Slider::new(&mut sharpening.amount, Sharpening::AMOUNT_RANGE).step_by(5.0))
            .labelled_by(amount.id);
        ui.end_row();

        let label = ui.add(egui::Label::new(settings_text(SettingsText::SharpenRadius)));
        let tenths = &Sharpening::RADIUS_TENTHS_RANGE;
        let mut radius = f64::from(sharpening.radius_tenths) / 10.0;
        let radius_range = f64::from(*tenths.start()) / 10.0..=f64::from(*tenths.end()) / 10.0;
        if ui
            .add(
                egui::Slider::new(&mut radius, radius_range)
                    .step_by(0.1)
                    .fixed_decimals(1),
            )
            .labelled_by(label.id)
            .changed()
        {
            let rounded = (radius * 10.0)
                .round()
                .clamp(f64::from(*tenths.start()), f64::from(*tenths.end()));
            sharpening.radius_tenths = rounded as u8;
        }
        ui.end_row();

        let threshold = ui.add(egui::Label::new(settings_text(
            SettingsText::SharpenThreshold,
        )));
        ui.add(
            egui::Slider::new(&mut sharpening.threshold, Sharpening::THRESHOLD_RANGE).step_by(1.0),
        )
        .labelled_by(threshold.id);
        ui.end_row();
    });
}

/// The Shadows section of the Settings page Preview (ADR 0027 §3.4, W5-Q6, T334).
/// The amount moves in steps of 5. A value from the file that is between steps is kept until
/// the slider is dragged or otherwise edited.
fn draw_shadows_section(ui: &mut egui::Ui, amount: &mut u8) {
    draw_settings_note(ui, SettingsText::ShadowsNote);
    ui.add_space(PANEL_ROW_SPACING);
    settings_grid("shadows-controls").show(ui, |ui| {
        let label = ui.add(egui::Label::new(settings_text(SettingsText::ShadowsAmount)));
        ui.add(
            egui::Slider::new(amount, shadows::AMOUNT_RANGE)
                .clamping(egui::SliderClamping::Edits)
                .step_by(5.0),
        )
        .labelled_by(label.id);
        ui.end_row();
    });
}

/// The Exposure section of the Settings page Preview (ADR 0027 §4.4, T340).
fn draw_exposure_section(ui: &mut egui::Ui, at_start: &mut bool) {
    draw_settings_note(ui, SettingsText::ExposureNote);
    ui.add_space(PANEL_ROW_SPACING);
    with_field_border(ui, |ui| {
        ui.checkbox(at_start, settings_text(SettingsText::AutoExposureAtStart))
    });
}

/// The Marks section of Marks and Histogram (ADR 0027 §4.7, T357).
fn draw_marks_section(
    ui: &mut egui::Ui,
    levels: &mut Levels,
    focus_threshold: &mut u16,
    mark_colours: &mut MarkColours,
) {
    draw_settings_note(ui, SettingsText::MarksNote);
    ui.add_space(PANEL_ROW_SPACING);
    settings_grid("marks-controls").show(ui, |ui| {
        let clipping = ui.add(egui::Label::new(settings_text(SettingsText::ClippingLevel)));
        ui.add(
            egui::Slider::new(&mut levels.clip_percent, Levels::CLIP_PERCENT_RANGE)
                .clamping(egui::SliderClamping::Edits)
                .step_by(1.0)
                .suffix(settings_text(SettingsText::ClippingLevelSuffix)),
        )
        .labelled_by(clipping.id);
        ui.end_row();

        let shadows = ui.add(egui::Label::new(settings_text(
            SettingsText::DeepShadowsLevel,
        )));
        ui.add(
            egui::Slider::new(&mut levels.shadow_ev, Levels::SHADOW_EV_RANGE)
                .clamping(egui::SliderClamping::Edits)
                .step_by(1.0)
                .suffix(settings_text(SettingsText::DeepShadowsSuffix)),
        )
        .labelled_by(shadows.id);
        ui.end_row();

        let focus = ui.add(egui::Label::new(settings_text(
            SettingsText::FocusThreshold,
        )));
        ui.add(
            egui::Slider::new(focus_threshold, FocusMap::THRESHOLD_RANGE)
                .clamping(egui::SliderClamping::Edits)
                .step_by(10.0),
        )
        .labelled_by(focus.id);
        ui.end_row();

        draw_mark_colour(
            ui,
            SettingsText::HighlightColour,
            &mut mark_colours.highlights,
        );
        draw_mark_colour(ui, SettingsText::ShadowColour, &mut mark_colours.shadows);
        draw_mark_colour(ui, SettingsText::FocusColour, &mut mark_colours.focus);
        draw_mark_colour(
            ui,
            SettingsText::FocusPointColour,
            &mut mark_colours.focus_point,
        );
    });
    draw_settings_note(ui, SettingsText::FocusThresholdNote);
}

/// The Histogram section of Marks and Histogram (ADR 0027 §4.7, T359).
fn draw_histogram_section(ui: &mut egui::Ui, scale: &mut HistogramScale) {
    settings_grid("histogram-controls").show(ui, |ui| {
        let label = ui.add(egui::Label::new(settings_text(
            SettingsText::HistogramScale,
        )));
        ui.horizontal(|ui| {
            for (value, text) in [
                (HistogramScale::Standard, SettingsText::HistogramStandard),
                (HistogramScale::Ev, SettingsText::HistogramEv),
            ] {
                with_field_border(ui, |ui| ui.radio_value(scale, value, settings_text(text)))
                    .labelled_by(label.id);
            }
        });
        ui.end_row();
    });
    draw_settings_note(ui, SettingsText::HistogramNote);
}

fn draw_mark_colour(ui: &mut egui::Ui, label: SettingsText, colour: &mut MarkColour) {
    let label = ui.add(egui::Label::new(settings_text(label)));
    egui::ComboBox::from_id_salt(label.id)
        .selected_text(mark_colour_name(*colour))
        .show_ui(ui, |ui| {
            for candidate in MarkColour::ALL {
                button_row(ui, false, |ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(12.0), egui::Sense::hover());
                    let [r, g, b, a] = candidate.rgba();
                    ui.painter().rect_filled(
                        rect,
                        0.0,
                        egui::Color32::from_rgba_unmultiplied(r, g, b, a),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.0, ui.visuals().text_color()),
                        egui::StrokeKind::Inside,
                    );
                    ui.selectable_value(colour, candidate, mark_colour_name(candidate));
                });
            }
        })
        .response
        .labelled_by(label.id);
    ui.end_row();
}

/// The rows of the Settings window's page Metadata Window (ADR 0017 U10b-Q6, T278): for each
/// section of `layout` in its order, Move Up (greyed on the first) and a check box named by the
/// section's heading; under it, indented, each of the section's items in its order, Move Up (greyed
/// on the section's first item) and a check box named by the item's label. The items of a hidden
/// section are greyed, their own checks kept. Move Up comes first, so a long name wraps beside it.
/// Returns the clicks.
fn draw_layout_rows(ui: &mut egui::Ui, layout: &EditorLayout) -> Vec<LayoutClick> {
    let mut clicks = Vec::new();
    for (index, (section, shown)) in layout.sections().into_iter().enumerate() {
        ui.push_id(("settings-layout-section", section), |ui| {
            ui.horizontal_wrapped(|ui| {
                let up = egui::Button::new(settings_text(SettingsText::MoveUp));
                if ui.add_enabled(index > 0, up).clicked() {
                    clicks.push(LayoutClick::SectionUp(section));
                }
                let mut checked = shown;
                let heading = editor_text(&EditorText::SectionHeading(section));
                if with_field_border(ui, |ui| ui.checkbox(&mut checked, heading)).changed() {
                    clicks.push(LayoutClick::SectionShown(section, checked));
                }
            });
            ui.indent("items", |ui| {
                ui.add_enabled_ui(shown, |ui| {
                    for (item_index, (item, item_shown)) in
                        layout.items(section).into_iter().enumerate()
                    {
                        ui.push_id(("settings-layout-item", item), |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let up = egui::Button::new(settings_text(SettingsText::MoveUp));
                                if ui.add_enabled(item_index > 0, up).clicked() {
                                    clicks.push(LayoutClick::ItemUp(item));
                                }
                                let mut checked = item_shown;
                                if with_field_border(ui, |ui| {
                                    ui.checkbox(&mut checked, item.label())
                                })
                                .changed()
                                {
                                    clicks.push(LayoutClick::ItemShown(item, checked));
                                }
                            });
                        });
                    }
                });
            });
        });
    }
    clicks
}

/// A click on the Settings window's page Keyboard Shortcuts (T281), applied to the copy of the key
/// map after the rows are drawn.
enum KeyClick {
    /// A slot's Change: starts waiting for a key, or cancels the slot's own waiting Change.
    Change(KeySlot),
    /// A slot's Clear: takes its key away.
    Clear(KeySlot),
}

/// The widths of the page Keyboard Shortcuts' table in one frame (ADR 0017 U8-Q15, T286), worked
/// out before its heading row and its rows are drawn, so both use the same.
#[derive(Clone, Copy, Debug)]
struct KeyColumns {
    /// The Action column, kept by `key_action_width`.
    action: f32,
    /// The space of the key text in the First Key and Second Key columns: the widest text the
    /// column shows on the page, "–" and "Press a key…" included.
    texts: [f32; 2],
    /// Change and Clear with the item spacing before each, the same in both key columns.
    buttons: f32,
    /// The space between two columns; the drag line stands in the middle of the first.
    gap: f32,
    /// The height of a row ([`button_row_height`]: Change and Clear fit in it).
    row_height: f32,
}

impl KeyColumns {
    /// The width of key column `slot`: its key text's space, then Change and Clear.
    fn slot_width(self, slot: usize) -> f32 {
        self.texts.get(slot).copied().unwrap_or_default() + self.buttons
    }

    /// The x of key column `slot`'s left edge, from the table's left edge.
    fn slot_left(self, slot: usize) -> f32 {
        let before: f32 = (0..slot).map(|each| self.slot_width(each) + self.gap).sum();
        self.action + self.gap + before
    }

    /// The width of the two key columns and the spaces before them (`key_action_width`'s
    /// `keys_width`).
    fn keys_width(self) -> f32 {
        self.slot_left(2) - self.action
    }

    /// The table's whole width.
    fn width(self) -> f32 {
        self.slot_left(1) + self.slot_width(1)
    }
}

/// The widths of the page Keyboard Shortcuts' table (ADR 0017 U8-Q15, T286), measured with the
/// frame's fonts: each key column the widest key text it shows on the page (every action's key in
/// that slot of `map`, "–" and "Press a key…"), then Change and Clear (each its text's width and
/// the button padding on both sides) with the item spacing before each. The Action column is
/// `width` kept by `key_action_width` on a page `page_width` points wide.
fn key_columns(ui: &egui::Ui, map: &KeyMap, width: f32, page_width: f32) -> KeyColumns {
    let spacing = ui.spacing();
    let body = egui::TextStyle::Body.resolve(ui.style());
    let button = egui::TextStyle::Button.resolve(ui.style());
    let measure = |text: String, font: &egui::FontId| {
        ui.painter()
            .layout_no_wrap(text, font.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x
    };
    let button_width = |text: SettingsText| {
        measure(settings_text(text).to_owned(), &button) + spacing.button_padding.x * 2.0
    };
    let buttons = button_width(SettingsText::ChangeKey)
        + button_width(SettingsText::ClearKey)
        + spacing.item_spacing.x * 2.0;
    let empty = measure(settings_text(SettingsText::NoKey).to_owned(), &body).max(measure(
        settings_text(SettingsText::PressKey).to_owned(),
        &body,
    ));
    let mut texts = [empty; 2];
    for group in key_page_groups() {
        for (action, _) in group.actions {
            for (slot, key) in map.keys(action).into_iter().enumerate() {
                if let Some(key) = key
                    && let Some(widest) = texts.get_mut(slot)
                {
                    *widest = widest.max(measure(key_text(key), &body));
                }
            }
        }
    }
    let mut columns = KeyColumns {
        action: width,
        texts,
        buttons,
        gap: spacing.item_spacing.x * 2.0,
        row_height: button_row_height(ui),
    };
    columns.action = key_action_width(width, page_width, columns.keys_width());
    columns
}

/// The heading row of the page Keyboard Shortcuts (ADR 0017 U8-Q15, T286), drawn above the page's
/// scroll area: Action, First Key and Second Key at the x of their columns, shifted by the rows'
/// horizontal scroll offset `scroll_x` of the last frame, and between Action and First Key a thin
/// line that can be dragged (the cursor shows a horizontal resize on it and while dragging).
/// Returns the Action column's width the drag asks for (the width at the drag's start and the
/// pointer's horizontal movement since), not yet kept by `key_action_width`.
fn draw_key_heading(ui: &mut egui::Ui, columns: KeyColumns, scroll_x: f32) -> Option<f32> {
    /// How wide the drag line can be grabbed, in points.
    const GRAB_WIDTH: f32 = 6.0;
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), columns.row_height),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(row);
    let left = row.left() - scroll_x;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = ui.visuals().strong_text_color();
    let headings = [
        (0.0, SettingsText::KeyActionHeading),
        (columns.slot_left(0), SettingsText::FirstKeyHeading),
        (columns.slot_left(1), SettingsText::SecondKeyHeading),
    ];
    for (x, text) in headings {
        painter.text(
            egui::pos2(left + x, row.center().y),
            egui::Align2::LEFT_CENTER,
            settings_text(text),
            font.clone(),
            color,
        );
    }
    let line_x = left + columns.action + columns.gap / 2.0;
    let handle = egui::Rect::from_center_size(
        egui::pos2(line_x, row.center().y),
        egui::vec2(GRAB_WIDTH, row.height()),
    )
    .intersect(row);
    let id = ui.make_persistent_id("settings-key-divider");
    let response = ui.interact(handle, id, egui::Sense::drag());
    let active = response.hovered() || response.dragged();
    let stroke = if active {
        ui.visuals().widgets.hovered.fg_stroke
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    painter.vline(line_x, row.y_range(), stroke);
    if active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    let pointer = response.interact_pointer_pos()?;
    if response.drag_started() {
        ui.ctx()
            .data_mut(|data| data.insert_temp(id, (columns.action, pointer.x)));
    }
    if !response.dragged() {
        return None;
    }
    let (start_width, start_x) = ui.ctx().data(|data| data.get_temp::<(f32, f32)>(id))?;
    Some(start_width + pointer.x - start_x)
}

/// The rows of the Settings window's page Keyboard Shortcuts (ADR 0017 U8-Q7, T281; a table,
/// U8-Q15, T286): the groups of `key_page_groups` under their menus' names, each action a row of
/// three columns of `columns`' widths that never wraps: its name on one line, cut with "…" when
/// too wide (the whole name on hover), then for each of its two slots the key (`key_text`, "–"
/// when empty, "Press a key…" while its Change waits) left in its space, Change and Clear (greyed
/// without a key). Under the row of the last refused key, why. The groups' headings and the reason
/// span the table's width. Returns the clicks and whether the pointer is on the waiting slot's
/// Change.
fn draw_key_rows(
    ui: &mut egui::Ui,
    map: &KeyMap,
    columns: KeyColumns,
    wait: Option<KeySlot>,
    refusal: Option<(KeySlot, KeyRefusal)>,
) -> (Vec<KeyClick>, bool) {
    // A label as wide as the table, wrapped at its width.
    let full_width = |ui: &mut egui::Ui, label: egui::Label| {
        ui.allocate_ui_with_layout(
            egui::vec2(columns.width(), 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| ui.add(label.wrap()),
        );
    };
    let mut clicks = Vec::new();
    let mut wait_hovered = false;
    for (index, group) in key_page_groups().into_iter().enumerate() {
        if index > 0 {
            ui.add_space(PANEL_ROW_SPACING);
        }
        full_width(
            ui,
            egui::Label::new(egui::RichText::new(group.heading).strong()),
        );
        for (action, name) in group.actions {
            ui.push_id(("settings-key", action), |ui| {
                let (row, _) = ui.allocate_exact_size(
                    egui::vec2(columns.width(), columns.row_height),
                    egui::Sense::hover(),
                );
                // A cell of the row at `left` from the row's left edge, `width` wide; the row
                // keeps its width whatever the cell holds, so the columns stay straight.
                let cell = |ui: &mut egui::Ui, salt: usize, left: f32, width: f32| {
                    ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(("settings-key-cell", salt))
                            .max_rect(egui::Rect::from_min_size(
                                egui::pos2(row.left() + left, row.top()),
                                egui::vec2(width, row.height()),
                            ))
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    )
                };
                let mut name_cell = cell(ui, 0, 0.0, columns.action);
                name_cell.add(egui::Label::new(name).truncate());
                for (slot, key) in map.keys(action).into_iter().enumerate() {
                    let here = KeySlot { action, slot };
                    let shown = if wait == Some(here) {
                        settings_text(SettingsText::PressKey).to_owned()
                    } else {
                        key.map_or_else(|| settings_text(SettingsText::NoKey).to_owned(), key_text)
                    };
                    let mut slot_cell = cell(
                        ui,
                        slot + 1,
                        columns.slot_left(slot),
                        columns.slot_width(slot),
                    );
                    let text_width = columns.texts.get(slot).copied().unwrap_or_default();
                    slot_cell.allocate_ui_with_layout(
                        egui::vec2(text_width, columns.row_height),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(text_width);
                            ui.add(egui::Label::new(egui::RichText::new(shown).strong()).extend());
                        },
                    );
                    let change = slot_cell.button(settings_text(SettingsText::ChangeKey));
                    if wait == Some(here) && change.contains_pointer() {
                        wait_hovered = true;
                    }
                    if change.clicked() {
                        clicks.push(KeyClick::Change(here));
                    }
                    let clear = egui::Button::new(settings_text(SettingsText::ClearKey));
                    if slot_cell.add_enabled(key.is_some(), clear).clicked() {
                        clicks.push(KeyClick::Clear(here));
                    }
                }
                if let Some((slot, reason)) = refusal
                    && slot.action == action
                {
                    let color = ui.visuals().warn_fg_color;
                    full_width(
                        ui,
                        egui::Label::new(
                            egui::RichText::new(key_refusal_text(reason)).color(color),
                        ),
                    );
                }
            });
        }
    }
    (clicks, wait_hovered)
}

/// What the metadata window's form reports after it was drawn.
struct FormResponse {
    /// The conflict value chosen: the conflict's and the value's index.
    choice: Option<(usize, usize)>,
    /// The sections whose heading was clicked.
    toggled: Vec<EditorSection>,
    /// The rating or label button pressed (T124).
    rating: Option<RatingKey>,
}

/// The contents of the metadata window's form (D16, T107, T123, T124, T128; U10b, T278), top to
/// bottom: the sections `layout` shows, in its order, each a collapsible heading open or collapsed
/// as `shell` has it, and in each the items the layout shows, in its order: a field (the Licence
/// (PLUS) section's choice lists, T128), the contact fields under the heading of their structure,
/// "Creator's Contact Info" (T114), or a structure list (`draw_structure_list`, T136, T139, T143).
/// The sections are in two columns when the inner width is at least twice
/// [`TEMPLATE_COLUMN_MIN_WIDTH`], otherwise in one (U10b-Q10, T304): the left column takes the
/// first sections, split by `left_column_sections` of `section_estimates`; each section's height
/// drawn now is kept in `heights` for the next frame. Below them, across the whole width, the
/// open conflicts with a choice each and the warnings (editable when `enabled`), every
/// open conflict listed whatever is hidden (U10b-Q4); then read-only, in small text, the other
/// metadata (without an origin line, T114; what the layout hides is there, U10b-Q3), the
/// conflicts a rule decided (each value with its origin) and the notices, each only when it has
/// rows. Labels and values wrap at the window's width. The section Rating and Label (T124) holds
/// the buttons of the image's shown `rating` instead of fields, usable when `rating_enabled` (also
/// while the form's write runs, not while "Save changes?" is asked); while it is hidden, the other
/// metadata starts with that rating's status line (U10b-Q9).
#[allow(clippy::too_many_arguments)] // the window's form, its state, its layout and two flags
fn draw_window_form(
    ui: &mut egui::Ui,
    state: &mut FormState,
    errors: &[(EditorField, String)],
    warnings: &[String],
    enabled: bool,
    shell: &ShellSettings,
    layout: &EditorLayout,
    rating: Option<&Rating>,
    rating_enabled: bool,
    heights: &mut HashMap<EditorSection, f32>,
    values: &mut ValueUi<'_>,
) -> FormResponse {
    let warning = ui.visuals().warn_fg_color;
    let mut choice = None;
    let mut toggled = Vec::new();
    let mut rating_choice = None;
    let sections = layout.shown_sections();
    // Two columns when there is room for both (U10b-Q10, T304: the template window's width,
    // U13-Q13), else one. The left column takes the first sections, split by last frame's
    // heights (or the item counts, `section_estimates`).
    let two_columns = ui.available_width() >= 2.0 * TEMPLATE_COLUMN_MIN_WIDTH;
    let left =
        left_column_sections(&section_estimates(&sections, layout, heights)).min(sections.len());
    let mut draw = |ui: &mut egui::Ui, section: EditorSection, state: &mut FormState| {
        let response = draw_window_section(
            ui,
            section,
            state,
            errors,
            enabled,
            shell,
            layout,
            rating,
            rating_enabled,
            values,
        );
        // Kept: its height for the next frame's split, its band's toggle, its rating button.
        heights.insert(section, response.height);
        if response.clicked {
            toggled.push(section);
        }
        if response.rating.is_some() {
            rating_choice = response.rating;
        }
    };
    if two_columns {
        let (left, right) = sections.split_at(left);
        ui.columns(2, |columns| {
            if let [left_ui, right_ui] = columns {
                for (ui, part) in [(left_ui, left), (right_ui, right)] {
                    for section in part.iter().copied() {
                        draw(ui, section, state);
                    }
                }
            }
        });
    } else {
        for section in sections.iter().copied() {
            draw(ui, section, state);
        }
    }

    ui.add_enabled_ui(enabled, |ui| {
        let conflicts = state.form.open_conflicts();
        if !conflicts.is_empty() {
            ui.separator();
            ui.label(
                egui::RichText::new(editor_text(&EditorText::ConflictsHeading))
                    .heading()
                    .color(warning),
            );
            for (conflict_index, conflict) in conflicts.iter().enumerate() {
                ui.label(egui::RichText::new(&conflict.label).strong());
                for (value_index, value) in conflict.values.iter().enumerate() {
                    let text = editor_text(&EditorText::ConflictChoice {
                        value: value.value.clone(),
                        origin: value.origin.clone(),
                    });
                    if with_field_border(ui, |ui| {
                        ui.radio(conflict.chosen == Some(value_index), text)
                    })
                    .clicked()
                    {
                        choice = Some((conflict_index, value_index));
                    }
                }
                ui.add_space(PANEL_ROW_SPACING);
            }
        }

        if !warnings.is_empty() {
            ui.separator();
            ui.label(
                egui::RichText::new(editor_text(&EditorText::WarningsHeading))
                    .heading()
                    .color(warning),
            );
            for text in warnings {
                ui.label(egui::RichText::new(text).color(warning));
            }
        }
    });

    // Read-only, from the read the form was filled from.
    let grey = ui.visuals().weak_text_color();
    let others = other_values(&state.read, &layout.shown_properties());
    // With Rating and Label hidden, the rating keys still rate; the current rating is shown here
    // so a key press is seen at once (U10b-Q9).
    let rating_line =
        (!sections.contains(&EditorSection::RatingLabel)).then(|| status_text(rating));
    if !others.is_empty() || rating_line.is_some() {
        ui.separator();
        ui.label(egui::RichText::new(editor_text(&EditorText::OtherValuesHeading)).strong());
        if let Some(line) = rating_line {
            ui.label(egui::RichText::new(line).small());
            ui.add_space(PANEL_ROW_SPACING);
        }
        for row in &others {
            ui.label(egui::RichText::new(&row.label).strong().small());
            ui.label(egui::RichText::new(&row.value).small());
            ui.add_space(PANEL_ROW_SPACING);
        }
    }

    let panel = info_panel(&state.read);
    // Open conflicts are the choices above; their rule text is not shown.
    let decided: Vec<_> = panel
        .conflicts
        .iter()
        .filter(|conflict| !conflict.open)
        .collect();
    if !decided.is_empty() {
        ui.separator();
        ui.label(egui::RichText::new(panel_text(&PanelText::Conflicts)).strong());
        for conflict in decided {
            ui.label(egui::RichText::new(&conflict.label).strong().small());
            for value in &conflict.values {
                ui.label(egui::RichText::new(&value.value).small());
                ui.label(egui::RichText::new(&value.origin).color(grey).small());
            }
            ui.label(egui::RichText::new(&conflict.rule).color(warning).small());
            ui.add_space(PANEL_ROW_SPACING);
        }
    }

    if !panel.notices.is_empty() {
        ui.separator();
        ui.label(egui::RichText::new(panel_text(&PanelText::Notices)).strong());
        for notice in &panel.notices {
            ui.label(egui::RichText::new(notice).small());
            ui.add_space(PANEL_ROW_SPACING);
        }
    }
    FormResponse {
        choice,
        toggled,
        rating: rating_choice,
    }
}

/// What one section of the metadata window's form reports after it was drawn (T304).
struct SectionResponse {
    /// Its height in points, band and body.
    height: f32,
    /// Its band was clicked.
    clicked: bool,
    /// The rating or label button pressed (Rating and Label only, T124).
    rating: Option<RatingKey>,
}

/// One section of the metadata window's form (T107, T124, T128; U10b, T278, T304, T364): a band
/// with the open or collapsed state from `shell` and, when open, the items `layout` shows in its
/// order (`draw_window_form`). The section's id scope keeps its widgets' ids in either column.
#[allow(clippy::too_many_arguments)] // one section of the window's form, its state and two flags
fn draw_window_section(
    ui: &mut egui::Ui,
    section: EditorSection,
    state: &mut FormState,
    errors: &[(EditorField, String)],
    enabled: bool,
    shell: &ShellSettings,
    layout: &EditorLayout,
    rating: Option<&Rating>,
    rating_enabled: bool,
    values: &mut ValueUi<'_>,
) -> SectionResponse {
    let section_enabled = if section == EditorSection::RatingLabel {
        rating_enabled
    } else {
        enabled
    };
    let mut rating_choice = None;
    let drawn = ui.push_id(("metadata-window-section", section), |ui| {
        ui.add_enabled_ui(section_enabled, |ui| {
            let section_state = shell.editor_section(section);
            let mut has_focus = false;
            let band = draw_library_band(
                ui,
                BandSection::Editor(section),
                section_state,
                &editor_text(&EditorText::SectionHeading(section)),
                "",
                &palette(shell.theme),
                &mut has_focus,
            );
            if band.toggled {
                *values.list = None;
            }
            if section_state == ColumnState::Collapsed {
                ui.add_space(2.0);
            } else {
                ui.add_space(PANEL_ROW_SPACING);
                if section == EditorSection::RatingLabel {
                    rating_choice = draw_rating_buttons(ui, rating);
                }
                for item in layout.shown_items(section) {
                    match item {
                        EditorItem::Field(_) | EditorItem::ContactInfo => {
                            // `draw_window_field` draws "Creator's Contact Info" once,
                            // before the first contact field.
                            for field in item.fields() {
                                draw_window_field(ui, &mut state.form, field, errors, values);
                            }
                        }
                        EditorItem::List(list) => {
                            draw_structure_list(ui, &mut state.form, list);
                        }
                    }
                }
                ui.add_space(PANEL_ROW_SPACING);
            }
            band.toggled
        })
        .inner
    });
    SectionResponse {
        height: drawn.response.rect.height(),
        clicked: drawn.inner,
        rating: rating_choice,
    }
}

/// The estimated height of each of the shown `sections` (in the layout's order) by which the
/// metadata window's two columns are split (ADR 0017 U10b-Q10, T304): last frame's `heights` when
/// every section has one, else, for all of them, the number of items `layout` shows in each, an
/// empty section (Rating and Label) counted as one.
fn section_estimates(
    sections: &[EditorSection],
    layout: &EditorLayout,
    heights: &HashMap<EditorSection, f32>,
) -> Vec<f32> {
    let measured: Option<Vec<f32>> = sections
        .iter()
        .map(|section| heights.get(section).copied())
        .collect();
    measured.unwrap_or_else(|| {
        sections
            .iter()
            .map(|section| layout.shown_items(*section).len().max(1) as f32)
            .collect()
    })
}

/// The buttons of the Rating and Label section (ADR 0017 U10c-Q1, T124): a row of no stars, 1–5
/// and Reject, then a row of the five labels and no label, the button of the shown `rating`
/// selected. The rows wrap at the window's width. Returns the rating key of the button pressed.
fn draw_rating_buttons(ui: &mut egui::Ui, rating: Option<&Rating>) -> Option<RatingKey> {
    let mut chosen = None;
    for row in [&RatingButton::STARS[..], &RatingButton::LABELS[..]] {
        ui.horizontal_wrapped(|ui| {
            for button in row {
                let text = editor_text(&EditorText::RatingButton(*button));
                if ui.selectable_label(button.selected(rating), text).clicked() {
                    chosen = Some(button.key());
                }
            }
        });
        ui.add_space(PANEL_ROW_SPACING);
    }
    chosen
}

/// One field of the metadata window's form (T107, T123): its name (with the full IPTC name as a
/// tooltip where the name shortens it, T117), the note of a Lang Alt without `x-default`, then a
/// text box, a check box (Copyrighted, U10-Q3), a drop-down (a choice list, T128) or, for a
/// read-only field, its text; then its
/// errors. The heading "Creator's Contact Info" comes before the first contact field (T114). A
/// deprecated field the file does not have is not drawn.
fn draw_window_field(
    ui: &mut egui::Ui,
    form: &mut EditorForm,
    field: EditorField,
    errors: &[(EditorField, String)],
    values: &mut ValueUi<'_>,
) {
    let read_only = form.read_only_text(field).map(str::to_string);
    if read_only.is_none() && !field.editable() {
        return;
    }
    let first_contact_field = EditorField::ALL
        .into_iter()
        .find(|field| field.struct_field().is_some());
    if Some(field) == first_contact_field {
        ui.label(egui::RichText::new(property_label(field.property(), Language::En)).strong());
    }
    if field.check_box() && read_only.is_none() {
        let mut checked = form.checked(field);
        let response = with_field_border(ui, |ui| ui.checkbox(&mut checked, field.label()));
        if response.changed() {
            form.set_checked(field, checked);
        }
    } else {
        let label = ui.label(egui::RichText::new(field.label()).strong());
        // The full IPTC name of a shortened name (glossary G1, T117).
        if let Some(tooltip) = field.tooltip() {
            label.on_hover_text(tooltip);
        }
        if let Some(note) = form.note(field) {
            let grey = ui.visuals().weak_text_color();
            ui.label(egui::RichText::new(note).color(grey).small());
        }
        match read_only {
            Some(text) => {
                ui.add(egui::Label::new(text).wrap());
            }
            None if field.choice_list().is_some() => {
                draw_choice_list(ui, form, field);
            }
            None if form.values_shown(field) => {
                draw_values_field(ui, form, field, values);
            }
            None => {
                if let Some(text) = form.text_mut(field) {
                    let edit = if field.multiline() {
                        egui::TextEdit::multiline(text).desired_rows(3)
                    } else {
                        egui::TextEdit::singleline(text)
                    };
                    with_field_border(ui, |ui| ui.add(edit.desired_width(f32::INFINITY)));
                }
            }
        }
    }
    let error_color = ui.visuals().error_fg_color;
    for (_, error) in errors.iter().filter(|(f, _)| *f == field) {
        ui.label(egui::RichText::new(error).color(error_color));
    }
    ui.add_space(PANEL_ROW_SPACING);
}

/// The "▼" lists of the metadata window's form while it is drawn (ADR 0017 U12a, T141): the
/// recent and own values, the open list, and what was pressed in it.
struct ValueUi<'a> {
    values: &'a FieldValues,
    list: &'a mut Option<ValueList>,
    /// "Add to My Values" and "×" pressed this frame, applied after the form is drawn.
    actions: Vec<ValueAction>,
}

/// What was pressed in a "▼" list that changes the own values (U12a-Q3, T141).
enum ValueAction {
    /// "Add to My Values": the field's present values.
    AddOwn(EditorField, Vec<String>),
    /// "×" beside an own value.
    RemoveOwn(EditorField, String),
}

/// A one-line field with a "▼" (ADR 0017 U12a-Q5, T141): the text box as wide as the window
/// beside a small "▼" (tooltip "Recent and saved values") that opens and closes its list; Alt+↓
/// in the field opens it too. The open list is drawn under the field: "Recent" and "My Values",
/// each only with values ("No values yet" when both are empty), a "×" beside each own value, then
/// "Add to My Values" (disabled when the field is empty). A click, or ↑/↓ and Enter, chooses a
/// value into the field ([`EditorForm::use_value`]) and closes the list; Escape closes it (taken
/// before the window's own Escape).
fn draw_values_field(
    ui: &mut egui::Ui,
    form: &mut EditorForm,
    field: EditorField,
    values: &mut ValueUi<'_>,
) {
    let store = values.values;
    let id = ui.make_persistent_id(("metadata-window-field", field));
    // Alt+↓ in the field opens its list (the Windows custom for a drop-down); before the text
    // box is drawn, so the key does not reach it.
    let focused = ui.memory(|memory| memory.has_focus(id));
    if focused
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown))
    {
        *values.list = Some(ValueList::new(field));
    }
    let choices: Vec<ValueChoice> = value_choices(store, field);
    let mut chosen: Option<String> = None;
    let mut chosen_by_key = false;
    if let Some(list) = values.list.as_mut().filter(|list| list.field == field) {
        ui.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                list.step(true, choices.len());
            }
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                list.step(false, choices.len());
            }
            if let Some(value) = list.chosen(&choices)
                && input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
            {
                chosen = Some(value.to_string());
                chosen_by_key = true;
            }
        });
    }
    let open = values.list.is_some_and(|list| list.field == field);
    let mut toggle = false;
    // One row as high as a text box and its "▼" button (T395): a right-to-left layout alone would
    // take the rest of the section's height (the owner's hand check of T141).
    let row = egui::vec2(ui.available_width(), button_row_height(ui));
    ui.allocate_ui_with_layout(
        row,
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            toggle = values_button(ui)
                .on_hover_text(editor_text(&EditorText::ValuesTooltip))
                .clicked();
            if let Some(text) = form.text_mut(field) {
                with_field_border(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(text)
                            .id(id)
                            .desired_width(f32::INFINITY),
                    )
                });
            }
        },
    );
    if toggle {
        *values.list = if open {
            None
        } else {
            Some(ValueList::new(field))
        };
    }
    let highlighted = match *values.list {
        Some(list) if list.field == field => Some(list.highlighted),
        _ => None,
    };
    if let Some(highlighted) = highlighted {
        let recent = store.recent(field).len();
        let present = form.present_values(field);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            if choices.is_empty() {
                let grey = ui.visuals().weak_text_color();
                ui.label(egui::RichText::new(editor_text(&EditorText::NoValuesYet)).color(grey));
            }
            for (index, choice) in choices.iter().enumerate() {
                if index == 0 && recent > 0 {
                    ui.label(egui::RichText::new(editor_text(&EditorText::Recent)).strong());
                }
                if index == recent {
                    ui.label(egui::RichText::new(editor_text(&EditorText::MyValues)).strong());
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(highlighted == Some(index), &choice.value)
                        .clicked()
                    {
                        chosen = Some(choice.value.clone());
                    }
                    if choice.own
                        && ui
                            .small_button(editor_text(&EditorText::RemoveValue))
                            .clicked()
                    {
                        values
                            .actions
                            .push(ValueAction::RemoveOwn(field, choice.value.clone()));
                    }
                });
            }
            ui.separator();
            let add = ui.add_enabled(
                !present.is_empty(),
                egui::Button::new(editor_text(&EditorText::AddToMyValues)),
            );
            if add.clicked() {
                values.actions.push(ValueAction::AddOwn(field, present));
            }
        });
    }
    if let Some(value) = chosen {
        form.use_value(field, &value);
        *values.list = None;
        if chosen_by_key {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
    }
}

/// The height of a row that holds a button or a one-line text field (ADR 0017 U19-Q4, T395): the
/// button text's height, rounded to a whole pixel as egui's text layout does, and the button
/// padding above and below it, at least egui's own row height.
fn button_row_height(ui: &egui::Ui) -> f32 {
    use egui::emath::GuiRounding as _;

    let spacing = ui.spacing();
    let text = ui
        .text_style_height(&egui::TextStyle::Button)
        .round_to_pixels(ui.pixels_per_point());
    spacing
        .interact_size
        .y
        .max(text + 2.0 * spacing.button_padding.y)
}

/// A row that starts with a label or a check box and holds a field or a button, every item centred
/// from the start (ADR 0017 U19-Q4, T400): as `ui.horizontal`, or `ui.horizontal_wrapped` with
/// `wrap`, but started at [`button_row_height`] instead of egui's lower row height.
fn button_row<R>(ui: &mut egui::Ui, wrap: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let size = egui::vec2(ui.available_size_before_wrap().x, button_row_height(ui));
    let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(wrap);
    ui.allocate_ui_with_layout(size, layout, add).inner
}

/// The "▼" button of a field with values (U12a-Q5): a square button as high as its field (T395)
/// with a downward triangle painted on it, as the default fonts have no "▼" glyph (the owner's
/// hand check of T141).
fn values_button(ui: &mut egui::Ui) -> egui::Response {
    let side = button_row_height(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        ui.painter().rect(
            rect,
            visuals.corner_radius,
            visuals.bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let centre = rect.center();
        let half = side * 0.2;
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                centre + egui::vec2(-half, -half * 0.5),
                centre + egui::vec2(half, -half * 0.5),
                centre + egui::vec2(0.0, half * 0.7),
            ],
            visuals.fg_stroke.color,
            egui::Stroke::NONE,
        ));
    }
    response
}

/// One structure list of the metadata window's form, drawn where the layout puts it (T136, T139,
/// T143; U10b, T278). The list's name, then one framed group per entry with its sub-fields (names
/// from `property_label`, one-line text boxes as wide as the window, a drop-down for a Licensor's
/// telephone types, a Licensor's address under a collapsed "Address" line, an Artwork or Object's
/// further sub-fields under a collapsed "More" line) and "Remove", then "Add Location" or
/// "Add {list}", disabled at the list's limit with the tooltip "At most {n} entries"; under
/// Location Shown also "Copy from Location Created" (U11a-Q4), under Image Creator "Copy from
/// Creator" (U11b-Q4), under Person Shown with Details "Copy from Person Shown" (U11c-Q6). A list
/// with an undecided conflict, or a value the form cannot show, is its read-only text instead.
fn draw_structure_list(ui: &mut egui::Ui, form: &mut EditorForm, list: &'static str) {
    ui.label(egui::RichText::new(property_label(list, Language::En)).strong());
    draw_structure_list_body(ui, form, list, &[]);
}

/// A sub-field's error kept from a refused save of the template window (T293): the entry's
/// index, the sub-field's XMP id and the text.
type SavedListError<'a> = (usize, &'static str, &'a str);

/// `draw_structure_list` without the list's name: its entries, then its buttons (T293: the
/// template window draws the name on the row of its check box). `saved` are the errors of the
/// template window's last refused save, each drawn under its sub-field where it differs from the
/// sub-field's own error; the metadata window gives none.
fn draw_structure_list_body(
    ui: &mut egui::Ui,
    form: &mut EditorForm,
    list: &'static str,
    saved: &[SavedListError<'_>],
) {
    if let Some(text) = form.list_read_only(list).map(str::to_string) {
        ui.add(egui::Label::new(text).wrap());
        ui.add_space(PANEL_ROW_SPACING);
        return;
    }
    let mut removed = None;
    for entry in 0..form.list_count(list) {
        ui.push_id(("metadata-window-list", list, entry), |ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                for field in EditorForm::list_fields(list) {
                    draw_list_field(ui, form, list, entry, field, saved);
                }
                let address = EditorForm::list_address_fields(list);
                if !address.is_empty() {
                    egui::CollapsingHeader::new(editor_text(&EditorText::Address))
                        .id_salt("address")
                        .default_open(false)
                        .show(ui, |ui| {
                            for field in address {
                                draw_list_field(ui, form, list, entry, field, saved);
                            }
                        });
                }
                // An Artwork or Object's eleven further sub-fields (U11c-Q3, T143).
                let more = EditorForm::list_more_fields(list);
                if !more.is_empty() {
                    egui::CollapsingHeader::new(editor_text(&EditorText::More))
                        .id_salt("more")
                        .default_open(false)
                        .show(ui, |ui| {
                            for field in more {
                                draw_list_field(ui, form, list, entry, field, saved);
                            }
                        });
                }
                if ui
                    .button(editor_text(&EditorText::RemoveLocation))
                    .clicked()
                {
                    removed = Some(entry);
                }
            });
        });
        ui.add_space(PANEL_ROW_SPACING);
    }
    if let Some(entry) = removed {
        form.remove_entry(list, entry);
    }
    ui.horizontal_wrapped(|ui| {
        let add_text = if EditorForm::LOCATION_LISTS.contains(&list) {
            editor_text(&EditorText::AddLocation)
        } else {
            editor_text(&EditorText::AddEntry { list })
        };
        let add = ui.add_enabled(form.can_add_entry(list), egui::Button::new(add_text));
        let add = match EditorForm::max_entries(list) {
            Some(max) => {
                add.on_disabled_hover_text(editor_text(&EditorText::AtMostEntries { max }))
            }
            None => add,
        };
        if add.clicked() {
            form.add_entry(list);
        }
        if list == EditorForm::LOCATION_SHOWN {
            let copy = ui.add_enabled(
                form.can_copy_location_created(),
                egui::Button::new(editor_text(&EditorText::CopyFromLocationCreated)),
            );
            if copy.clicked() {
                form.copy_location_created();
            }
        }
        if list == EditorForm::IMAGE_CREATOR {
            let copy = ui.add_enabled(
                form.can_copy_creator(),
                egui::Button::new(editor_text(&EditorText::CopyFromCreator)),
            );
            if copy.clicked() {
                form.copy_creator();
            }
        }
        if list == EditorForm::PERSON_DETAILS {
            let copy = ui.add_enabled(
                form.can_copy_person_shown(),
                egui::Button::new(editor_text(&EditorText::CopyFromPersonShown)),
            );
            if copy.clicked() {
                form.copy_person_shown();
            }
        }
    });
    ui.add_space(PANEL_ROW_SPACING);
}

/// One sub-field of a structure list's entry (T136, T139): its name from `property_label`, then a
/// one-line text box as wide as the window, or a drop-down for a choice (a Licensor's telephone
/// types, U11b-Q3): the empty entry, the PLUS values with their full URIs as tooltips, and an
/// unknown value of the file as "Unknown value: {uri}" (U10d-Q4). Under a text box its error, in
/// the error colour, while it has one (an Artwork or Object's Date Created, U11c-Q4, T143), and
/// the template window's `saved` errors of this sub-field that differ from it (T293). The text
/// box's id is its sub-field's within the entry, so it keeps the focus when the template window
/// moves its section to the other column.
fn draw_list_field(
    ui: &mut egui::Ui,
    form: &mut EditorForm,
    list: &'static str,
    entry: usize,
    field: &'static str,
    saved: &[SavedListError<'_>],
) {
    ui.label(egui::RichText::new(property_label(field, Language::En)).strong());
    let entries = form.list_choice_entries(list, entry, field);
    if entries.is_empty() {
        if let Some(text) = form.list_text_mut(list, entry, field) {
            with_field_border(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(text)
                        .id_salt(("list-field", field))
                        .desired_width(f32::INFINITY),
                )
            });
        }
        let error_color = ui.visuals().error_fg_color;
        let error = form.list_error(list, entry, field);
        if let Some(error) = &error {
            ui.add(egui::Label::new(egui::RichText::new(error).color(error_color)).wrap());
        }
        for (_, _, text) in saved.iter().filter(|(index, id, text)| {
            *index == entry && *id == field && error.as_deref() != Some(*text)
        }) {
            ui.add(egui::Label::new(egui::RichText::new(*text).color(error_color)).wrap());
        }
        return;
    }
    let current = form.list_text(list, entry, field).to_string();
    let selected = entries
        .iter()
        .find(|choice| choice.value == current)
        .map(|choice| choice.text.clone())
        .unwrap_or_default();
    let mut chosen = None;
    egui::ComboBox::from_id_salt(("metadata-window-list-choice", field))
        .selected_text(selected)
        .width(ui.available_width())
        .wrap_mode(egui::TextWrapMode::Wrap)
        .show_ui(ui, |ui| {
            for choice in &entries {
                let response = ui.selectable_label(choice.value == current, &choice.text);
                let response = match &choice.tooltip {
                    Some(tooltip) => response.on_hover_text(tooltip),
                    None => response,
                };
                if response.clicked() {
                    chosen = Some(choice.value.clone());
                }
            }
        });
    if let Some(value) = chosen {
        form.set_list_choice(list, entry, field, &value);
    }
}

/// The sections of the template window's form (ADR 0017 U13-Q13, T293): in two columns when the
/// inner width is at least twice [`TEMPLATE_COLUMN_MIN_WIDTH`], otherwise in one. The sections go
/// to the columns by `left_column_sections` of their heights in the last frame (`heights`; on the
/// first frame, their numbers of rows); each section's height drawn now is kept for the next.
fn draw_template_sections(
    ui: &mut egui::Ui,
    sections: &[(EditorSection, Vec<TemplateRow>)],
    form: &mut TemplateForm,
    errors: &[TemplateFieldError],
    heights: &mut HashMap<EditorSection, f32>,
    values: &mut ValueUi<'_>,
) {
    if ui.available_width() < 2.0 * TEMPLATE_COLUMN_MIN_WIDTH {
        for (section, rows) in sections {
            let height = draw_template_section(ui, *section, rows, form, errors, values);
            heights.insert(*section, height);
        }
        return;
    }
    let measured: Option<Vec<f32>> = sections
        .iter()
        .map(|(section, _)| heights.get(section).copied())
        .collect();
    let estimates =
        measured.unwrap_or_else(|| sections.iter().map(|(_, rows)| rows.len() as f32).collect());
    let left = left_column_sections(&estimates).min(sections.len());
    let (left, right) = sections.split_at(left);
    ui.columns(2, |columns| {
        if let [left_ui, right_ui] = columns {
            for (ui, part) in [(left_ui, left), (right_ui, right)] {
                for (section, rows) in part {
                    let height = draw_template_section(ui, *section, rows, form, errors, values);
                    heights.insert(*section, height);
                }
            }
        }
    });
}

/// One section of the template window's form (T293): a heading bar with its name, not
/// collapsible, then its rows; Creator's Contact Info's and Location Created's sub-fields
/// indented under their heading. Drawn inside `push_id(section)`, so its widgets keep their ids
/// in either column. Returns its height in points.
fn draw_template_section(
    ui: &mut egui::Ui,
    section: EditorSection,
    rows: &[TemplateRow],
    form: &mut TemplateForm,
    errors: &[TemplateFieldError],
    values: &mut ValueUi<'_>,
) -> f32 {
    ui.push_id(("template-section", section), |ui| {
        egui::Frame::NONE
            .fill(ui.visuals().faint_bg_color)
            .inner_margin(egui::Margin::symmetric(4, 2))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    egui::RichText::new(editor_text(&EditorText::SectionHeading(section))).strong(),
                );
            });
        ui.add_space(PANEL_ROW_SPACING);
        for row in rows {
            match *row {
                TemplateRow::Heading(_) => {
                    ui.label(egui::RichText::new(row.label()).strong());
                }
                TemplateRow::Item(
                    item @ (TemplateItem::ContactField(_) | TemplateItem::LocationField(_)),
                ) => {
                    ui.indent(("template-item", item), |ui| {
                        draw_template_item(ui, item, form, errors, values);
                    });
                }
                TemplateRow::Item(item) => draw_template_item(ui, item, form, errors, values),
            }
        }
        ui.add_space(PANEL_ROW_SPACING);
    })
    .response
    .rect
    .height()
}

/// One item of the template window's form (T293): a row with its check box (T291's hover text),
/// its name (with the field's own tooltip where it has one), its + box where it has one, and
/// Copyrighted's own check box; then the field as the metadata window draws it (a one-line or
/// long text, a "▼" field, a choice list), a Location Created sub-field as a one-line field, or
/// a structure list without its name. Then the item's errors of the last refused save.
fn draw_template_item(
    ui: &mut egui::Ui,
    item: TemplateItem,
    form: &mut TemplateForm,
    errors: &[TemplateFieldError],
    values: &mut ValueUi<'_>,
) {
    ui.horizontal_wrapped(|ui| {
        let mut checked = form.checked(item);
        let check = with_field_border(ui, |ui| ui.add(egui::Checkbox::without_text(&mut checked)))
            .on_hover_text(template_text(&TemplateText::CheckHover));
        if check.changed() {
            form.set_checked(item, checked);
        }
        let label = ui.label(egui::RichText::new(item.label()).strong());
        if let TemplateItem::Field(field) | TemplateItem::ContactField(field) = item
            && let Some(tooltip) = field.tooltip()
        {
            label.on_hover_text(tooltip);
        }
        if item.has_add_box() {
            let mut added = form.added(item);
            let add = with_field_border(ui, |ui| {
                ui.checkbox(&mut added, template_text(&TemplateText::AddLabel))
            })
            .on_hover_text(template_text(&TemplateText::AddHover));
            if add.changed() {
                form.set_added(item, added);
            }
        }
        if let TemplateItem::Field(field) = item
            && field.check_box()
        {
            let mut on = form.form().checked(field);
            if with_field_border(ui, |ui| ui.add(egui::Checkbox::without_text(&mut on))).changed() {
                form.form_mut().set_checked(field, on);
            }
        }
    });
    match item {
        TemplateItem::Field(field) | TemplateItem::ContactField(field) => {
            if !field.check_box() {
                draw_template_field(ui, form.form_mut(), field, values);
            }
        }
        TemplateItem::LocationField(sub) => {
            if let Some(text) = form
                .form_mut()
                .list_text_mut(EditorForm::LOCATION_CREATED, 0, sub)
            {
                with_field_border(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(text)
                            .id_salt(("template-location", sub))
                            .desired_width(f32::INFINITY),
                    )
                });
            }
        }
        TemplateItem::List(list) => {
            let saved: Vec<SavedListError<'_>> = errors
                .iter()
                .filter(|error| error.item == item)
                .filter_map(|error| {
                    error
                        .entry
                        .map(|(entry, field)| (entry, field, error.text.as_str()))
                })
                .collect();
            draw_structure_list_body(ui, form.form_mut(), list, &saved);
        }
    }
    let error_color = ui.visuals().error_fg_color;
    for error in errors
        .iter()
        .filter(|error| error.item == item && error.entry.is_none())
    {
        ui.add(egui::Label::new(egui::RichText::new(&error.text).color(error_color)).wrap());
    }
    ui.add_space(PANEL_ROW_SPACING);
}

/// A field of the template window's form as the metadata window draws it (T293): a choice list,
/// a field with a "▼" (the same recent and own values), or a text box, several lines for the long
/// texts. The text box's id is its field's, so it keeps the focus when its section moves to the
/// other column.
fn draw_template_field(
    ui: &mut egui::Ui,
    form: &mut EditorForm,
    field: EditorField,
    values: &mut ValueUi<'_>,
) {
    if field.choice_list().is_some() {
        draw_choice_list(ui, form, field);
    } else if form.values_shown(field) {
        draw_values_field(ui, form, field, values);
    } else if let Some(text) = form.text_mut(field) {
        let edit = if field.multiline() {
            egui::TextEdit::multiline(text).desired_rows(3)
        } else {
            egui::TextEdit::singleline(text)
        };
        with_field_border(ui, |ui| {
            ui.add(
                edit.id_salt(("template-field", field))
                    .desired_width(f32::INFINITY),
            )
        });
    }
}

/// The drop-down of a choice-list field (ADR 0017 U10d-Q3, T128): the form's entries (the empty
/// entry, the vocabulary's values, an unknown or retired value of the file), the field's value
/// selected, each entry's full URI as its tooltip. As wide as the window; the entries wrap.
fn draw_choice_list(ui: &mut egui::Ui, form: &mut EditorForm, field: EditorField) {
    let entries = form.choice_entries(field);
    let current = form.text(field).to_string();
    let selected = entries
        .iter()
        .find(|entry| entry.value == current)
        .map(|entry| entry.text.clone())
        .unwrap_or_default();
    let mut chosen = None;
    egui::ComboBox::from_id_salt(("metadata-window-choice", field))
        .selected_text(selected)
        .width(ui.available_width())
        .wrap_mode(egui::TextWrapMode::Wrap)
        .show_ui(ui, |ui| {
            for entry in &entries {
                let response = ui.selectable_label(entry.value == current, &entry.text);
                let response = match &entry.tooltip {
                    Some(tooltip) => response.on_hover_text(tooltip),
                    None => response,
                };
                if response.clicked() {
                    chosen = Some(entry.value.clone());
                }
            }
        });
    if let Some(value) = chosen {
        form.set_choice(field, &value);
    }
}

fn draw_capture_inputs(ui: &mut egui::Ui, window: &mut CaptureWindow) {
    use CaptureWindowText as Text;

    let mut inputs = window.inputs().clone();
    for group in window.groups() {
        let mut ticked = !inputs.unticked.contains(&group.key);
        if with_field_border(ui, |ui| {
            ui.checkbox(&mut ticked, camera_group_text(&group.key, group.count))
        })
        .changed()
        {
            if ticked {
                inputs.unticked.retain(|key| key != &group.key);
            } else {
                inputs.unticked.push(group.key.clone());
            }
        }
    }
    ui.horizontal_wrapped(|ui| {
        with_field_border(ui, |ui| {
            ui.radio_value(
                &mut inputs.use_known_time,
                false,
                capture_window_text(Text::Shift),
            )
        });
        with_field_border(ui, |ui| {
            ui.radio_value(
                &mut inputs.use_known_time,
                true,
                capture_window_text(Text::KnownTime),
            )
        });
    });
    if inputs.use_known_time {
        button_row(ui, true, |ui| {
            let label = ui.label(capture_window_text(Text::KnownTime));
            with_field_border(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut inputs.known_time).desired_width(170.0))
            })
            .labelled_by(label.id);
            if window.reference_block().is_none() && parse_known_time(&inputs.known_time).is_none()
            {
                ui.label(known_time_error_text());
            }
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            with_field_border(ui, |ui| {
                ui.radio_value(
                    &mut inputs.backwards,
                    false,
                    capture_window_text(Text::Forwards),
                )
            });
            with_field_border(ui, |ui| {
                ui.radio_value(
                    &mut inputs.backwards,
                    true,
                    capture_window_text(Text::Backwards),
                )
            });
        });
        for (field, text) in inputs.shift_fields.iter_mut().zip([
            Text::Days,
            Text::Hours,
            Text::Minutes,
            Text::Seconds,
        ]) {
            button_row(ui, true, |ui| {
                let label = ui.label(capture_window_text(text));
                with_field_border(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(field).desired_width(85.0))
                })
                .labelled_by(label.id);
                if parse_shift_field(field).is_none() {
                    ui.label(shift_field_error_text());
                }
            });
        }
    }
    if let Some(block) = window.reference_block() {
        ui.label(known_time_block_text(block));
    } else if let Some(shift) = window.shift() {
        ui.label(shift_text(&shift_parts(shift)));
    }
    button_row(ui, true, |ui| {
        let label = ui.label(capture_window_text(Text::Zone));
        with_field_border(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut inputs.zone)
                    .desired_width(170.0)
                    .hint_text(capture_window_text(Text::ZoneHint)),
            )
        })
        .labelled_by(label.id);
        if let Err(error) = parse_zone(&inputs.zone) {
            ui.label(zone_error_text(&error));
        }
    });
    if window.update_inputs(inputs) {
        ui.ctx().request_repaint();
    }
}

fn draw_capture_plan(ui: &mut egui::Ui, plan: &ReadyShift) {
    ui.add_space(PANEL_ROW_SPACING);
    for row in plan.rows.iter().take(SHIFT_LIST_LIMIT) {
        ui.label(shift_row_text(
            &image_name(&row.path),
            row.old.as_str(),
            row.new.as_str(),
            row.change.zone_minutes,
        ));
    }
    if plan.rows.len() > SHIFT_LIST_LIMIT {
        ui.label(more_rows_text(plan.rows.len() - SHIFT_LIST_LIMIT));
    }
    if plan.no_time > 0 {
        ui.label(no_time_count_text(plan.no_time));
    }
    if plan.unsupported > 0 {
        ui.label(unsupported_count_text(plan.unsupported));
    }
    for path in &plan.shared_sidecar {
        ui.label(shared_sidecar_text(&image_name(path)));
    }
    for path in &plan.out_of_range {
        ui.label(out_of_range_text(&image_name(path)));
    }
    ui.label(shift_count_text(
        plan.rows.len(),
        plan.sidecars,
        plan.image_files,
    ));
    if plan.image_files > 0 {
        ui.label(image_files_changed_text());
    }
    ui.label(date_created_rule_text());
    if plan.unchosen_partners > 0 {
        ui.label(unchosen_partners_text(plan.unchosen_partners));
    }
}

/// One path as `resolve_paths` resolves it: a relative path is taken from `cwd`, an absolute one
/// stays as it is.
fn resolve_path(cwd: &Path, path: &Path) -> PathBuf {
    cwd.join(path)
}

fn metadata_key(path: &Path, cwd: Option<&Path>) -> PathBuf {
    cwd.map_or_else(|| path.to_path_buf(), |cwd| resolve_path(cwd, path))
}

fn export_key(image: &Path, relative: &Path, cwd: Option<&Path>) -> PathBuf {
    export_path(&metadata_key(image, cwd), relative)
}

fn export_path(original: &Path, relative: &Path) -> PathBuf {
    original
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(relative)
}

fn shown_paths(
    paths: Vec<PathBuf>,
    mut export_of: impl FnMut(&Path) -> Option<PathBuf>,
) -> Vec<PathBuf> {
    paths
        .into_iter()
        .map(|path| export_of(&path).unwrap_or(path))
        .collect()
}

fn shown_paths_with_export_times(
    paths: Vec<PathBuf>,
    mut export_of: impl FnMut(&Path) -> Option<(PathBuf, Option<SystemTime>)>,
) -> (Vec<PathBuf>, HashMap<PathBuf, Option<SystemTime>>) {
    let mut times = HashMap::new();
    let paths = shown_paths(paths, |original| {
        let (path, modified) = export_of(original)?;
        times.insert(path.clone(), modified);
        Some(path)
    });
    (paths, times)
}

/// Exports present in both lists whose modification time changed (T424).
fn rewritten_exports(
    given: &HashMap<PathBuf, Option<SystemTime>>,
    now: &HashMap<PathBuf, Option<SystemTime>>,
) -> Vec<PathBuf> {
    given
        .iter()
        .filter_map(|(path, before)| {
            now.get(path)
                .filter(|&after| after != before)
                .map(|_| path.clone())
        })
        .collect()
}

fn lower_file_name(path: &Path) -> Option<String> {
    Some(path.file_name()?.to_str()?.to_lowercase())
}

fn hidden_tab_files(files: &[PathBuf], names: &HashMap<String, String>) -> HashSet<PathBuf> {
    if names.is_empty() {
        return HashSet::new();
    }
    files
        .iter()
        .filter(|path| lower_file_name(path).is_some_and(|name| names.contains_key(&name)))
        .cloned()
        .collect()
}

fn original_index(
    files: &[PathBuf],
    current: usize,
    hidden: &HashMap<String, String>,
) -> Option<usize> {
    let original = hidden.get(&lower_file_name(files.get(current)?)?)?;
    files
        .iter()
        .position(|path| lower_file_name(path).as_ref() == Some(original))
}

/// The shown rating of a tab file, looked up by the resolved path the metadata cache keys by (a
/// folder given as a relative path on the command line has relative files). Without a current
/// folder (`cwd` is `None`) the path is looked up as it is.
fn shown_rating<'a>(
    metadata: &'a MetadataCache,
    cwd: Option<&Path>,
    path: &Path,
) -> Option<&'a Rating> {
    match cwd {
        Some(cwd) if !path.is_absolute() => metadata.shown_rating(&resolve_path(cwd, path)),
        _ => metadata.shown_rating(path),
    }
}

/// The file's own Exif orientation of `path`, read on the UI thread (one header read) when the
/// orientation reader cannot answer (T237); `None` only when the read fails.
fn embedded_orientation(path: &Path) -> Option<u16> {
    rawstride_raw::inspect(path)
        .ok()
        .map(|info| info.orientation)
}

/// The XMP orientation read for a tab file (ADR 0024 §2.4, T232), looked up by the resolved path
/// as `shown_rating` does.
fn read_orientation(metadata: &MetadataCache, cwd: Option<&Path>, path: &Path) -> Option<u16> {
    match cwd {
        Some(cwd) if !path.is_absolute() => metadata.orientation(&resolve_path(cwd, path)),
        _ => metadata.orientation(path),
    }
}

/// The `rating_of` of the filter (`Tab::refilter`, `rated`, `grid_move`, `click`): `shown_rating`
/// of each tab file.
fn tab_rating<'a>(
    metadata: &'a MetadataCache,
    cwd: Option<&'a Path>,
) -> impl Fn(&Path) -> Option<Rating> + 'a {
    move |path| shown_rating(metadata, cwd, path).cloned()
}

/// The `pending` of `Tab::relist` (ADR 0026 F1, T240 point 5, T242, T251): whether RawStride is
/// writing a tab file (`MetadataCache::write_pending`: a rating or rotation write, an editor
/// save or a write of "Apply to All Marked"), looked up by the resolved path as `shown_rating`
/// does. Such a file counts as listed, since the safe write may rename it away for a moment. It is
/// used by every listing of a tab: Reload Folder, `relist_tabs` after a batch or an undo, and the
/// listings the folder watcher starts. Accepted edge (T251): a move waits only for `is_pending`,
/// so a file moved while "Apply to All Marked" still has it pending counts as listed and stays in
/// the source tab until the next listing.
fn tab_pending<'a>(
    metadata: &'a MetadataCache,
    cwd: Option<&'a Path>,
) -> impl Fn(&Path) -> bool + 'a {
    move |path| match cwd {
        Some(cwd) if !path.is_absolute() => metadata.write_pending(&resolve_path(cwd, path)),
        _ => metadata.write_pending(path),
    }
}

/// How far a metadata group is read for the active tab (ADR 0022 S4-Q7, T345): not at all, over
/// the applied filter's star and label list, or over the whole folder for an open value list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReadScope {
    None,
    Filter,
    Folder,
}

/// The Exif and IPTC read scopes for the applied filter and the draft's open value lists.
fn filter_read_scopes(filter: &MetaFilter, window: Option<&FilterDraft>) -> (ReadScope, ReadScope) {
    let list_groups = window.map_or_else(Vec::new, FilterDraft::list_groups);
    let scope = |group| {
        if list_groups.contains(&group) {
            ReadScope::Folder
        } else if filter.needs(group) {
            ReadScope::Filter
        } else {
            ReadScope::None
        }
    };
    (scope(Group::Exif), scope(Group::Iptc))
}

/// The order of a tab's filter reads: from the current image, wrapping over the files that
/// pass the star and label filter.
fn filter_read_order(
    tab: &Tab,
    ratings_ready: bool,
    rating_of: &dyn Fn(&Path) -> Option<Rating>,
) -> Vec<PathBuf> {
    let list = tab.star_label_list(ratings_ready, rating_of);
    let eligible: HashSet<_> = list.iter().copied().collect();
    read_order(tab.files.len(), &list, tab.current, |i| {
        !eligible.contains(&i)
    })
    .into_iter()
    .filter_map(|i| tab.files.get(i).cloned())
    .collect()
}

/// Gives a value list the star and label candidates first, then the rest of the folder.
fn folder_read_order(
    tab: &Tab,
    ratings_ready: bool,
    rating_of: &dyn Fn(&Path) -> Option<Rating>,
) -> Vec<PathBuf> {
    let list = tab.star_label_list(ratings_ready, rating_of);
    read_order(tab.files.len(), &list, tab.current, |_| false)
        .into_iter()
        .filter_map(|i| tab.files.get(i).cloned())
        .collect()
}

/// The status of a value list over the whole folder, from the read, total and unreadable counts.
fn value_list_progress_text((read, total, unreadable): (usize, usize, usize)) -> Option<String> {
    let done = read + unreadable;
    if done < total {
        Some(reading_metadata_text(done, total))
    } else {
        unreadable_images_text(unreadable)
    }
}

/// Whether the active tab is refiltered after the filter's reads (ADR 0022 S3-Q3, T344 point
/// 4a): IPTC answers came, a chunk ended, or Exif answers came while the filter needs Exif.
fn filter_read_changed(had_answers: bool, ended: bool, exif_arrived: bool) -> bool {
    had_answers || ended || exif_arrived
}

/// Draws one row of the filter window (field, condition, value, Remove) and what it still
/// misses; true when Remove was clicked.
fn draw_filter_row(ui: &mut egui::Ui, row: &mut DraftRow, tab: &Tab) -> bool {
    let mut remove = false;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("field")
            .selected_text(field_label(row.field()))
            .show_ui(ui, |ui| {
                for group in [Group::Name, Group::Exif, Group::Iptc] {
                    ui.strong(group_label(group));
                    for field in FilterField::ALL
                        .into_iter()
                        .filter(|field| field.group() == group)
                    {
                        if ui
                            .selectable_label(row.field() == field, field_label(field))
                            .clicked()
                        {
                            row.set_field(field);
                        }
                    }
                }
            });
        let field = row.field();
        egui::ComboBox::from_id_salt("condition")
            .selected_text(condition_text(row.kind()))
            .show_ui(ui, |ui| {
                for &kind in field.kinds() {
                    if ui
                        .selectable_label(row.kind() == kind, condition_text(kind))
                        .clicked()
                    {
                        row.set_kind(kind);
                    }
                }
            });
        draw_filter_operand(ui, row, tab);
        remove = ui.button(filter_text(FilterText::Remove)).clicked();
    });
    if let Err(missing) = row.to_row() {
        ui.colored_label(ui.visuals().error_fg_color, missing_text(missing));
    }
    remove
}

/// Draws a row's value: one text field, two in the order of `between_parts`, the file types'
/// check boxes, or the value list counted from what the tab has read (S4-Q6, S4-Q7).
fn draw_filter_operand(ui: &mut egui::Ui, row: &mut DraftRow, tab: &Tab) {
    let field = row.field();
    let edit = |ui: &mut egui::Ui, text: &mut String, width| {
        with_field_border(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .desired_width(width)
                    .hint_text(value_hint(field).unwrap_or_default()),
            )
        });
    };
    match row.kind() {
        ConditionKind::Contains
        | ConditionKind::Is
        | ConditionKind::IsNot
        | ConditionKind::AtLeast
        | ConditionKind::AtMost => edit(ui, row.text_mut(), 130.0),
        ConditionKind::Between => {
            for part in between_parts() {
                match part {
                    BetweenPart::Low => edit(ui, row.text_mut(), 95.0),
                    BetweenPart::High => edit(ui, row.text2_mut(), 95.0),
                    BetweenPart::Text(text) => {
                        ui.label(text);
                    }
                }
            }
        }
        ConditionKind::OneOf if field == FilterField::FileType => {
            for value in FILE_TYPES {
                let mut picked = row
                    .picks()
                    .iter()
                    .any(|pick| pick.eq_ignore_ascii_case(value));
                if with_field_border(ui, |ui| ui.checkbox(&mut picked, value)).changed() {
                    row.toggle_pick(value);
                }
            }
        }
        ConditionKind::OneOf if field.has_value_list() => {
            let counts = tab.filter_values.value_counts(field, &tab.files);
            let entries = list_entries(&counts, row.picks());
            ui.vertical(|ui| {
                if entries.is_empty() {
                    ui.label(filter_text(FilterText::NoValues));
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("values")
                        .max_height(120.0)
                        .show(ui, |ui| {
                            for (value, count, mut picked) in entries {
                                if with_field_border(ui, |ui| {
                                    ui.checkbox(&mut picked, value_count_text(&value, count))
                                })
                                .changed()
                                {
                                    row.toggle_pick(&value);
                                }
                            }
                        });
                }
                if let Some(text) =
                    value_list_progress_text(tab.filter_values.counts(field.group(), &tab.files))
                {
                    ui.label(text);
                }
            });
        }
        ConditionKind::OneOf | ConditionKind::IsEmpty => {}
    }
}

/// The progress of an active metadata filter over its star and label candidates: every group the
/// search and the rows need (ADR 0022 S4-Q8).
fn search_counts(
    tab: &Tab,
    ratings_ready: bool,
    rating_of: &dyn Fn(&Path) -> Option<Rating>,
) -> Option<SearchCounts> {
    if !tab.meta_filter.is_active() {
        return None;
    }
    let files: Vec<_> = tab
        .star_label_list(ratings_ready, rating_of)
        .into_iter()
        .filter_map(|i| tab.files.get(i).cloned())
        .collect();
    Some(tab.filter_values.filter_counts(&tab.meta_filter, &files))
}

fn search_waiting(
    tab: &Tab,
    ratings_ready: bool,
    rating_of: &dyn Fn(&Path) -> Option<Rating>,
) -> bool {
    search_counts(tab, ratings_ready, rating_of).is_some_and(|counts| counts.done < counts.total)
}

/// Ctrl+A in the contact sheet: marks every visible image (ADR 0014 §4.5).
/// With nothing visible, leaves the marks kept while ratings or metadata are unknown.
fn select_all(tab: Option<&mut Tab>) {
    if let Some(tab) = tab.filter(|tab| !tab.visible.is_empty()) {
        tab.selection.all(&tab.visible);
    }
}

/// One entry of a filter read's answer: dropped and read again when a write is pending (S2-Q6).
fn apply_filter_answer(
    tabs: &mut Tabs,
    cwd: Option<&Path>,
    path: &Path,
    result: Result<&rawstride_metadata::FilterValues, &str>,
    write_pending: bool,
) {
    if write_pending {
        tabs.forget_iptc(cwd, path);
    } else {
        tabs.record_iptc(cwd, path, result);
    }
}

/// What `sort_tabs` did to the active tab (T242).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortChange {
    /// No file of the active tab changed place.
    Unchanged,
    /// A new order moved a file (`SortFollow::Reordered { moved: true }`).
    Reordered,
    /// Waiting files were placed and a file moved (`SortFollow::Placed { moved: true }`): the
    /// contact sheet keeps its top image (ADR 0026 §2 point 5).
    Placed,
}

/// Whether "Reload Folder" can be chosen (ADR 0026 F1, T242): the active tab has a folder, also
/// one with no images (F5 is how it shows new files), and no batch of moves, undo or delete runs
/// (`busy`), since a reload then could list a file on its way.
fn reload_enabled(tab: Option<&Tab>, busy: bool) -> bool {
    !busy && tab.is_some_and(|tab| tab.folder.is_some())
}

/// Whether the preview must go back to the contact sheet (ADR 0014 §2.3, T242 point 9.1): the
/// active tab shows the preview, nothing is visible, and the ratings are ready, so nothing will be
/// shown by them. The preview also waits for the search's pending IPTC reads.
fn preview_must_leave(tab: Option<&Tab>, ratings_ready: bool, search_waiting: bool) -> bool {
    ratings_ready
        && !search_waiting
        && tab.is_some_and(|tab| tab.mode == ViewMode::Loupe && tab.visible.is_empty())
}

/// `Tab::relist`, and the image an undo brings back made current also when the listing brought
/// nothing new and took nothing away (T242): `relist` then returns early without using
/// `current`, so `replace_files` with the same files makes it current, as the undo did before
/// the placement. `current` is in the tab's own form.
#[allow(clippy::too_many_arguments)]
fn relist_tab(
    tab: &mut Tab,
    listed: Vec<PathBuf>,
    current: Option<&Path>,
    pending: &dyn Fn(&Path) -> bool,
    order: SortOrder,
    ratings_ready: bool,
    rating_of: &dyn Fn(&Path) -> Option<Rating>,
    modified_of: &dyn Fn(&Path) -> Option<SystemTime>,
) -> Relisted {
    let relisted = tab.relist(
        listed,
        current,
        pending,
        order,
        ratings_ready,
        rating_of,
        modified_of,
    );
    if !relisted.changed()
        && let Some(current) = current
        && tab.files.iter().any(|file| file == current)
    {
        let files = tab.files.clone();
        tab.replace_files(files, Some(current), ratings_ready, rating_of);
    }
    relisted
}

/// The decision of "Reload Folder" on the active tab (ADR 0026 §2, §3.1, T242): `listing` is
/// `list_folder`'s result for the tab's folder, in the tab's own form. A listing that failed
/// leaves the tab unchanged and gives `Err` with `folder_gone_text` (F-Q4). Otherwise the tab is
/// relisted (`relist_tab`, no file made current; `pending` names the files RawStride is writing,
/// which count as listed) and `Ok` holds the status text to show when the current image was
/// removed (`removed_by_another_program_text`, F-Q5), else `None`. A tab without a folder:
/// `Ok(None)`, nothing changed.
#[allow(clippy::too_many_arguments)]
fn reload_tab(
    tab: &mut Tab,
    listing: Result<Vec<PathBuf>, String>,
    pending: &dyn Fn(&Path) -> bool,
    order: SortOrder,
    ratings_ready: bool,
    rating_of: &dyn Fn(&Path) -> Option<Rating>,
    modified_of: &dyn Fn(&Path) -> Option<SystemTime>,
) -> Result<Option<String>, String> {
    let relisted = list_into_tab(
        tab,
        listing,
        pending,
        order,
        ratings_ready,
        rating_of,
        modified_of,
    )?;
    Ok(relisted
        .current_removed
        .as_deref()
        .map(removed_by_another_program_text))
}

/// One listing of a tab's folder applied to the tab (ADR 0026 F3, T251), used by Reload Folder
/// (`reload_tab`) and by the listings the folder watcher starts (`list_active_from_disk`):
/// `listing` is `list_folder`'s result for the tab's folder, in the tab's own form. A listing that
/// failed leaves the tab unchanged and gives `Err` with `folder_gone_text` (F-Q4; also a folder
/// renamed or moved while open). Otherwise the tab is relisted with `relist_tab` (no file made
/// current; a file `pending` names counts as listed) and its `Relisted` returned. A tab without a
/// folder: `Ok` with nothing changed.
#[allow(clippy::too_many_arguments)]
fn list_into_tab(
    tab: &mut Tab,
    listing: Result<Vec<PathBuf>, String>,
    pending: &dyn Fn(&Path) -> bool,
    order: SortOrder,
    ratings_ready: bool,
    rating_of: &dyn Fn(&Path) -> Option<Rating>,
    modified_of: &dyn Fn(&Path) -> Option<SystemTime>,
) -> Result<Relisted, String> {
    let Some(folder) = tab.folder.clone() else {
        return Ok(Relisted::default());
    };
    let Ok(listed) = listing else {
        return Err(folder_gone_text(&folder));
    };
    Ok(relist_tab(
        tab,
        listed,
        None,
        pending,
        order,
        ratings_ready,
        rating_of,
        modified_of,
    ))
}

/// Whether RawStride's own work holds back a listing of `folder` from disk (ADR 0026 F3, T251):
/// a batch of moves or an undo runs or waits (`moves_busy`), a delete runs (`delete_busy`), a
/// dialog that holds the program is open (`dialog_open`), or `folder` is the destination of a
/// running import or inside it (`inside_lexically`, no file access). These change the tabs
/// themselves when they end (`replace_tab_files`, `relist_tabs`, an import's `Placed`), and
/// while they run a file can be missing for a moment (a file on its way in a move, an import's
/// `.pwpart` renamed and its template written by the safe write (a temporary copy that then
/// replaces the file)), which a listing would report as removed by another program. While held,
/// the tab's `changed_on_disk` is kept, and the folder is listed once the hold ends
/// (`follow_disk_changes` runs every frame).
fn disk_listing_held(
    moves_busy: bool,
    delete_busy: bool,
    dialog_open: bool,
    import_destination: Option<&Path>,
    folder: &Path,
) -> bool {
    moves_busy
        || delete_busy
        || dialog_open
        || import_destination.is_some_and(|destination| inside_lexically(folder, destination))
}

/// What an import's placed group does to its folder's tabs (ADR 0026 §3.4, T260).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlacedTabs {
    /// The folder has tabs: each gets the group's images.
    Fill,
    /// The folder has no tab and this is its first group, made active (F-Q10): it opens as the
    /// active tab.
    OpenActive,
    /// The folder has no tab and this is its first group, not made active: it opens behind the
    /// active tab.
    OpenBehind,
    /// The folder has no tab and had images placed before: the user closed its tab during the
    /// import, so it is not opened again.
    Closed,
}

/// The choice of `PlacedTabs` for one placed group (ADR 0026 §3.4, T260, T262): `has_tab` when a
/// tab shows its folder, `first_in_folder` when no image of the folder was placed earlier in the
/// import (`PlacedInFolder::first`), `make_active` when the group is made active (F-Q10).
fn placed_tabs(has_tab: bool, first_in_folder: bool, make_active: bool) -> PlacedTabs {
    match (has_tab, first_in_folder, make_active) {
        (true, _, _) => PlacedTabs::Fill,
        (false, true, true) => PlacedTabs::OpenActive,
        (false, true, false) => PlacedTabs::OpenBehind,
        (false, false, _) => PlacedTabs::Closed,
    }
}

/// A folder's listing while an import runs (ADR 0026 §3.4, T260): without the images `import`
/// has not shown yet (`ImportTabs::leave_out_waiting`); unchanged without an import.
fn leave_out_waiting(import: Option<&ImportTabs>, listing: Vec<PathBuf>) -> Vec<PathBuf> {
    match import {
        Some(import) => import.leave_out_waiting(listing),
        None => listing,
    }
}

/// `list_folder`'s files and position for `open` while an import may run (ADR 0026 §3.4, T260):
/// the files without the images `import` has not shown yet, and the position found again in
/// them. With `file_opened` (a file was opened, `pos` its index in `files`), the same path's new
/// index, or the first file when it was left out; otherwise `pos` within the new files.
fn opened_during_import(
    import: Option<&ImportTabs>,
    files: Vec<PathBuf>,
    pos: usize,
    file_opened: bool,
) -> (Vec<PathBuf>, usize) {
    let Some(import) = import else {
        return (files, pos);
    };
    let opened = file_opened.then(|| files.get(pos).cloned()).flatten();
    let files = import.leave_out_waiting(files);
    let pos = match opened {
        Some(opened) => files.iter().position(|file| *file == opened).unwrap_or(0),
        None => files.len().checked_sub(1).map_or(0, |last| pos.min(last)),
    };
    (files, pos)
}

/// The status text after a listing the folder watcher started (ADR 0026 §3.3, F-Q5, F-Q9, T251):
/// the current image removed has its own text (`removed_by_another_program_text`, as Reload
/// Folder), otherwise how many images came and went (`folder_changed_text`); `None` when nothing
/// changed. No sound and no dialog.
fn disk_change_text(relisted: &Relisted) -> Option<String> {
    match &relisted.current_removed {
        Some(file) => Some(removed_by_another_program_text(file)),
        None => folder_changed_text(relisted.added, relisted.removed),
    }
}

/// Returns whether the active filter needs updating, or `None` if no reads arrived.
fn deliver_capture_reads(tabs: &mut Tabs, metadata: &mut MetadataCache) -> Option<bool> {
    let reads = metadata.take_capture_reads();
    if reads.is_empty() {
        return None;
    }
    let cwd = std::env::current_dir().ok();
    Some(
        tabs.record_xmp_captures(
            cwd.as_deref(),
            reads
                .into_iter()
                .map(|(path, time)| (path, time.as_deref().and_then(CaptureTime::parse)))
                .collect(),
        ),
    )
}

/// Whether a capture-time write's answer may have changed the file itself, so what was read from
/// it is read again: an answer without a new time (the write may or may not have happened), or a
/// written file that is not a RAW (a RAW's write changes only its sidecar; ADR 0020 C5, T391).
fn capture_answer_changes_file(answer: &CaptureAnswer) -> bool {
    answer.new.is_none() || !rawstride_metadata::supports_sidecar(&answer.path)
}

/// Matches the worker's absolute paths to the spellings used by the tab reader.
fn capture_reread_paths(
    tabs: &[Tab],
    cwd: Option<&Path>,
    answers: &[CaptureAnswer],
) -> HashSet<PathBuf> {
    let reread: HashSet<&Path> = answers
        .iter()
        .filter(|answer| capture_answer_changes_file(answer))
        .map(|answer| answer.path.as_path())
        .collect();
    if reread.is_empty() {
        return HashSet::new();
    }
    tabs.iter()
        .flat_map(|tab| &tab.files)
        .filter(|file| {
            reread.contains(file.as_path())
                || (!file.is_absolute()
                    && cwd.is_some_and(|cwd| reread.contains(resolve_path(cwd, file).as_path())))
        })
        .cloned()
        .collect()
}

#[derive(Default)]
struct EmbeddedCaptureReads {
    capture_in_flight: HashSet<PathBuf>,
    /// Once a newer read is queued, all earlier outstanding answers for that path are stale.
    discard: HashMap<PathBuf, usize>,
    capture_reasked: HashSet<PathBuf>,
}

impl EmbeddedCaptureReads {
    fn rereads_in_flight(&self, xmp_pending: bool) -> bool {
        xmp_pending || !self.capture_reasked.is_empty()
    }

    fn requested(&mut self, path: PathBuf, reread: bool, sent: bool) -> Option<CaptureRead> {
        if !sent {
            self.capture_in_flight.remove(&path);
            self.discard.remove(&path);
            self.capture_reasked.remove(&path);
            return Some(CaptureRead {
                path,
                time: None,
                exif: None,
            });
        }
        if reread {
            self.capture_reasked.insert(path.clone());
        }
        if !self.capture_in_flight.insert(path.clone()) {
            *self.discard.entry(path).or_default() += 1;
        }
        None
    }

    fn accept(&mut self, path: &Path) -> bool {
        if let Some(earlier) = self.discard.get_mut(path) {
            *earlier -= 1;
            if *earlier == 0 {
                self.discard.remove(path);
            }
            return false;
        }
        self.capture_reasked.remove(path);
        self.capture_in_flight.remove(path)
    }
}

/// Keep the latest result and apply its sort once both kinds of rereads have finished.
fn finish_capture_sort(
    tabs: &mut Tabs,
    order: SortOrder,
    kept: &mut Option<CaptureBatchDone>,
    sort_due: &mut bool,
    done: Option<CaptureBatchDone>,
    rereads_pending: bool,
) {
    if let Some(done) = done {
        *kept = Some(done);
        *sort_due = true;
    }
    if *sort_due && !rereads_pending {
        *sort_due = false;
        if order.key == SortKey::Capture {
            tabs.forget_sort();
        }
    }
}

/// Whether the active capture sort still waits for a read. Once sorted, only the files waiting
/// to be placed need another frame (ADR 0020 C2).
fn capture_sort_waiting(tab: &Tab, order: SortOrder) -> bool {
    if order.key != SortKey::Capture {
        return false;
    }
    let waiting = if tab.sorted == Some(order) {
        &tab.unplaced
    } else {
        &tab.files
    };
    waiting.iter().any(|path| !tab.capture.is_read(path))
}

/// The capture times to ask for in the active tab under `order` (U14-Q4, ADR 0026 F-Q6, T242):
/// when the tab is in `order` already, only its waiting (`unplaced`) files not read or asked for
/// yet, so they are placed when they come; otherwise every file not read or asked for yet, the
/// shown images first (`read_order`).
fn capture_requests(tab: &Tab, order: SortOrder, in_flight: &HashSet<PathBuf>) -> Vec<PathBuf> {
    let wanted = |path: &PathBuf| !tab.capture.embedded_read(path) && !in_flight.contains(path);
    if tab.sorted == Some(order) {
        return tab
            .unplaced
            .iter()
            .filter(|path| wanted(path))
            .cloned()
            .collect();
    }
    read_order(tab.files.len(), &tab.visible, tab.current, |index| {
        tab.files.get(index).is_none_or(|path| !wanted(path))
    })
    .into_iter()
    .filter_map(|index| tab.files.get(index).cloned())
    .collect()
}

/// The contact sheet as `draw_grid` laid it out in one frame (T242).
#[derive(Clone, Copy, Debug, PartialEq)]
struct GridView {
    /// The scroll offset (`viewport.min.y`).
    offset: f32,
    /// The view's height.
    height: f32,
    /// The column count used.
    columns: usize,
    /// The cell size (`thumb_size`).
    cell_size: u32,
}

/// What the contact sheet showed of one tab in a frame (ADR 0026 §2 point 5, T242): the tab's
/// index and folder, the scroll offset, the column count, the position in `visible` of the image
/// at the top, and the paths of the shown images from that position on (two screens' worth).
#[derive(Clone, Debug, Default, PartialEq)]
struct GridNote {
    tab: usize,
    folder: Option<PathBuf>,
    offset: f32,
    columns: usize,
    top: usize,
    from_top: Vec<PathBuf>,
}

/// The note of `tab` (at index `index`) drawn as `view` says (T242): the top position is the
/// start of `visible_range` with no margin; the paths taken from it are two screens' worth (the
/// rows the view's height holds, plus one, twice, and at least two rows). Nothing shown: no paths.
fn grid_note(tab: &Tab, index: usize, view: GridView) -> GridNote {
    let columns = view.columns.max(1);
    let top = visible_range(
        tab.visible.len(),
        columns,
        view.cell_size,
        GRID_SPACING as u32,
        view.offset,
        view.height,
        0,
    )
    .start;
    let stride = view.cell_size.max(1) as f32 + GRID_SPACING;
    let rows = if view.height.is_finite() && view.height > 0.0 {
        (view.height / stride).ceil() as usize
    } else {
        0
    };
    let count = rows
        .saturating_add(1)
        .saturating_mul(2)
        .max(2)
        .saturating_mul(columns);
    let from_top = tab
        .visible
        .iter()
        .skip(top)
        .take(count)
        .filter_map(|&file| tab.files.get(file).cloned())
        .collect();
    GridNote {
        tab: index,
        folder: tab.folder.clone(),
        offset: view.offset,
        columns,
        top,
        from_top,
    }
}

/// What a pending anchor does in a frame of the contact sheet (T242).
#[derive(Clone, Copy, Debug, PartialEq)]
enum AnchorStep {
    /// Set this scroll offset once; the anchor is dropped.
    Set(f32),
    /// Nothing is shown yet (an active filter while the ratings are read): keep waiting.
    Wait,
    /// None of its images is shown: drop it.
    Drop,
}

/// The offset a pending anchor sets on `tab` (ADR 0026 §2 point 5, T242): the first image of
/// `anchor.from_top` still shown (`top_position`) keeps the height it had on the screen
/// (`anchored_offset` with `stride`). The rows are taken with each layout's own column count
/// (the note's for the old top, `columns` for the new one), so `anchored_offset` gets them with
/// one column; with the same count this is `anchored_offset(offset, stride, columns, old_top,
/// new_top)`. While nothing is shown and the ratings are not ready it waits; otherwise, with
/// none of its images shown, it is dropped.
fn anchor_step(
    anchor: &GridNote,
    tab: &Tab,
    ratings_ready: bool,
    stride: f32,
    columns: usize,
) -> AnchorStep {
    let shown: Vec<PathBuf> = tab
        .visible
        .iter()
        .filter_map(|&file| tab.files.get(file).cloned())
        .collect();
    match top_position(&anchor.from_top, &shown) {
        Some(new_top) => AnchorStep::Set(anchored_offset(
            anchor.offset,
            stride,
            1,
            anchor.top / anchor.columns.max(1),
            new_top / columns.max(1),
        )),
        None if shown.is_empty() && !ratings_ready => AnchorStep::Wait,
        None => AnchorStep::Drop,
    }
}

/// A filter drop-down list in the tab bar (ADR 0014 §5.2): an active list (not "Alla …") has a
/// yellow outline. Returns the chosen value, if one was picked this frame.
#[allow(clippy::too_many_arguments)] // one list of the command bar, with its look
fn filter_combo<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id: &str,
    current: T,
    choices: &[T],
    text: impl Fn(T) -> &'static str,
    active: bool,
    width: Option<f32>,
    accent: egui::Color32,
) -> Option<T> {
    let mut chosen = current;
    let mut picked = false;
    ui.scope(|ui| {
        if active {
            // An active list is outlined in the theme's accent (ADR 0017 §2.5: one accent for
            // active controls; the yellow of ADR 0014 had too little contrast in the light theme).
            let stroke = egui::Stroke::new(1.5, accent);
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.bg_stroke = stroke;
            widgets.hovered.bg_stroke = stroke;
            widgets.active.bg_stroke = stroke;
            widgets.open.bg_stroke = stroke;
        }
        let mut combo = egui::ComboBox::from_id_salt(id).selected_text(text(current));
        if let Some(width) = width {
            combo = combo.width(width);
        }
        combo.show_ui(ui, |ui| {
            for &choice in choices {
                if ui
                    .selectable_value(&mut chosen, choice, text(choice))
                    .clicked()
                {
                    picked = true;
                }
            }
        });
    });
    picked.then_some(chosen)
}

/// The label drop-down list in the command bar (ADR 0014 §5.2, amendment 2, Q10): "Alla
/// etiketter" clears the set, and one check box per label choice. The popup stays open while
/// ticking and closes on a click outside it. Outlined in the accent when the set is not empty.
/// Returns the new set, if it changed this frame.
fn label_combo(
    ui: &mut egui::Ui,
    id: &str,
    current: LabelFilter,
    accent: egui::Color32,
) -> Option<LabelFilter> {
    let mut chosen = current;
    ui.scope(|ui| {
        if !current.is_all() {
            let stroke = egui::Stroke::new(1.5, accent);
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.bg_stroke = stroke;
            widgets.hovered.bg_stroke = stroke;
            widgets.active.bg_stroke = stroke;
            widgets.open.bg_stroke = stroke;
        }
        egui::ComboBox::from_id_salt(id)
            .selected_text(label_filter_text(&current))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                let all = LabelFilter::all();
                if ui
                    .selectable_label(chosen.is_all(), label_filter_text(&all))
                    .clicked()
                {
                    chosen = all;
                }
                for choice in LABEL_CHOICES {
                    let mut ticked = chosen.contains(choice);
                    if with_field_border(ui, |ui| {
                        ui.checkbox(&mut ticked, label_choice_text(choice))
                    })
                    .changed()
                    {
                        chosen.toggle(choice);
                    }
                }
            });
    });
    (chosen != current).then_some(chosen)
}

fn field_error(state: &ImportDialogState, field: Field) -> Option<&str> {
    match state {
        ImportDialogState::Editing {
            error: Some(error), ..
        } if error.field == field => Some(&error.message),
        _ => None,
    }
}

/// The text on a label pill and a labelled rating badge: dark on every label colour, at least
/// 4.5:1 (WCAG AA; owner, 2026-11-13). Light text stays below 4.5:1 on red, blue and purple.
const LABEL_TEXT: egui::Color32 = egui::Color32::from_gray(24);

fn label_color(label: &str) -> Option<egui::Color32> {
    let (red, green, blue) = match label {
        "Red" => (0xe5, 0x48, 0x4d),
        "Yellow" => (0xf5, 0xc4, 0x00),
        "Green" => (0x3f, 0xb9, 0x50),
        "Blue" => (0x4c, 0x8d, 0xff),
        "Purple" => (0xa3, 0x71, 0xf7),
        _ => return None,
    };
    Some(egui::Color32::from_rgb(red, green, blue))
}

/// Horizontal inset of the label pill from the cell edges, in points.
const LABEL_PILL_INSET_X: f32 = 6.0;
/// Vertical inset of the label pill from the top and bottom of the row, in points.
const LABEL_PILL_INSET_Y: f32 = 2.0;

/// The rounded label bar inside the row under a thumbnail: inset from the cell edges so it does
/// not touch them. Its corner radius is half its height (a pill).
fn label_pill(row: egui::Rect) -> egui::Rect {
    row.shrink2(egui::vec2(LABEL_PILL_INSET_X, LABEL_PILL_INSET_Y))
}

/// The text of a cell without a thumbnail, in the middle of its image area.
fn cell_text(painter: &egui::Painter, image_rect: egui::Rect, text: String) {
    painter.text(
        image_rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(12.0),
        image_area::TEXT,
    );
}

/// The parts of one thumbnail cell: the whole cell, the image area and the label bar.
#[derive(Clone, Copy)]
struct CellRects {
    cell: egui::Rect,
    image: egui::Rect,
    label: egui::Rect,
}

/// The symbol of a button on a thumbnail in its disc's square `rect` (ADR 0017 §2.8, U15-Q6,
/// T245), drawn with lines and shapes in `THUMB_BUTTON_SYMBOL`: no icon set or font glyph.
fn paint_thumb_button_symbol(painter: &egui::Painter, rect: egui::Rect, button: ThumbButton) {
    match button {
        ThumbButton::RotateLeft => paint_rotate_symbol(painter, rect, false),
        ThumbButton::RotateRight => paint_rotate_symbol(painter, rect, true),
        ThumbButton::Metadata => paint_info_symbol(painter, rect),
        ThumbButton::Preview => paint_magnifier_symbol(painter, rect),
    }
}

/// ↻ (`clockwise`) or ↺: an open arc of 270° with an arrow head at its end, near the top.
fn paint_rotate_symbol(painter: &egui::Painter, rect: egui::Rect, clockwise: bool) {
    let colour = image_area::THUMB_BUTTON_SYMBOL;
    let scale = rect.width() / 20.0;
    let centre = rect.center();
    let radius = 5.0 * scale;
    // Drawn clockwise (screen angles grow clockwise, y down) from the lower right to the upper
    // right; the anticlockwise symbol is its mirror image.
    let start = 30.0_f32.to_radians();
    let sweep = 270.0_f32.to_radians();
    let mirror = |offset: egui::Vec2| {
        if clockwise {
            centre + offset
        } else {
            centre + egui::vec2(-offset.x, offset.y)
        }
    };
    const STEPS: u16 = 24;
    let points: Vec<egui::Pos2> = (0..=STEPS)
        .map(|step| {
            let angle = start + sweep * f32::from(step) / f32::from(STEPS);
            mirror(egui::vec2(angle.cos(), angle.sin()) * radius)
        })
        .collect();
    painter.add(egui::Shape::line(
        points,
        egui::Stroke::new(1.8 * scale, colour),
    ));
    let end = start + sweep;
    let radial = egui::vec2(end.cos(), end.sin());
    let tangent = egui::vec2(-end.sin(), end.cos());
    let tip = radial * radius + tangent * 3.0 * scale;
    let back = radial * radius - tangent * 1.0 * scale;
    let head = vec![
        mirror(tip),
        mirror(back + radial * 3.0 * scale),
        mirror(back - radial * 3.0 * scale),
    ];
    painter.add(egui::Shape::convex_polygon(
        head,
        colour,
        egui::Stroke::NONE,
    ));
}

/// "i": a dot above a short vertical bar.
fn paint_info_symbol(painter: &egui::Painter, rect: egui::Rect) {
    let colour = image_area::THUMB_BUTTON_SYMBOL;
    let scale = rect.width() / 20.0;
    let centre = rect.center();
    painter.circle_filled(centre + egui::vec2(0.0, -4.5 * scale), 1.5 * scale, colour);
    painter.line_segment(
        [
            centre + egui::vec2(0.0, -1.5 * scale),
            centre + egui::vec2(0.0, 5.5 * scale),
        ],
        egui::Stroke::new(2.2 * scale, colour),
    );
}

/// A magnifying glass: a ring with a short handle to the lower right.
fn paint_magnifier_symbol(painter: &egui::Painter, rect: egui::Rect) {
    let colour = image_area::THUMB_BUTTON_SYMBOL;
    let scale = rect.width() / 20.0;
    let ring = rect.center() + egui::vec2(-1.5, -1.5) * scale;
    let radius = 4.0 * scale;
    painter.circle_stroke(ring, radius, egui::Stroke::new(1.8 * scale, colour));
    let diagonal = egui::vec2(1.0, 1.0) / 2.0_f32.sqrt();
    painter.line_segment(
        [
            ring + diagonal * radius,
            rect.center() + egui::vec2(5.5, 5.5) * scale,
        ],
        egui::Stroke::new(2.4 * scale, colour),
    );
}

/// Draw the edit and export status at the end of the label bar (ADR 0029 §2.3.1, T415).
fn paint_edit_marks(
    painter: &egui::Painter,
    label_rect: egui::Rect,
    pill: egui::Rect,
    name_left: f32,
    marks: EditMarks,
    has_label_colour: bool,
) -> Option<egui::Rect> {
    if !marks.any() {
        return None;
    }

    let size = label_rect.height() - 6.0;
    let width = match (marks.edited, marks.exported) {
        (true, true) => size * 2.0 + 3.0,
        _ => size,
    } + if marks.export_older { 2.0 + 4.0 } else { 0.0 };
    let right = pill.right() - 8.0;
    let left = right - width;
    if left < name_left {
        return None;
    }
    let top = pill.center().y - size * 0.5;
    let rect = egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(width, size));
    let mark_colour = if has_label_colour {
        LABEL_TEXT
    } else {
        image_area::EDIT_MARK
    };
    if marks.edited {
        let point = |x, y| egui::pos2(left + x * size, top + y * size);
        painter.line_segment(
            [point(0.35, 0.65), point(0.82, 0.18)],
            egui::Stroke::new(size * 0.23, mark_colour),
        );
        painter.add(egui::Shape::convex_polygon(
            vec![point(0.1, 0.9), point(0.25, 0.59), point(0.41, 0.75)],
            mark_colour,
            egui::Stroke::NONE,
        ));
    }
    if marks.exported {
        let colour = if marks.export_older && !has_label_colour {
            image_area::EDIT_MARK_OLD
        } else {
            mark_colour
        };
        let x = if marks.edited {
            left + size + 3.0
        } else {
            left
        };
        let point = |dx, y| egui::pos2(x + dx * size, top + y * size);
        let stroke = egui::Stroke::new(size * 0.12, colour);
        painter.add(egui::Shape::line(
            vec![
                point(0.12, 0.36),
                point(0.12, 0.88),
                point(0.64, 0.88),
                point(0.64, 0.55),
            ],
            stroke,
        ));
        painter.line_segment([point(0.37, 0.62), point(0.88, 0.11)], stroke);
        painter.add(egui::Shape::line(
            vec![point(0.57, 0.11), point(0.88, 0.11), point(0.88, 0.42)],
            stroke,
        ));
        if marks.export_older {
            let x = right - 2.0;
            painter.line_segment(
                [
                    egui::pos2(x, top + size * 0.15),
                    egui::pos2(x, top + size * 0.53),
                ],
                egui::Stroke::new(1.6, colour),
            );
            painter.circle_filled(egui::pos2(x, top + size * 0.78), 0.9, colour);
        }
    }
    Some(rect)
}

/// One thumbnail cell of the contact sheet or the filmstrip (ADR 0011, ADR 0013, ADR 0014 §5.1):
/// the faint fill of a marked cell, the square behind the thumbnail (lighter in the cell under the
/// pointer), the thumbnail fitted into the image area (aspect kept), or the error of a failed one,
/// the dimming of a rejected image, the label bar (label pill, stars, file name, edit marks),
/// then the frames:
/// a marked cell has its outline outside the cell, the current cell inside, so a current marked
/// cell shows both (owner, 2026-11-13). Returns the bounds of any edit marks drawn (T415).
#[allow(clippy::too_many_arguments)] // one cell, with everything it shows
fn paint_cell(
    painter: &egui::Painter,
    rects: CellRects,
    path: &Path,
    rating: Option<&Rating>,
    marks: EditMarks,
    marked: bool,
    current: bool,
    hovered: bool,
    state: CellState,
    texture: Option<&egui::TextureHandle>,
    colours: &image_area::ImageAreaColours,
    marked_width: f32,
) -> Option<egui::Rect> {
    let CellRects {
        cell: cell_rect,
        image: image_rect,
        label: label_rect,
    } = rects;
    if marked {
        painter.rect_filled(cell_rect, 0.0, colours.marked_fill);
    }
    let square = if hovered {
        colours.cell_hovered
    } else {
        colours.cell
    };
    painter.rect_filled(image_rect, 0.0, square);
    match state {
        CellState::Ready => {
            if let Some(texture) = texture {
                let size = texture.size_vec2();
                let scale = (image_rect.width() / size.x.max(1.0))
                    .min(image_rect.height() / size.y.max(1.0));
                let fitted = size * scale;
                let fitted_rect = egui::Rect::from_center_size(image_rect.center(), fitted);
                painter.image(
                    texture.id(),
                    fitted_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
        }
        // A file without a preview has its own state (T116); a failed one shows its error.
        CellState::NoPreview => cell_text(painter, image_rect, no_preview_text().to_string()),
        CellState::Failed(error) => cell_text(painter, image_rect, failed_cell_text(&error)),
        CellState::Missing | CellState::Requested => {}
    }
    if rating.is_some_and(|rating| rating.stars == Some(-1)) {
        painter.rect_filled(
            image_rect,
            0.0,
            egui::Color32::from_rgba_unmultiplied(0, 0, 0, 102),
        );
    }

    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let pill = label_pill(label_rect);
    let label = rating.and_then(|rating| rating.label.as_deref());
    let color = label.and_then(label_color);
    if let Some(color) = color {
        painter.rect_filled(pill, pill.height() * 0.5, color);
    }
    let text_color = if color.is_some() {
        LABEL_TEXT
    } else {
        image_area::TEXT
    };
    let glyphs = star_glyphs(rating.and_then(|rating| rating.stars));
    let glyph_width = paint_rating_glyphs(
        painter,
        egui::pos2(pill.min.x + 4.0, label_rect.min.y),
        label_rect.height(),
        &glyphs,
        text_color,
    );
    let name_left = pill.min.x + 4.0 + glyph_width + 4.0;
    let marks_rect = paint_edit_marks(painter, label_rect, pill, name_left, marks, color.is_some());
    let mut name_clip = label_rect;
    if let Some(rect) = marks_rect {
        name_clip.max.x = rect.left() - 3.0;
    }
    painter.with_clip_rect(name_clip).text(
        egui::pos2(name_left, label_rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(12.0),
        text_color,
    );

    if marked {
        painter.rect_stroke(
            cell_rect,
            0.0,
            egui::Stroke::new(marked_width, colours.marked),
            egui::StrokeKind::Outside,
        );
    }
    if current {
        painter.rect_stroke(
            cell_rect,
            0.0,
            egui::Stroke::new(marked_width, colours.marked),
            egui::StrokeKind::Inside,
        );
    }
    marks_rect
}

fn paint_rating_glyphs(
    painter: &egui::Painter,
    origin: egui::Pos2,
    height: f32,
    glyphs: &str,
    color: egui::Color32,
) -> f32 {
    let mut x = origin.x;
    let center_y = origin.y + height * 0.5;
    for glyph in glyphs.chars() {
        match glyph {
            '★' => {
                let center = egui::pos2(x + 5.5, center_y);
                let radius = height.min(14.0) * 0.44;
                // A star is concave, so it is drawn as ten triangles from the centre (each convex)
                // instead of one convex polygon, which would fill the notches between the tips.
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(center, color);
                for point in 0..10u32 {
                    let angle =
                        -std::f32::consts::FRAC_PI_2 + point as f32 * std::f32::consts::PI / 5.0;
                    let point_radius = if point % 2 == 0 {
                        radius
                    } else {
                        radius * 0.43
                    };
                    mesh.colored_vertex(
                        egui::pos2(
                            center.x + angle.cos() * point_radius,
                            center.y + angle.sin() * point_radius,
                        ),
                        color,
                    );
                    mesh.add_triangle(0, 1 + point, 1 + (point + 1) % 10);
                }
                painter.add(egui::Shape::mesh(mesh));
                x += 11.0;
            }
            '•' => {
                painter.circle_filled(
                    egui::pos2(x + 5.5, center_y),
                    height.min(14.0) * 0.12,
                    color,
                );
                x += 11.0;
            }
            '×' => {
                let center = egui::pos2(x + 6.0, center_y);
                let radius = height.min(14.0) * 0.34;
                let stroke = egui::Stroke::new(1.8, color);
                painter.line_segment(
                    [
                        egui::pos2(center.x - radius, center.y - radius),
                        egui::pos2(center.x + radius, center.y + radius),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x - radius, center.y + radius),
                        egui::pos2(center.x + radius, center.y - radius),
                    ],
                    stroke,
                );
                x += 12.0;
            }
            _ => {}
        }
    }
    x - origin.x
}

fn paint_rating_badge(painter: &egui::Painter, image_rect: egui::Rect, rating: &Rating) -> f32 {
    let glyphs = star_glyphs(rating.stars);
    let text_color = if rating.label.as_deref().and_then(label_color).is_some() {
        LABEL_TEXT
    } else {
        egui::Color32::WHITE
    };
    let label = rating.label.as_deref().map(|label| {
        painter.layout_no_wrap(
            label_name(label).to_owned(),
            egui::FontId::proportional(14.0),
            text_color,
        )
    });
    let label_width = label.as_ref().map_or(0.0, |galley| galley.rect.width());
    let glyph_width = glyphs.chars().count() as f32 * 11.0;
    let gap = if !glyphs.is_empty() && label.is_some() {
        6.0
    } else {
        0.0
    };
    let height = 24.0;
    let width = 8.0 + glyph_width + gap + label_width + 8.0;
    let badge = egui::Rect::from_min_size(
        egui::pos2(image_rect.min.x + 8.0, image_rect.max.y - height - 8.0),
        egui::vec2(width, height),
    );
    let color = rating
        .label
        .as_deref()
        .and_then(label_color)
        .unwrap_or_else(|| egui::Color32::from_black_alpha(190));
    painter.rect_filled(badge, height * 0.5, color);
    let glyph_width = paint_rating_glyphs(
        painter,
        egui::pos2(badge.min.x + 4.0, badge.min.y),
        height,
        &glyphs,
        text_color,
    );
    if let Some(galley) = label {
        let position = egui::pos2(
            badge.min.x + 4.0 + glyph_width + gap,
            badge.center().y - galley.rect.height() * 0.5,
        );
        painter.galley(position, galley, text_color);
    }
    badge.min.y
}

/// Opens the Windows folder dialog. It starts in the folder already typed in the field, else in
/// `fallback` (the first detected card for the source); Windows itself falls back to its default
/// folder when the start folder does not exist, so nothing is checked on disk here.
fn pick_folder(title: &str, current: &str, fallback: Option<&PathBuf>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    let current = current.trim();
    if !current.is_empty() {
        dialog = dialog.set_directory(current);
    } else if let Some(fallback) = fallback {
        dialog = dialog.set_directory(fallback);
    }
    dialog.pick_folder()
}

/// The Windows file dialog that chooses a program's `.exe` for the list of external programs
/// (ADR 0019 E-Q2, T200); `None` when it is cancelled.
fn pick_program() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(settings_text(SettingsText::ChooseProgram))
        .add_filter(settings_text(SettingsText::ProgramsFilter), &["exe"])
        .pick_file()
}

/// A side column's heading with its collapse button on the right; returns whether the button was
/// clicked (T109).
fn column_header(ui: &mut egui::Ui, heading: ShellText, collapse: ShellText) -> bool {
    ui.horizontal(|ui| {
        ui.heading(shell_text(heading));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.small_button(shell_text(collapse))
                .on_hover_text(shell_text(ShellText::CollapseHover))
                .clicked()
        })
        .inner
    })
    .inner
}

/// One line of weak text in a side column, wrapped to the column's width.
fn column_note(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).weak()).wrap());
}

/// A section of the library (U4-Q7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LibrarySection {
    Folders,
    Favourites,
    Recent,
}

/// What was clicked in the library, done after the column is drawn (`Loupe::library_action`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum LibraryAction {
    /// A folder in the tree, a favourite or a recent folder (U4-Q6).
    Open(PathBuf),
    /// A triangle in the tree.
    Toggle(PathBuf),
    AddFavourite(PathBuf),
    RemoveFavourite(PathBuf),
    ClearRecent,
    /// "Refresh" or F5.
    Refresh,
    ToggleSection(LibrarySection),
}

/// How far each level of the tree is indented, in points.
const TREE_INDENT: f32 = 12.0;
/// The space between a library row's icon and its name, in points (U19-Q8).
const ICON_GAP: f32 = 8.0;
/// The share of the column's height each section's scroll area may take when it is long: the
/// tree, then each list.
const TREE_HEIGHT_SHARE: f32 = 0.45;
const LIST_HEIGHT_SHARE: f32 = 0.2;

#[derive(Clone, Copy, Debug, Hash)]
enum BandSection {
    Folders,
    Favourites,
    Recent,
    Tasks,
    InspectorInfo,
    InspectorEdits,
    InspectorMetadata,
    InspectorCameraData,
    InspectorHistogram,
    PreviewInfo,
    PreviewZoom,
    PreviewHistogram,
    PreviewClipping,
    PreviewCameraData,
    Editor(EditorSection),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BandItem {
    Refresh,
    ClearRecent,
}

fn band_menu(section: BandSection) -> &'static [BandItem] {
    match section {
        BandSection::Folders => &[BandItem::Refresh],
        BandSection::Recent => &[BandItem::ClearRecent],
        BandSection::Favourites
        | BandSection::Tasks
        | BandSection::InspectorInfo
        | BandSection::InspectorEdits
        | BandSection::InspectorMetadata
        | BandSection::InspectorCameraData
        | BandSection::InspectorHistogram
        | BandSection::PreviewInfo
        | BandSection::PreviewZoom
        | BandSection::PreviewHistogram
        | BandSection::PreviewClipping
        | BandSection::PreviewCameraData
        | BandSection::Editor(_) => &[],
    }
}

fn band_title(title: &str) -> String {
    title.to_uppercase()
}

fn band_symbol(state: ColumnState) -> LibraryText {
    match state {
        ColumnState::Open => LibraryText::Collapse,
        ColumnState::Collapsed => LibraryText::Expand,
    }
}

fn library_focus_outline(
    ui: &egui::Ui,
    response: &egui::Response,
    colours: &Palette,
    selected: bool,
) -> bool {
    let focused = response.has_focus();
    if focused {
        if selected {
            // Keep the accent stroke visible against the selection, including when they match.
            ui.painter().rect_stroke(
                response.rect,
                0.0,
                egui::Stroke::new(2.5, colours.selection_text),
                egui::StrokeKind::Inside,
            );
        }
        ui.painter().rect_stroke(
            response.rect,
            0.0,
            egui::Stroke::new(1.5, colours.accent),
            egui::StrokeKind::Inside,
        );
    }
    focused
}

/// Runs `add` with the frame of a text field, a check box or a radio button at rest in the
/// `field_border` of the theme `ui` draws in (ADR 0017 U19-Q3, T395), and puts the old stroke
/// back. A stroke of no width, as egui's menu style has, is drawn 1.0 wide. Under the pointer,
/// pressed and with the keyboard focus, where egui's menu style has no stroke either, the frame is
/// the accent, 1.0 wide; a stroke of another width there is left as it is. No child `Ui`, so the
/// layout does not move.
fn with_field_border<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let theme = if ui.visuals().dark_mode {
        Theme::Dark
    } else {
        Theme::Light
    };
    let colours = palette(theme);
    let widgets = &mut ui.visuals_mut().widgets;
    let before = [
        widgets.inactive.bg_stroke,
        widgets.hovered.bg_stroke,
        widgets.active.bg_stroke,
    ];
    widgets.inactive.bg_stroke.color = colours.field_border;
    if widgets.inactive.bg_stroke.width == 0.0 {
        widgets.inactive.bg_stroke.width = 1.0;
    }
    for stroke in [
        &mut widgets.hovered.bg_stroke,
        &mut widgets.active.bg_stroke,
    ] {
        if stroke.width == 0.0 {
            *stroke = egui::Stroke::new(1.0, colours.accent);
        }
    }
    let result = add(ui);
    let widgets = &mut ui.visuals_mut().widgets;
    [
        widgets.inactive.bg_stroke,
        widgets.hovered.bg_stroke,
        widgets.active.bg_stroke,
    ] = before;
    result
}

struct BandResponse {
    toggled: bool,
    item: Option<BandItem>,
}

/// Draws a section band in the library, Tasks, inspector, preview column or metadata window.
fn draw_library_band(
    ui: &mut egui::Ui,
    section: BandSection,
    state: ColumnState,
    title: &str,
    refresh_hover: &str,
    colours: &Palette,
    has_focus: &mut bool,
) -> BandResponse {
    let height = ui.spacing().interact_size.y + 4.0;
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), height));
    ui.spacing_mut().item_spacing.y = spacing;
    let enabled = ui.is_enabled();
    let id = ui.make_persistent_id(section);
    let band = ui.interact(rect, id, egui::Sense::click());
    band.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, title));

    let symbol_pos = rect.right_center() - egui::vec2(height / 2.0, 0.0);
    let items = band_menu(section);
    let more = (!items.is_empty()).then(|| {
        let menu_rect = egui::Rect::from_center_size(
            symbol_pos - egui::vec2(height, 0.0),
            egui::Vec2::splat(height),
        );
        ui.interact(menu_rect, id.with("more"), egui::Sense::click())
    });
    let font = egui::TextStyle::Small.resolve(ui.style());
    let painter = ui.painter();
    let text_colour = if enabled {
        colours.text
    } else {
        colours.weak_text
    };
    painter.rect_filled(rect, 0.0, colours.extreme);
    if enabled && (band.hovered() || more.as_ref().is_some_and(egui::Response::hovered)) {
        let strip = egui::Rect::from_min_size(rect.min, egui::vec2(3.0, height));
        painter.rect_filled(strip, 0.0, colours.accent);
    }
    painter.text(
        rect.left_center() + egui::vec2(6.0, 0.0),
        egui::Align2::LEFT_CENTER,
        band_title(title),
        band_title_font(font.size),
        text_colour,
    );
    painter.text(
        symbol_pos,
        egui::Align2::CENTER_CENTER,
        library_text(band_symbol(state)),
        font.clone(),
        text_colour,
    );
    *has_focus |= enabled && library_focus_outline(ui, &band, colours, false);

    let mut item = None;
    if let Some(more) = more {
        let text = library_text(LibraryText::More);
        painter.text(
            more.rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            font,
            text_colour,
        );
        more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
        *has_focus |= enabled && library_focus_outline(ui, &more, colours, false);

        let mut draw_items = |ui: &mut egui::Ui| {
            for &entry in items {
                let button = match entry {
                    BandItem::Refresh => ui
                        .button(library_text(LibraryText::Refresh))
                        .on_hover_text(refresh_hover),
                    BandItem::ClearRecent => ui.button(library_text(LibraryText::ClearRecent)),
                };
                if button.clicked() {
                    item = Some(entry);
                    ui.close();
                }
            }
        };
        band.union(more.clone()).context_menu(&mut draw_items);
        egui::Popup::menu(&more).show(draw_items);
    }
    BandResponse {
        toggled: enabled && band.clicked(),
        item,
    }
}

/// The library (ADR 0017 §2.1, U4-Q7, T135): the sections Folders, Favourites and Recent, each
/// collapsible as `shell` says and in its own scroll area when long. `active` is the
/// [`folder_key`] of the active tab's folder, highlighted in the tree when it is visible.
/// `refresh_hover` is the Refresh item's hover text with the key map's key (T280). Every text
/// comes from `library_text.rs`; names and paths are data.
fn draw_library(
    ui: &mut egui::Ui,
    library: &Library,
    shell: &ShellSettings,
    active: Option<&str>,
    refresh_hover: &str,
    actions: &mut Vec<LibraryAction>,
    has_focus: &mut bool,
) {
    let height = ui.available_height().max(0.0);
    let colours = palette(shell.theme);
    let sections = [
        (
            BandSection::Folders,
            LibrarySection::Folders,
            LibraryText::Folders,
            shell.library_folders,
        ),
        (
            BandSection::Favourites,
            LibrarySection::Favourites,
            LibraryText::Favourites,
            shell.library_favourites,
        ),
        (
            BandSection::Recent,
            LibrarySection::Recent,
            LibraryText::Recent,
            shell.library_recent,
        ),
    ];
    for (band, section, title, state) in sections {
        let result = draw_library_band(
            ui,
            band,
            state,
            library_text(title),
            refresh_hover,
            &colours,
            has_focus,
        );
        if result.toggled {
            actions.push(LibraryAction::ToggleSection(section));
        }
        if let Some(item) = result.item {
            actions.push(match item {
                BandItem::Refresh => LibraryAction::Refresh,
                BandItem::ClearRecent => LibraryAction::ClearRecent,
            });
        }
        if state == ColumnState::Collapsed {
            if section != LibrarySection::Recent {
                ui.add_space(2.0);
            }
            continue;
        }
        *has_focus |= match section {
            LibrarySection::Folders => {
                egui::ScrollArea::both()
                    .id_salt("library-tree")
                    .max_height(height * TREE_HEIGHT_SHARE)
                    .auto_shrink([false, true])
                    .show(ui, |ui| draw_tree(ui, library, active, &colours, actions))
                    .inner
            }
            LibrarySection::Favourites | LibrarySection::Recent => {
                let list = if section == LibrarySection::Favourites {
                    &library.favourites
                } else {
                    &library.recent
                };
                draw_folder_list(
                    ui,
                    list,
                    &library.favourites,
                    section,
                    height * LIST_HEIGHT_SHARE,
                    &colours,
                    actions,
                )
            }
        };
    }
}

/// What was clicked in the Tasks area, done after the column is drawn (`Loupe::task_action`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TaskAction {
    ToggleSection,
    /// A click on the import's row.
    ShowImport,
    Stop,
    /// "×" on a finished import's row.
    DismissImport,
    ClearErrors,
}

/// The least height of the error list's scroll area, in points, when the column is full.
const TASKS_ERRORS_MIN_HEIGHT: f32 = 80.0;

/// The Tasks area (ADR 0017 §2.1, U5, T140), a collapsible section under the library as `shell`
/// says: the import's row, the pending writes and the error list, or "No tasks" with nothing to
/// show. Every text comes from `tasks_text.rs` and `import_text.rs`; paths and errors are data.
fn draw_tasks(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    shell: &ShellSettings,
    pending: &[PendingWrite],
    actions: &mut Vec<TaskAction>,
    has_focus: &mut bool,
) {
    let section = draw_library_band(
        ui,
        BandSection::Tasks,
        shell.library_tasks,
        tasks_text(TasksText::Tasks),
        "",
        &palette(shell.theme),
        has_focus,
    );
    if section.toggled {
        actions.push(TaskAction::ToggleSection);
    }
    if shell.library_tasks == ColumnState::Collapsed {
        return;
    }
    if tasks.is_empty() && pending.is_empty() {
        column_note(ui, tasks_text(TasksText::NoTasks));
        return;
    }
    if let Some(row) = tasks.import() {
        draw_import_row(ui, row, actions);
    }
    for write in pending {
        column_note(ui, &pending_write_text(*write));
    }
    let count = tasks.errors().len();
    if count > 0 {
        ui.add_space(PANEL_ROW_SPACING);
        ui.horizontal_wrapped(|ui| {
            ui.strong(errors_heading_text(count));
            if ui.small_button(tasks_text(TasksText::Clear)).clicked() {
                actions.push(TaskAction::ClearErrors);
            }
        });
        let error_colour = ui.visuals().error_fg_color;
        egui::ScrollArea::vertical()
            .id_salt("tasks-errors")
            .max_height(ui.available_height().max(TASKS_ERRORS_MIN_HEIGHT))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for error in tasks.errors() {
                    let text = error_entry_text(error.time, &error.text);
                    ui.add(egui::Label::new(egui::RichText::new(text).color(error_colour)).wrap());
                }
            });
    }
}

/// The import's row (U5-Q2, U5-Q3): source → destination, the progress bar by bytes and the
/// step's line, "Stop" while it runs and "×" when it is done; a click on the texts shows the
/// import dialog.
fn draw_import_row(ui: &mut egui::Ui, row: &ImportRow, actions: &mut Vec<TaskAction>) {
    let step = match &row.step {
        ImportStep::Copying {
            files_done,
            files_total,
            current,
            ..
        } => importing_text(*files_done, *files_total, current.as_deref()),
        ImportStep::Ejecting => ejecting_progress_text(Path::new(&row.source)),
        ImportStep::Done {
            error: Some(error), ..
        } => error.clone(),
        ImportStep::Done {
            copied,
            failed,
            cancelled,
            error: None,
        } => import_done_text(*copied, *failed, *cancelled),
    };
    let route = ui.add(
        egui::Label::new(import_route_text(&row.source, &row.destination))
            .sense(egui::Sense::click())
            .wrap(),
    );
    let mut show = route
        .on_hover_text(tasks_text(TasksText::ShowImport))
        .clicked();
    if row.running() {
        ui.add(egui::ProgressBar::new(row.fraction()));
    }
    ui.horizontal_wrapped(|ui| {
        let line = ui.add(egui::Label::new(step).sense(egui::Sense::click()).wrap());
        show |= line
            .on_hover_text(tasks_text(TasksText::ShowImport))
            .clicked();
        if row.running() {
            if ui.small_button(tasks_text(TasksText::Stop)).clicked() {
                actions.push(TaskAction::Stop);
            }
        } else if ui
            .small_button(tasks_text(TasksText::Dismiss))
            .on_hover_text(tasks_text(TasksText::DismissHover))
            .clicked()
        {
            actions.push(TaskAction::DismissImport);
        }
    });
    if show {
        actions.push(TaskAction::ShowImport);
    }
}

fn tree_row_layout(depth: usize, indent: f32, triangle_width: f32) -> (f32, f32) {
    let triangle_x = depth as f32 * indent;
    (triangle_x, triangle_x + triangle_width)
}

fn tree_row_width(column_width: f32, widest_row: f32) -> f32 {
    column_width.max(widest_row)
}

/// The square of the icon whose left is at `left` in the library row `row`, and the x of the name
/// after it.
fn icon_and_name_x(left: f32, row: egui::Rect) -> (egui::Rect, f32) {
    let side = row.height() - 4.0;
    let square = egui::Rect::from_min_size(
        egui::pos2(left, row.center().y - side / 2.0),
        egui::Vec2::splat(side),
    );
    (square, square.right() + ICON_GAP)
}

fn paint_folder_row(
    ui: &egui::Ui,
    rect: egui::Rect,
    selected: bool,
    hovered: bool,
    colours: &Palette,
) {
    if selected {
        ui.painter().rect_filled(rect, 0.0, colours.selection);
    } else if hovered {
        ui.painter().rect_filled(rect, 0.0, colours.hovered);
    }
}

/// The folder tree's rows (U4-Q2, U17-Q3), each with its folder's or drive's icon before the name
/// (U19-Q8). A drive without a disk has a dimmed icon and no click action, and a failed expand is
/// one greyed line without an icon.
fn draw_tree(
    ui: &mut egui::Ui,
    library: &Library,
    active: Option<&str>,
    colours: &Palette,
    actions: &mut Vec<LibraryAction>,
) -> bool {
    ui.spacing_mut().item_spacing.y = 0.0;
    let height = ui.spacing().interact_size.y;
    let triangle_width = ui.spacing().icon_width;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut width = ui.available_width();
    let rows: Vec<_> = library
        .tree
        .visible_rows()
        .into_iter()
        .map(|row| {
            let (triangle_x, name_x) = tree_row_layout(row.depth, TREE_INDENT, triangle_width);
            let text = match &row.kind {
                TreeRowKind::Folder(node) => node.text.as_str(),
                TreeRowKind::Failed(reason) => reason,
            };
            let galley = ui.painter().layout_no_wrap(
                text.to_owned(),
                font.clone(),
                egui::Color32::PLACEHOLDER,
            );
            let text_x = match &row.kind {
                TreeRowKind::Folder(_) => {
                    let row_rect =
                        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
                    icon_and_name_x(name_x, row_rect).1
                }
                TreeRowKind::Failed(_) => name_x,
            };
            width = tree_row_width(width, text_x + galley.size().x);
            (row.kind, triangle_x, name_x, galley)
        })
        .collect();

    let mut has_focus = false;
    for (kind, triangle_x, name_x, galley) in rows {
        let (_, rect) = ui.allocate_space(egui::vec2(width, height));
        let text_y = rect.center().y - galley.size().y / 2.0;
        let left = rect.left() + name_x;
        let TreeRowKind::Folder(node) = kind else {
            ui.painter()
                .galley(egui::pos2(left, text_y), galley, colours.weak_text);
            continue;
        };
        let (icon_square, text_x) = icon_and_name_x(left, rect);
        let name_pos = egui::pos2(text_x, text_y);
        let icon = node.drive.map_or(LibraryIcon::Folder, icon_of_drive);

        // Salted as the lists' rows are, so the same folder in a list is another row.
        let id = ui.make_persistent_id(("library-tree", &node.path));
        let sense = if node.expandable {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let row = ui.interact(rect, id, sense);
        let selected = node.expandable && active.is_some_and(|key| node.is_folder(key));
        row.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::TreeItem,
                ui.is_enabled() && node.expandable,
                selected,
                &node.text,
            )
        });
        let icon_colour = icon_colour(icon, !node.expandable, selected, colours);
        if !node.expandable {
            ui.painter()
                .extend(icon_shapes(icon, icon_square, icon_colour));
            ui.painter().galley(name_pos, galley, colours.weak_text);
            continue;
        }

        let triangle_rect = egui::Rect::from_min_size(
            egui::pos2(
                rect.left() + triangle_x,
                rect.center().y - triangle_width / 2.0,
            ),
            egui::Vec2::splat(triangle_width),
        );
        let triangle = ui.interact(triangle_rect, id.with("triangle"), egui::Sense::click());
        let whole_row = row.union(triangle.clone());
        paint_folder_row(ui, rect, selected, whole_row.hovered(), colours);
        ui.painter()
            .extend(icon_shapes(icon, icon_square, icon_colour));
        let text_colour = if selected {
            colours.selection_text
        } else {
            colours.text
        };
        ui.painter().galley(name_pos, galley, text_colour);

        let openness = if node.expanded { 1.0 } else { 0.0 };
        let original_style = selected.then(|| {
            let original = ui.style().clone();
            let widgets = &mut ui.visuals_mut().widgets;
            for state in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                state.fg_stroke.color = colours.selection_text;
            }
            original
        });
        egui::collapsing_header::paint_default_icon(ui, openness, &triangle);
        if let Some(style) = original_style {
            ui.set_style(style);
        }
        triangle.widget_info(|| {
            let state = if node.expanded {
                ColumnState::Open
            } else {
                ColumnState::Collapsed
            };
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                ui.is_enabled(),
                library_text(band_symbol(state)),
            )
        });
        has_focus |= library_focus_outline(ui, &row, colours, selected);
        has_focus |= library_focus_outline(ui, &triangle, colours, selected);

        if triangle.clicked() {
            actions.push(LibraryAction::Toggle(node.path.clone()));
        }
        if row.clicked() {
            actions.push(LibraryAction::Open(node.path.clone()));
        }
        whole_row.context_menu(|ui| {
            if ui
                .button(library_text(LibraryText::AddToFavourites))
                .clicked()
            {
                actions.push(LibraryAction::AddFavourite(node.path.clone()));
                ui.close();
            }
        });
    }
    has_focus
}

fn can_add_recent_to_favourites(exists: bool, is_favourite: bool) -> bool {
    exists && !is_favourite
}

/// The favourites or the recent folders (U4-Q3, U4-Q4): each by a folder's icon (U19-Q8) and its
/// name with the full path as hover text; one that no longer exists is greyed, its icon dimmed,
/// with "Folder not found" and cannot be opened.
/// The right-click menu removes a favourite or offers to add a recent folder and clear the list.
fn draw_folder_list(
    ui: &mut egui::Ui,
    list: &FolderList,
    favourite_list: &FolderList,
    section: LibrarySection,
    max_height: f32,
    colours: &Palette,
    actions: &mut Vec<LibraryAction>,
) -> bool {
    let favourites = section == LibrarySection::Favourites;
    if list.is_empty() {
        let empty = if favourites {
            LibraryText::NoFavourites
        } else {
            LibraryText::NoRecent
        };
        column_note(ui, library_text(empty));
        return false;
    }
    let salt = if favourites {
        "library-favourites-list"
    } else {
        "library-recent-list"
    };
    egui::ScrollArea::vertical()
        .id_salt(salt)
        .max_height(max_height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
            let mut has_focus = false;
            for entry in list.entries() {
                let (_, rect) = ui.allocate_space(size);
                // Every scroll area's content has the same id scope, so the list's salt keeps a
                // folder in both Favourites and Recent (or the tree) two rows (T361 hand check).
                let id = ui.make_persistent_id((salt, &entry.path));
                // A missing entry retains its context menu but has no primary action.
                let sense = if entry.exists {
                    egui::Sense::click()
                } else {
                    egui::Sense::CLICK
                };
                let item = ui.interact(rect, id, sense);
                item.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::ListItem,
                        ui.is_enabled() && entry.exists,
                        false,
                        &entry.name,
                    )
                });
                paint_folder_row(ui, rect, false, entry.exists && item.hovered(), colours);
                let (icon_square, name_x) = icon_and_name_x(rect.left() + 4.0, rect);
                let icon_colour = icon_colour(LibraryIcon::Folder, !entry.exists, false, colours);
                ui.painter()
                    .extend(icon_shapes(LibraryIcon::Folder, icon_square, icon_colour));

                let name_rect = rect.with_min_x(name_x.min(rect.right()));
                let mut label_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(id.with("name"))
                        .max_rect(name_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let (pos, galley, _) = egui::Label::new(entry.name.as_str())
                    .truncate()
                    .selectable(false)
                    .sense(egui::Sense::hover())
                    .layout_in_ui(&mut label_ui);
                let text_colour = if entry.exists {
                    colours.text
                } else {
                    colours.weak_text
                };
                ui.painter().galley(pos, galley, text_colour);

                has_focus |= library_focus_outline(ui, &item, colours, false);
                let item = if entry.exists {
                    item.on_hover_text(entry.path.display().to_string())
                } else {
                    item.on_hover_text(library_text(LibraryText::FolderNotFound))
                };
                if entry.exists && item.clicked() {
                    actions.push(LibraryAction::Open(entry.path.clone()));
                }
                item.context_menu(|ui| {
                    if !favourites
                        && ui
                            .add_enabled(
                                can_add_recent_to_favourites(
                                    entry.exists,
                                    favourite_list.contains(&entry.path),
                                ),
                                egui::Button::new(library_text(LibraryText::AddToFavourites)),
                            )
                            .clicked()
                    {
                        actions.push(LibraryAction::AddFavourite(entry.path.clone()));
                        ui.close();
                    }
                    let (text, action) = if favourites {
                        (
                            LibraryText::RemoveFromFavourites,
                            LibraryAction::RemoveFavourite(entry.path.clone()),
                        )
                    } else {
                        (LibraryText::ClearRecent, LibraryAction::ClearRecent)
                    };
                    if ui.button(library_text(text)).clicked() {
                        actions.push(action);
                        ui.close();
                    }
                });
            }
            has_focus
        })
        .inner
}

/// The inspector's contents (ADR 0017 §2.1, T110): the file name of the current image (wrapped,
/// never cut), then Info, Edits (ADR 0029 §2.3.1, T416) while a profile is active, Metadata,
/// All Camera Data (ADR 0023 A2, T371) and Histogram (§2.6, U7-Q7, T142), open or collapsed
/// as `shell` says. Every text comes from `inspector_text.rs`, `info_panel.rs`
/// (`panel_text`, `info_panel`), `camera_data_text.rs`, `preview_text.rs` (`histogram_text`) or
/// `UNSUPPORTED_TEXT`, or is data. Returns which section headers were clicked.
#[allow(clippy::too_many_arguments)] // shared data and the inspector's interaction state
fn draw_inspector(
    ui: &mut egui::Ui,
    image: Option<&Path>,
    shell: &ShellSettings,
    exif: &ExifInspector,
    metadata: &MetadataCache,
    edits: Option<&[ProfileMatch]>,
    histogram: &HistogramPanel,
    camera_view: &mut CameraDataView,
    search_took_key: &mut bool,
    has_focus: &mut bool,
) -> [bool; 5] {
    let Some(path) = image else {
        column_note(ui, &inspector_text(&InspectorText::NoImage));
        return [false; 5];
    };
    let file_name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    ui.add(egui::Label::new(egui::RichText::new(file_name).strong()).wrap());
    ui.add_space(PANEL_ROW_SPACING);
    let colours = palette(shell.theme);
    let info_title = inspector_text(&InspectorText::Info);
    let edits_title = inspector_text(&InspectorText::Edits);
    let metadata_title = inspector_text(&InspectorText::Metadata);
    let camera_title = camera_data_text(&CameraDataText::Section);
    [
        (
            BandSection::InspectorInfo,
            shell.inspector_info,
            info_title.as_str(),
        ),
        (
            BandSection::InspectorEdits,
            shell.inspector_edits,
            edits_title.as_str(),
        ),
        (
            BandSection::InspectorMetadata,
            shell.inspector_metadata,
            metadata_title.as_str(),
        ),
        (
            BandSection::InspectorCameraData,
            shell.inspector_camera_data,
            camera_title.as_str(),
        ),
        (
            BandSection::InspectorHistogram,
            shell.inspector_histogram,
            histogram_text(HistogramText::Section),
        ),
    ]
    .map(|(section, state, title)| {
        if matches!(section, BandSection::InspectorEdits) && edits.is_none() {
            return false;
        }
        let band = draw_library_band(ui, section, state, title, "", &colours, has_focus);
        if state == ColumnState::Collapsed {
            ui.add_space(2.0);
        } else {
            ui.add_space(PANEL_ROW_SPACING);
            match section {
                BandSection::InspectorInfo => draw_exif_rows(ui, &exif.shown(path)),
                BandSection::InspectorEdits => {
                    if let Some(edits) = edits {
                        draw_inspector_edits(ui, edits);
                    }
                }
                BandSection::InspectorMetadata => draw_inspector_metadata(ui, path, metadata),
                BandSection::InspectorCameraData => {
                    draw_camera_data(
                        ui,
                        metadata.camera_data(path),
                        camera_view,
                        "camera-data-search-inspector",
                        search_took_key,
                    );
                }
                BandSection::InspectorHistogram => draw_histogram(ui, histogram),
                _ => {}
            }
            ui.add_space(PANEL_ROW_SPACING);
        }
        band.toggled
    })
}

fn draw_inspector_edits(ui: &mut egui::Ui, edits: &[ProfileMatch]) {
    if edits.is_empty() {
        column_note(ui, &inspector_text(&InspectorText::NoEdits));
        return;
    }

    for (index, profile) in edits.iter().enumerate() {
        if index > 0 {
            ui.add_space(PANEL_ROW_SPACING);
        }
        ui.add(egui::Label::new(egui::RichText::new(&profile.program).strong()).wrap());
        if let Some(file) = &profile.edit_file {
            let text = inspector_text(&InspectorText::EditFile {
                name: file.relative.display().to_string(),
                time: file.modified.map(file_time_text),
            });
            ui.add(egui::Label::new(text).wrap());
        }
        if let Some(file) = &profile.export {
            let text = inspector_text(&InspectorText::Export {
                name: file.relative.display().to_string(),
                time: file.modified.map(file_time_text),
            });
            ui.add(egui::Label::new(text).wrap());
        }
        if profile.export_older() {
            let text = inspector_text(&InspectorText::ExportOlder);
            ui.add(
                egui::Label::new(egui::RichText::new(text).color(ui.visuals().warn_fg_color))
                    .wrap(),
            );
        }
    }
}

/// Draw the current image's camera data and report Copy or a group heading being clicked.
fn draw_camera_data(
    ui: &mut egui::Ui,
    answer: Option<&CameraAnswer>,
    view: &mut CameraDataView,
    search_id: &str,
    search_took_key: &mut bool,
) -> bool {
    let data = match answer {
        None => {
            column_note(ui, &camera_data_text(&CameraDataText::Reading));
            return false;
        }
        Some(CameraAnswer::Failed(reason)) => {
            let text = CameraDataText::ReadError(reason.clone());
            ui.add(egui::Label::new(camera_data_text(&text)).wrap());
            return false;
        }
        Some(CameraAnswer::Read(data)) => data,
    };

    // One row's height: a right-to-left layout centred vertically would fill the height left.
    let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    let (groups, mut clicked) = ui
        .allocate_ui_with_layout(
            row,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let copy_label = camera_data_text(&CameraDataText::Copy);
                let font = egui::TextStyle::Button.resolve(ui.style());
                let label_width = ui
                    .painter()
                    .layout_no_wrap(copy_label.clone(), font, ui.visuals().text_color())
                    .size()
                    .x;
                let copy_width = (label_width + 2.0 * ui.spacing().button_padding.x)
                    .max(ui.spacing().interact_size.x);
                // Draw the search first so this frame's text also determines whether Copy is enabled.
                let mut search_rect = ui.available_rect_before_wrap();
                search_rect.max.x = (search_rect.max.x - copy_width - ui.spacing().item_spacing.x)
                    .max(search_rect.min.x);
                let mut search_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(search_id)
                        .max_rect(search_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let search = with_field_border(&mut search_ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut view.search)
                            .id_salt(search_id)
                            .hint_text(camera_data_text(&CameraDataText::SearchHint))
                            .desired_width(f32::INFINITY),
                    )
                });
                if ui.is_enabled() && (search.has_focus() || search.lost_focus()) {
                    // Escape can clear focus before drawing, and Enter can clear it in TextEdit.
                    let (enter, escape) = ui.input(|input| {
                        (
                            input.key_pressed(egui::Key::Enter),
                            input.key_pressed(egui::Key::Escape),
                        )
                    });
                    *search_took_key |= enter || escape;
                    if escape {
                        search.surrender_focus();
                    }
                }
                let groups = shown_groups(data, &view.search);
                let copy = ui
                    .add_enabled(!groups.is_empty(), egui::Button::new(copy_label))
                    .clicked();
                ui.advance_cursor_after_rect(search.rect);
                if copy {
                    ui.ctx().copy_text(copy_text(&groups));
                }
                (groups, copy)
            },
        )
        .inner;
    if groups.is_empty() && !data.groups.is_empty() {
        column_note(ui, &camera_data_text(&CameraDataText::NoMatch));
    }
    for group in groups {
        let heading = egui::CollapsingHeader::new(group.heading)
            .id_salt((search_id, &group.name))
            .open(Some(!view.is_collapsed(&group.name)))
            .show(ui, |ui| {
                let width = (ui.available_width() - ui.spacing().item_spacing.x).max(0.0);
                let name_width = width * 0.4;
                let value_width = width - name_width;
                for row in group.rows {
                    ui.horizontal_top(|ui| {
                        let column = egui::Layout::top_down(egui::Align::Min);
                        ui.allocate_ui_with_layout(egui::vec2(name_width, 0.0), column, |ui| {
                            ui.set_min_width(name_width);
                            ui.add(egui::Label::new(egui::RichText::new(row.name).weak()).wrap());
                        });
                        ui.allocate_ui_with_layout(egui::vec2(value_width, 0.0), column, |ui| {
                            ui.add(egui::Label::new(row.value).wrap().selectable(true));
                        });
                    });
                }
            });
        if heading.header_response.clicked() {
            view.toggle(&group.name);
            ui.ctx().request_repaint();
            clicked = true;
        }
    }
    clicked
}

/// The height of the histogram in points.
const HISTOGRAM_HEIGHT: f32 = 96.0;
/// The histogram's background: dark in both themes, so the channels' colours mix on it.
const HISTOGRAM_BACKGROUND: egui::Color32 = egui::Color32::from_gray(22);
/// The colours of the R, G and B channels: partly transparent (premultiplied), so where the
/// channels overlap their colours mix.
const HISTOGRAM_COLOURS: [egui::Color32; 3] = [
    egui::Color32::from_rgba_premultiplied(200, 45, 45, 110),
    egui::Color32::from_rgba_premultiplied(45, 175, 45, 110),
    egui::Color32::from_rgba_premultiplied(55, 80, 225, 110),
];

/// The Histogram section (ADR 0017 §2.6, U7-Q7, T142), in the preview's column and in the
/// inspector: the three channels drawn over each other at the column's width, and under them
/// where the numbers come from, the clipped share per channel and the deep-shadow share; or the
/// text that the statistics are being read, or that the file has none. `panel` holds the bar
/// heights and the finished texts (`histogram.rs`, `preview_text.rs`); the lines wrap.
fn draw_histogram(ui: &mut egui::Ui, panel: &HistogramPanel) {
    let view = match panel {
        HistogramPanel::Reading => {
            ui.add(egui::Label::new(histogram_text(HistogramText::Reading)).wrap());
            return;
        }
        HistogramPanel::NoHistogram => {
            ui.add(egui::Label::new(histogram_text(HistogramText::NoHistogram)).wrap());
            return;
        }
        HistogramPanel::Ready(view) => view,
    };
    let width = ui.available_width().max(1.0);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, HISTOGRAM_HEIGHT), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, HISTOGRAM_BACKGROUND);
    let bin_width = rect.width() / HISTOGRAM_BINS as f32;
    for (bars, colour) in view.bars.iter().zip(HISTOGRAM_COLOURS) {
        let mut mesh = egui::Mesh::default();
        for (bin, height) in bars.iter().enumerate() {
            if *height <= 0.0 {
                continue;
            }
            let left = rect.left() + bin as f32 * bin_width;
            let bar = egui::Rect::from_min_max(
                egui::pos2(left, rect.bottom() - height * rect.height()),
                egui::pos2(left + bin_width, rect.bottom()),
            );
            mesh.add_colored_rect(bar, colour);
        }
        painter.add(egui::Shape::mesh(mesh));
    }
    let tick_stroke = egui::Stroke::new(1.0, egui::Color32::from_white_alpha(40));
    for &tick in &view.ticks {
        let x = rect.left() + tick * rect.width();
        painter.vline(x, rect.y_range(), tick_stroke);
    }
    ui.add_space(PANEL_ROW_SPACING);
    ui.add(egui::Label::new(egui::RichText::new(histogram_text(view.source)).weak()).wrap());
    ui.add(egui::Label::new(view.clipped.as_str()).wrap());
    ui.add(egui::Label::new(view.deep_shadows.as_str()).wrap());
}

/// Rows of (label, value, tooltip): the weak label and its value on one row, the values in one
/// column, or the label above its value when the column is narrow (`label_column_width`; ADR 0017
/// U19-Q7, T397). Both wrap. Returns each row's label's and value's rects.
fn draw_label_value_rows<'a>(
    ui: &mut egui::Ui,
    rows: &[(&'a str, &'a str, Option<&'a str>)],
) -> Vec<[egui::Rect; 2]> {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let widest = rows.iter().fold(0.0_f32, |widest, (label, _, _)| {
        let galley = ui.painter().layout_no_wrap(
            (*label).to_owned(),
            font.clone(),
            egui::Color32::PLACEHOLDER,
        );
        widest.max(galley.size().x)
    });
    let label_width = label_column_width(ui.available_width(), widest);
    let draw_label = |ui: &mut egui::Ui, label: &str| {
        ui.add(egui::Label::new(egui::RichText::new(label).weak()).wrap())
            .rect
    };
    let draw_value = |ui: &mut egui::Ui, value: &str, tooltip: Option<&str>| {
        let response = ui.add(egui::Label::new(value).wrap());
        let rect = response.rect;
        if let Some(tooltip) = tooltip {
            response.on_hover_text(tooltip);
        }
        rect
    };
    let mut rects = Vec::with_capacity(rows.len());
    for &(label, value, tooltip) in rows {
        let row = match label_width {
            Some(width) => {
                ui.horizontal_top(|ui| {
                    let column = egui::Layout::top_down(egui::Align::Min);
                    let label = ui
                        .allocate_ui_with_layout(egui::vec2(width, 0.0), column, |ui| {
                            ui.set_min_width(width);
                            draw_label(ui, label)
                        })
                        .inner;
                    [label, draw_value(ui, value, tooltip)]
                })
                .inner
            }
            None => [draw_label(ui, label), draw_value(ui, value, tooltip)],
        };
        rects.push(row);
        ui.add_space(PANEL_ROW_SPACING);
    }
    rects
}

/// The Info section: the Exif rows (label and value on one row, or the label above when the column
/// is narrow; ADR 0017 U19-Q7, T397), or the text of loading, an error or no values.
fn draw_exif_rows(ui: &mut egui::Ui, shown: &ExifShown<'_>) {
    if let Some(text) = exif_state_text(shown) {
        ui.add(egui::Label::new(text).wrap());
        return;
    }
    if let ExifShown::Rows(rows) = shown {
        let rows: Vec<_> = rows
            .iter()
            .map(|row| {
                (
                    exif_label(row.label),
                    row.value.as_str(),
                    row.tooltip.as_deref(),
                )
            })
            .collect();
        draw_label_value_rows(ui, &rows);
    }
}

/// The Metadata section, as the metadata window shows the values (T103's panel, D16): the values
/// without an origin line (T114), label and value on one row, or the label above when the column
/// is narrow (ADR 0017 U19-Q7, T397), the conflicts (open and decided, each value with its origin)
/// in the warning colour and the notices, each of the last two only when there are any; read-only.
fn draw_inspector_metadata(ui: &mut egui::Ui, path: &Path, metadata: &MetadataCache) {
    let read = match metadata.inspector_state(path) {
        InspectorState::Unsupported => {
            ui.add(egui::Label::new(UNSUPPORTED_TEXT).wrap());
            return;
        }
        InspectorState::Loading => {
            ui.add(egui::Label::new(panel_text(&PanelText::Loading)).wrap());
            return;
        }
        InspectorState::Error(error) => {
            ui.add(egui::Label::new(panel_text(&PanelText::ReadError(error.to_owned()))).wrap());
            return;
        }
        InspectorState::Ready(read) => read,
    };
    let panel = info_panel(read);
    let grey = ui.visuals().weak_text_color();
    let warning = ui.visuals().warn_fg_color;
    let wrapped = |ui: &mut egui::Ui, text: egui::RichText| {
        ui.add(egui::Label::new(text).wrap());
    };

    wrapped(
        ui,
        egui::RichText::new(panel_text(&PanelText::Values)).strong(),
    );
    // Grey label, normal value, as the Info section's rows (owner, 2026-11-29, T363's hand check).
    let values: Vec<(&str, &str, Option<&str>)> = panel
        .values
        .iter()
        .map(|row| (row.label.as_str(), row.value.as_str(), None))
        .collect();
    draw_label_value_rows(ui, &values);

    if !panel.conflicts.is_empty() {
        ui.separator();
        wrapped(
            ui,
            egui::RichText::new(panel_text(&PanelText::Conflicts))
                .strong()
                .color(warning),
        );
        for conflict in &panel.conflicts {
            wrapped(
                ui,
                egui::RichText::new(&conflict.label).strong().color(warning),
            );
            for value in &conflict.values {
                wrapped(ui, egui::RichText::new(&value.value).color(warning));
                wrapped(ui, egui::RichText::new(&value.origin).color(grey).small());
            }
            wrapped(
                ui,
                egui::RichText::new(&conflict.rule).color(warning).italics(),
            );
            ui.add_space(PANEL_ROW_SPACING);
        }
    }

    if !panel.notices.is_empty() {
        ui.separator();
        wrapped(
            ui,
            egui::RichText::new(panel_text(&PanelText::Notices)).strong(),
        );
        for notice in &panel.notices {
            wrapped(ui, egui::RichText::new(notice));
            ui.add_space(PANEL_ROW_SPACING);
        }
    }
}

/// A collapsed side column: a thin strip with only its open button; returns whether it was
/// clicked (T109).
fn collapsed_column(ui: &mut egui::Ui, id: &str, left: bool) -> bool {
    let panel = if left {
        egui::Panel::left(id.to_owned())
    } else {
        egui::Panel::right(id.to_owned())
    };
    let glyph = if left {
        ShellText::ExpandLeft
    } else {
        ShellText::ExpandRight
    };
    panel
        .resizable(false)
        .exact_size(COLLAPSED_WIDTH)
        .show(ui, |ui| {
            ui.small_button(shell_text(glyph))
                .on_hover_text(shell_text(ShellText::ExpandHover))
                .clicked()
        })
        .inner
}

fn submit_error_text(error: SubmitError) -> String {
    match error {
        SubmitError::QueueFull => import_text(ImportText::QueueFull).to_string(),
        SubmitError::Stopped => import_text(ImportText::WorkerStopped).to_string(),
    }
}

impl eframe::App for Loupe {
    /// The main window (ADR 0017 §2.1, T109): the menu bar, the command bar, the status bar, the
    /// side columns and, in the middle, the folder tabs with the contact sheet or the loupe.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // The Style Lab takes its key first (a debug build only, T378).
        #[cfg(debug_assertions)]
        draw_style_lab(&ctx);
        // Before anything is drawn or reads the keys (ADR 0017 U8-Q7, T281).
        self.take_key_for_change(&ctx);
        self.poll_import_worker(&ctx);
        self.poll_template_io(&ctx);
        self.poll_folder_watcher();
        // The active tab follows its folder on disk at once (ADR 0026 F3, T251).
        self.follow_disk_changes(&ctx);
        self.follow_tab_folders();
        self.follow_hidden_exports();
        self.check_exiftool(&ctx);
        self.poll_update_check(&ctx);
        if self.send_pending_options() {
            ctx.request_repaint_after(WINDOW_POLL_INTERVAL);
        }
        self.remember_window(&ctx);
        self.sync_search_edit();
        if self
            .filter_window
            .as_ref()
            .is_some_and(|window| !filter_window_tab_matches(window, &self.tabs))
        {
            self.close_filter_window(&ctx);
        }
        // The bars take no clicks while a dialog holds the program: the metadata window is modal
        // (D16), and the import and settings windows keep the program as their keys do.
        let blocked = self.dialog_open();
        let mut commands = Vec::new();
        // Set by the left column when it takes F5 this frame (T242); in the preview, or with the
        // column collapsed, it is not drawn.
        self.library_took_f5 = false;
        self.library_has_focus = false;
        // Set again below when the central panel is drawn (T131).
        self.image_area = None;
        if self.in_preview() {
            // Only the preview: no menu bar, command bar, tabs, status bar or side columns
            // (U3-Q1, T111).
            self.draw_preview(ui, blocked, &mut commands);
        } else {
            let mut filter_choice = None;
            let mut favourite = None;
            egui::Panel::top("menu-bar").show(ui, |ui| {
                ui.add_enabled_ui(!blocked, |ui| {
                    self.draw_menu_bar(ui, &mut commands, &mut filter_choice, &mut favourite);
                });
            });
            if let Some(folder) = favourite {
                self.library_action(LibraryAction::AddFavourite(folder));
            }
            if let Some(choice) = filter_choice
                && !blocked
            {
                if matches!(choice, FilterMenuChoice::Window) {
                    self.run_command(&ctx, Command::FilterWindow);
                } else if let Some(tab) = self.tabs.active() {
                    let show_all = matches!(choice, FilterMenuChoice::ShowAll);
                    let (filter, search) = choice.filter_and_search(tab.filter);
                    let filter_changed = filter != tab.filter;
                    let search_changed =
                        search.is_some_and(|text| text != tab.meta_filter.search());
                    let rows_removed = show_all && set_tab_rows(&mut self.tabs, Vec::new());
                    self.apply_filter(&ctx, filter);
                    if let Some(text) = search {
                        self.search_edit = text.to_owned();
                        self.apply_search_edit();
                    }
                    if rows_removed && !filter_changed && !search_changed {
                        self.refilter_active(None);
                        self.loupe_follows_visible();
                        self.scroll_request = self.tabs.active().and_then(Tab::position);
                    }
                }
            }
            egui::Panel::top("command-bar").show(ui, |ui| {
                ui.add_enabled_ui(!self.dialog_open(), |ui| {
                    self.draw_command_bar(ui, &mut commands)
                });
            });
            let mut click = None;
            egui::Panel::bottom("status-bar").show(ui, |ui| {
                self.draw_status_bar(ui, blocked, &mut commands, Some(&mut click));
            });
            match click {
                Some(NoticeClick::OpenPage) => {
                    if let Some(notice) = self.update_checks.notice() {
                        open_update_page(&notice.page);
                    }
                }
                Some(NoticeClick::Hide) => {
                    self.update_checks.close_notice();
                    ctx.request_repaint();
                }
                None => {}
            }
            self.draw_columns(ui);
            let fill = ui.visuals().panel_fill;
            let central = egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(fill))
                .show(ui, |ui| self.draw(ui, &mut commands));
            self.image_area = Some(central.response.rect);
        }
        // A capture-time batch's end (T389): after `draw`, where the sort kept it this frame, and
        // before any window is drawn, so neither Apply nor Try Again can start a batch over the
        // ended one's left-out images, and the summary is drawn in this frame.
        self.finish_capture_batch(&ctx);
        self.draw_import_dialog(&ctx);
        self.draw_settings_window(&ctx);
        self.draw_about_window(&ctx);
        self.draw_update_window(&ctx);
        self.draw_metadata_window(&ctx);
        self.draw_template_window(&ctx);
        self.draw_filter_window(&ctx);
        self.draw_capture_window(&ctx);
        self.draw_delete_window(&ctx);
        self.draw_open_window(&ctx);
        self.draw_capture_summary(&ctx);
        if !commands.is_empty() {
            for command in commands {
                self.run_command(&ctx, command);
            }
            ctx.request_repaint();
        }
        // The tab bar and commands may have changed tabs after the box was drawn.
        self.sync_search_edit();
        if self.search_edited_at.is_some() {
            self.apply_search_when_due(&ctx, false);
        }
        // Apply Template's list is read again at the next opening of the menu (T303).
        if !egui::Popup::is_any_open(&ctx) {
            *self.template_list.get_mut() = None;
        }
        // A template batch's end, also while the metadata window is open, and its progress moved
        // without a mouse move (T303).
        self.finish_template_batch();
        if self.metadata.template_batch_progress().is_some() {
            ctx.request_repaint_after(WINDOW_POLL_INTERVAL);
        }
        if self.metadata.capture_batch_progress().is_some() || self.capture_rereads_in_flight() {
            ctx.request_repaint_after(WINDOW_POLL_INTERVAL);
        }
        // A tab opened, closed or cleared this frame is watched or ended at once (T248).
        self.follow_tab_folders();
        self.follow_inspector(&ctx);
        self.gate_thumbnails();
        self.sync_preview_window();
        for command in self.viewport_commands.drain(..) {
            ctx.send_viewport_cmd(command);
        }
        if self.next_status != self.status_bar {
            self.status_bar = self.next_status.clone();
            ctx.request_repaint();
        }
    }

    /// Waits up to 5 s for rating writes and the editor's write still on their way to disk, then
    /// lists the ones that were not saved (ADR 0013 Q6, R4, T105).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let unsaved = metadata::finish_pending_writes(
            &mut self.metadata,
            &mut self.metadata_worker,
            Instant::now,
            std::thread::sleep,
        );
        if !unsaved.is_empty() {
            let _ = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(editor_text(&EditorText::UnsavedAtExitTitle))
                .set_description(metadata::unsaved_list_text(&unsaved.lines()))
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        }
        // Closed in the preview: the window as it was before the preview, not its full screen
        // (U3-Q6, T111).
        if let Some(before) = self.window_before {
            self.settings.shell = before.saved(&self.settings.shell);
        }
        // Quit with the import dialog open: its "copy new images only" and its template are kept
        // (T158, T295).
        if let Some(dialog) = &self.import_dialog {
            self.settings.shell.import_incremental = dialog.form().incremental;
            self.settings.shell.import_template = dialog.form().template.clone();
        }
        // The window, full screen and the columns as they are now (ADR 0017 §2.5, T109); a
        // failure is only logged, no dialog at exit.
        if let Some(path) = &self.settings_path
            && let Err(error) =
                save_settings_with_library(path, &self.settings, &self.library.saved())
        {
            eprintln!("rawstride: the settings could not be saved at exit: {error}");
        }
    }
}

/// The write journal folder (ADR 0007 §9.5): `%LOCALAPPDATA%\RawStride\journal`.
fn journal_folder() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|data| PathBuf::from(data).join("RawStride").join("journal"))
}

/// `%LOCALAPPDATA%\RawStride`, where the template thread writes ExifTool's config (T292, T293);
/// `None` without `LOCALAPPDATA`.
fn raw_stride_folder() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|data| PathBuf::from(data).join("RawStride"))
}

/// The folder of the template files (U13-Q2), made when it is missing, for the template window's
/// Load and Save dialogs to start in (T293); `None` without `LOCALAPPDATA` or when it cannot be
/// made, and then the dialogs get no start folder.
fn templates_start_folder() -> Option<PathBuf> {
    let folder = templates_folder(&PathBuf::from(std::env::var_os("LOCALAPPDATA")?));
    match std::fs::create_dir_all(&folder) {
        Ok(()) => Some(folder),
        Err(error) => {
            eprintln!(
                "rawstride: the templates folder {} could not be made: {error}",
                folder.display()
            );
            None
        }
    }
}

/// The Windows open or save dialog of the template window (T293): no title, T291's file type
/// name with the extension `xmp`, starting in the templates folder when there is one.
fn template_file_dialog() -> rfd::FileDialog {
    let dialog =
        rfd::FileDialog::new().add_filter(template_text(&TemplateText::FileType), &["xmp"]);
    match templates_start_folder() {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    }
}

/// The Windows open dialog of the import dialog's Choose… for the metadata template (T295): its
/// title, T291's file type name with the extension `xmp`, starting in the folder of the `chosen`
/// file, or without one in the templates folder when there is one.
fn import_template_dialog(chosen: Option<&Path>) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new()
        .set_title(import_text(ImportText::ChooseTemplate))
        .add_filter(template_text(&TemplateText::FileType), &["xmp"]);
    let folder = match chosen {
        Some(file) => file.parent().map(Path::to_path_buf),
        None => templates_start_folder(),
    };
    match folder {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    }
}

/// A question of the template window (U13-Q15) in a Windows message box titled with T291's
/// window title, with the buttons `yes` and Cancel; true when `yes` was chosen.
fn template_question(question: TemplateText, yes: TemplateText) -> bool {
    let yes = template_text(&yes);
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(template_text(&TemplateText::Title { file: None }))
        .set_description(template_text(&question))
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            yes.clone(),
            template_text(&TemplateText::Cancel),
        ))
        .show();
    // Without the Windows task dialog the box has OK and Cancel, and OK answers `Ok`.
    match answer {
        rfd::MessageDialogResult::Ok => true,
        rfd::MessageDialogResult::Custom(chosen) => chosen == yes,
        rfd::MessageDialogResult::Yes
        | rfd::MessageDialogResult::No
        | rfd::MessageDialogResult::Cancel => false,
    }
}

/// A message of the right-click menu's Apply Template (ADR 0017 U13-Q27, T303) in a Windows
/// message box titled `Metadata Template – {name}` with OK only.
fn template_message(name: &str, text: &str) {
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(template_text(&TemplateText::Title {
            file: Some(name.to_string()),
        }))
        .set_description(text)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

/// Opens the write journal and resolves the writes left open at the last exit (§9.5), before any
/// worker starts. Files that need the user are shown in a message box. `None` when the journal
/// cannot be opened: RawStride still starts, but writes nothing (T91).
fn open_journal() -> Option<Journal> {
    let folder = journal_folder()?;
    let journal = match Journal::open(&folder) {
        Ok(journal) => journal,
        Err(error) => {
            eprintln!(
                "rawstride: the write journal {} could not be opened: {error}",
                folder.display()
            );
            return None;
        }
    };
    match journal.recover() {
        Ok(recovered) => {
            if let Some(text) = recovery_text(&recovered, |path| path.exists()) {
                let _ = rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Warning)
                    .set_title(shell_text(ShellText::RecoveryTitle))
                    .set_description(text)
                    .set_buttons(rfd::MessageButtons::Ok)
                    .show();
            }
        }
        Err(error) => {
            eprintln!(
                "rawstride: the write journal {} could not be read: {error}",
                folder.display()
            );
        }
    }
    Some(journal)
}

/// The fallback encodings of the settings window's drop-down, in its order.
const FALLBACK_CHOICES: [Fallback; 2] = [Fallback::Windows1252, Fallback::Latin1];

/// The settings and the library's lists at start (T106, T135): read from `path` with each problem
/// written to the log; the defaults without a path.
fn start_settings(path: Option<&Path>) -> (Settings, SavedLibrary) {
    let Some(path) = path else {
        eprintln!("rawstride: LOCALAPPDATA is not set; the default settings are used");
        return (Settings::default(), SavedLibrary::default());
    };
    let (settings, library, problems) = load_settings_and_library(path);
    for problem in problems {
        eprintln!("rawstride: {problem}");
    }
    (settings, library)
}

/// The recent and own values of the metadata window's fields (ADR 0017 U12a-Q6, T141) from
/// `field-values.txt`, each problem written to the log; none without a path.
fn start_field_values(path: Option<&Path>) -> FieldValues {
    let Some(path) = path else {
        return FieldValues::default();
    };
    let (values, problems) = load_field_values(path);
    for problem in problems {
        eprintln!("rawstride: {problem}");
    }
    values
}

/// The key map (ADR 0017 U8-Q6, T280) from `keys.txt`, each problem written to the log; the
/// default map without a path.
fn start_key_map(path: Option<&Path>) -> KeyMap {
    let Some(path) = path else {
        return KeyMap::default();
    };
    let (map, problems) = load_key_map(path);
    for problem in problems {
        eprintln!("rawstride: {problem}");
    }
    map
}

/// Opens the checked release page and reports a failure the same way from either entry point.
fn open_update_page(page: &str) {
    if let Err(error) = open_release_page(page) {
        show_warning(
            update_window_title(),
            update_text(UpdateText::OpenFailed { error: &error }),
        );
    }
}

/// Shows a warning box from its own thread, so the frame is not held up.
fn show_warning(title: &'static str, text: String) {
    let shown = std::thread::Builder::new()
        .name("pw-warning-message".into())
        .spawn(move || {
            let _ = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(title)
                .set_description(text)
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        });
    if let Err(error) = shown {
        eprintln!("rawstride: a warning could not be shown: {error}");
    }
}

/// The image check of the safe write (I9d): it closes both view cores' RAW sessions of the file
/// first, the second core's before the first's (T89, T152), and waits for the inspector's
/// histogram read of it (U7c-Q4, T144), each at most [`RELEASE_TIMEOUT`]. With `note_stamp`
/// (the metadata worker's writes, whose answers reach the inspector) the file's stamp just before
/// the write is noted as well (U7c-Q7, T145); the import's writes make new files and note nothing.
fn image_check(
    core: &ViewCore<NativeBackend>,
    second_core: &ViewCore<NativeBackend>,
    histogram_reads: &HistogramReads,
    note_stamp: bool,
) -> RawImageCheck {
    let releaser = core.releaser();
    let second_releaser = second_core.releaser();
    release_before_write(
        release_in_both(
            move |path| {
                let _ = second_releaser.release(path, RELEASE_TIMEOUT);
            },
            move |path| {
                let _ = releaser.release(path, RELEASE_TIMEOUT);
            },
        ),
        histogram_reads.clone(),
        note_stamp,
    )
}

/// One `release_core` for [`release_before_write`] out of the two view cores' releases (T152):
/// the file is released in the second core first, then in the first.
fn release_in_both(
    release_second: impl Fn(&Path) + Send + Sync + 'static,
    release_first: impl Fn(&Path) + Send + Sync + 'static,
) -> impl Fn(&Path) + Send + Sync + 'static {
    move |path| {
        release_second(path);
        release_first(path);
    }
}

/// The image check whose release first calls `release_core` (the view cores' sessions) and then
/// waits until the histogram reader no longer holds the file (U7c-Q4, T144), so a metadata write
/// never meets a file the reader has open. The read's result is still used: a metadata write
/// does not change the pixels. With `note_stamp`, the file's stamp just before the write is
/// noted in `histogram_reads` before the release returns, so a kept histogram follows the write
/// (U7c-Q7, T145). The release before a move (ADR 0017 §2.6, T177) does the same but never notes
/// the stamp, whatever `note_stamp` is: a move has no write answer that would take it back.
fn release_before_write(
    release_core: impl Fn(&Path) + Send + Sync + 'static,
    histogram_reads: HistogramReads,
    note_stamp: bool,
) -> RawImageCheck {
    let release_core = std::sync::Arc::new(release_core);
    let move_core = std::sync::Arc::clone(&release_core);
    let move_reads = histogram_reads.clone();
    RawImageCheck::new(move |path| {
        release_core(path);
        let _ = histogram_reads.wait_for(path, RELEASE_TIMEOUT);
        if note_stamp {
            histogram_reads.note_before_write(path);
        }
    })
    .with_move_release(move |path| {
        move_core(path);
        let _ = move_reads.wait_for(path, RELEASE_TIMEOUT);
    })
}

fn run(options: Options) -> Result<(), String> {
    // First: no Windows "There is no disk in the drive" dialog for an empty card reader or DVD
    // drive anywhere in the program, the drive list included (U4-Q1, T135).
    suppress_no_disk_dialogs();
    let journal = open_journal();
    let settings_path = settings_path();
    let (settings, saved_library) = start_settings(settings_path.as_deref());
    let field_values_path = field_values_path();
    let field_values = start_field_values(field_values_path.as_deref());
    let keys_path = keys_path();
    let key_map = start_key_map(keys_path.as_deref());
    let library = Library::new(&read_drives(), &saved_library);
    let config = Config {
        core_budget: options.core_mb << 20,
        texture_budget: options.texture_mb << 20,
        ..Config::default()
    };
    let indicator_after = config.indicator_after;
    let monitor_profile = load_monitor_profile(primary_monitor_profile_path());
    let title = window_title(&monitor_profile.source);
    // One backend for the view core and the inspector's histogram reader (U7c-Q2, T144).
    let backend =
        NativeBackend::with_tiff_limit(usize::try_from(config.core_budget).unwrap_or(usize::MAX))
            .with_monitor_profile(monitor_profile.profile.clone());
    // The second view core, for the held image of the compare (U6-Q2, U6-Q3, T152): a quarter of
    // the budgets, its own backend (the same monitor profile, the TIFF limit of its own session
    // budget). Started before the workers, whose image check releases a file in both cores.
    let second_config = Config {
        core_budget: config.core_budget / 4,
        texture_budget: config.texture_budget / 4,
        ..config.clone()
    };
    let second_backend = NativeBackend::with_tiff_limit(
        usize::try_from(second_config.core_budget).unwrap_or(usize::MAX),
    )
    .with_monitor_profile(monitor_profile.profile.clone());
    let core = ViewCore::start(backend.clone(), config)?;
    let second_core = ViewCore::start(second_backend, second_config)?;
    for view in [&core, &second_core] {
        view.set_levels(settings.shell.levels);
        view.set_focus_threshold(settings.shell.focus_threshold);
    }
    let histogram_reads = HistogramReads::default();
    let setup = journal.clone().map(|journal| WriteSetup {
        journal,
        checks: std::sync::Arc::new(image_check(&core, &second_core, &histogram_reads, true)),
        options: settings.edit_options(),
        write_processes: WRITE_PROCESSES,
    });
    // The metadata backend, chosen once for the metadata worker and the import
    // (ADR 0032 Q-E2, Q-E11); today ExifTool.
    let metadata_backend: std::sync::Arc<dyn BackendFactory> =
        std::sync::Arc::new(ExifToolFactory::shipped());
    let metadata_worker =
        MetadataWorker::start_with_backend(std::sync::Arc::clone(&metadata_backend), setup)
            .map_err(|e| e.to_string())?;
    let import_worker = ImportWorker::start_with_backend(
        metadata_backend,
        journal,
        std::sync::Arc::new(image_check(&core, &second_core, &histogram_reads, false)),
        WRITE_PROCESSES,
    )
    .map_err(|e| e.to_string())?;
    let thumb_worker = ThumbWorker::start_with_monitor_profile(monitor_profile.profile.clone())
        .map_err(|e| e.to_string())?;
    // The template window's thread (ADR 0017 U13c, T292, T293): ExifTool as the metadata
    // worker's, its config in %LOCALAPPDATA%\RawStride. Without it the program still starts.
    let template_io = match TemplateIo::start(None, raw_stride_folder()) {
        Ok(io) => Some(io),
        Err(error) => {
            eprintln!("rawstride: the template thread could not be started: {error}");
            None
        }
    };
    // The window as it was left (ADR 0017 §2.5, T109): maximized unless a normal size on a
    // screen was saved; full screen on top.
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title)
        .with_drag_and_drop(true);
    viewport = match start_window(&settings.shell, rect_on_a_screen) {
        StartWindow::Maximized => viewport.with_maximized(true),
        StartWindow::At { position, size } => {
            viewport.with_position(position).with_inner_size(size)
        }
    };
    if settings.shell.fullscreen {
        viewport = viewport.with_fullscreen(true);
    }
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let native = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let path = options.path;
    eframe::run_native(
        WINDOW_TITLE,
        native,
        Box::new(move |cc| {
            // The fonts (Hack last for the arrows, T155), both themes, the text sizes, and the
            // corners and spacing (U19-Q4, T395) before the first frame (ADR 0017 §2.5, T109).
            cc.egui_ctx.set_fonts(font_definitions());
            cc.egui_ctx
                .set_visuals_of(egui::Theme::Dark, visuals(Theme::Dark));
            cc.egui_ctx
                .set_visuals_of(egui::Theme::Light, visuals(Theme::Light));
            cc.egui_ctx.all_styles_mut(apply_text_sizes);
            let shapes = LabValues::default();
            cc.egui_ctx
                .all_styles_mut(|style| apply_shapes(style, &shapes));
            cc.egui_ctx.set_theme(egui_theme(settings.shell.theme));
            // egui's own keys off (ADR 0017 U8-Q13, T280): Ctrl+Q does not quit, and Ctrl+plus,
            // Ctrl+minus and Ctrl+0 do not scale the window (Ctrl+0 is only No Label).
            cc.egui_ctx.options_mut(|options| {
                options.zoom_with_keyboard = false;
                options.quit_shortcuts.clear();
            });
            let ctx = cc.egui_ctx.clone();
            core.set_wake({
                let ctx = ctx.clone();
                move || ctx.request_repaint()
            });
            second_core.set_wake({
                let ctx = ctx.clone();
                move || ctx.request_repaint()
            });
            let mut folder_watcher = FolderWatcher::start(Box::new(move || ctx.request_repaint()));
            folder_watcher.set_suffixes(watched_suffixes(&settings.external_programs));
            let mut histograms = HistogramInspector::new(
                inspector::INSPECTOR_READ_DELAY,
                inspector::INSPECTOR_POLL_INTERVAL,
            );
            histograms.set_levels(settings.shell.levels);
            let mut loupe = Loupe {
                core,
                second_core,
                second_textures: Textures::new(),
                second_clip_overlay: OverlayCache::default(),
                second_focus_overlay: FocusCache::default(),
                compare: None,
                metadata_worker,
                exiftool_checked: false,
                settings: settings.clone(),
                settings_path,
                key_map,
                keys_path,
                settings_window: None,
                settings_keys: None,
                key_wait: None,
                key_refusal: None,
                key_scroll_x: 0.0,
                suffixes_text: String::new(),
                profile_texts: Vec::new(),
                settings_page: SettingsPage::General,
                settings_opening: 0,
                about_window: false,
                update_checks: UpdateChecks::default(),
                update_startup_done: false,
                pending_options: None,
                metadata: MetadataCache::default(),
                inspector_camera_view: CameraDataView::default(),
                preview_camera_view: CameraDataView::default(),
                import_worker,
                import_dialog: None,
                tasks: Tasks::new(),
                last_form: ImportForm {
                    incremental: settings.shell.import_incremental,
                    template: settings.shell.import_template.clone(),
                    ..ImportForm::default()
                },
                detected_cards: Vec::new(),
                card_refresh: None,
                import_submit_error: None,
                import_template_wait: None,
                import_template_edit: None,
                apply_template_wait: None,
                template_batch_name: None,
                template_list: RefCell::new(None),
                import_hidden: false,
                thumb_worker,
                thumb_grid: ThumbGrid::new(0, 0),
                thumb_files: Vec::new(),
                added_files: AddedFiles::default(),
                thumb_generation: 0,
                thumb_textures: HashMap::new(),
                thumb_size: DEFAULT_THUMBNAIL_SIZE,
                grid_columns: 1,
                wheel_notches: 0.0,
                textures: Textures::new(),
                anchor_at_pointer: true,
                fine_details: false,
                show_export: false,
                sharpening: false,
                exposure: PreviewExposure::at_start(settings.shell.auto_exposure_at_start),
                exif_reader: ExifReader::start(),
                exif: ExifInspector::default(),
                histogram_reader: HistogramReader::start(backend, histogram_reads),
                histograms,
                capture_reader: CaptureReader::start(),
                capture_reads: EmbeddedCaptureReads::default(),
                capture_read_arrived: false,
                capture_window: None,
                capture_left_out: None,
                capture_done: None,
                capture_summary: None,
                capture_summary_focus: false,
                capture_summary_buttons: Vec::new(),
                capture_sort_due: false,
                filter_read_paths: Vec::new(),
                exif_arrived: false,
                orientation_reader: EmbeddedOrientationReader::start(),
                orientation_reads: 0,
                status_bar: StatusBar::default(),
                next_status: StatusBar::default(),
                scroll_request: None,
                search_edit: String::new(),
                search_edited_at: None,
                search_tab: None,
                search_focus_wanted: false,
                search_took_key: false,
                grid_note: None,
                grid_anchor: None,
                library_took_f5: false,
                library_has_focus: false,
                thumb_button_clicked_at: None,
                metadata_window: None,
                metadata_window_shown: false,
                image_area: None,
                copied_fields: None,
                field_values,
                field_values_path,
                template_window: None,
                filter_window: None,
                template_opening: 0,
                template_io,
                message: None,
                moves: Moves::default(),
                delete: DeleteStep::Idle,
                delete_folder: None,
                delete_rejected: false,
                delete_partners: Vec::new(),
                delete_ids: HashSet::new(),
                delete_focus_cancel: false,
                delete_button: None,
                open: OpenStep::Idle,
                open_focus_cancel: false,
                open_button: None,
                indicator_after,
                tabs: Tabs::default(),
                ratings_read: false,
                last_ratings_ready: false,
                last_frame_status: Status::Empty,
                shown_files: Vec::new(),
                shown_export_times: HashMap::new(),
                last_preview_path: None,
                last_preview_source: None,
                last_white_balance: WhiteBalanceState::off(),
                last_exposure_steps: 0,
                last_zoom: None,
                last_statistics: None,
                last_clipping: ClippingState::NotWanted,
                clip_overlay: OverlayCache::default(),
                focus_overlay: FocusCache::default(),
                display_mode: Source::Raw,
                window_before: None,
                window_settling: None,
                viewport_commands: Vec::new(),
                filmstrip_offset: 0.0,
                filmstrip_followed: None,
                monitor_profile,
                library,
                folder_watcher,
                watched_folders: Vec::new(),
                open_editor_folders: Vec::new(),
                editor_files: Vec::new(),
                editor_files_read: HashSet::new(),
                exports_stale: true,
                ejecting_drive: None,
                import_destination: None,
                import_tabs: None,
            };
            if let Some(p) = path {
                loupe.open(&p, false);
            }
            Ok(Box::new(loupe))
        }),
    )
    .map_err(|e| format!("{e}"))
}

/// RawStride's icon for the title bar, the taskbar and Alt+Tab (ADR 0031 RL-Q11, T226), or
/// `None` when the PNG cannot be decoded; eframe then keeps its own icon.
fn window_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/rawstride-128.png")).ok()
}

fn main() -> ExitCode {
    let options = match parse_args(std::env::args().skip(1)) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    match run(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rawstride: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shown_paths_replace_exports_in_place_and_keep_originals_without_one() {
        use super::{Path, PathBuf, shown_paths};

        let originals = ["one.arw", "two.arw", "three.arw"].map(PathBuf::from);
        let paths = shown_paths(originals.to_vec(), |original| {
            (original != Path::new("two.arw")).then(|| original.with_extension("jpg"))
        });

        assert_eq!(
            paths,
            ["one.jpg", "two.arw", "three.jpg"].map(PathBuf::from)
        );
    }

    #[test]
    fn shown_paths_record_modification_times_only_under_export_paths() {
        use super::{HashMap, Path, PathBuf, SystemTime, shown_paths_with_export_times};

        let originals = ["one.arw", "two.arw", "three.arw"].map(PathBuf::from);
        let (paths, times) = shown_paths_with_export_times(originals.to_vec(), |original| {
            if original == Path::new("one.arw") {
                Some((original.with_extension("jpg"), Some(SystemTime::UNIX_EPOCH)))
            } else if original == Path::new("three.arw") {
                Some((original.with_extension("jpg"), None))
            } else {
                None
            }
        });

        assert_eq!(
            paths,
            ["one.jpg", "two.arw", "three.jpg"].map(PathBuf::from)
        );
        assert_eq!(
            times,
            HashMap::from([
                (PathBuf::from("one.jpg"), Some(SystemTime::UNIX_EPOCH)),
                (PathBuf::from("three.jpg"), None),
            ])
        );
    }

    #[test]
    fn rewritten_exports_reports_only_shared_paths_with_different_times() {
        use super::{Duration, HashMap, HashSet, PathBuf, SystemTime, rewritten_exports};

        let earlier = Some(SystemTime::UNIX_EPOCH);
        let later = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1));
        let given = HashMap::from([
            (PathBuf::from("rewritten.jpg"), earlier),
            (PathBuf::from("same.jpg"), earlier),
            (PathBuf::from("gained-time.jpg"), None),
            (PathBuf::from("lost-time.jpg"), earlier),
            (PathBuf::from("no-time.jpg"), None),
            (PathBuf::from("removed.jpg"), earlier),
        ]);
        let now = HashMap::from([
            (PathBuf::from("rewritten.jpg"), later),
            (PathBuf::from("same.jpg"), earlier),
            (PathBuf::from("gained-time.jpg"), later),
            (PathBuf::from("lost-time.jpg"), None),
            (PathBuf::from("no-time.jpg"), None),
            (PathBuf::from("added.jpg"), later),
        ]);

        assert_eq!(
            rewritten_exports(&given, &now)
                .into_iter()
                .collect::<HashSet<_>>(),
            HashSet::from(["rewritten.jpg", "gained-time.jpg", "lost-time.jpg"].map(PathBuf::from))
        );
    }

    #[test]
    fn export_path_keeps_the_absolute_folder_and_any_export_subfolder() {
        use super::{Path, export_path};

        let folder = std::env::temp_dir().join("shoot");
        let original = folder.join("IMG_1.arw");
        assert!(original.is_absolute());
        assert_eq!(
            export_path(&original, Path::new("IMG_1_DxO.jpg")),
            folder.join("IMG_1_DxO.jpg")
        );
        let relative = Path::new("Exports").join("IMG_1.jpg");
        assert_eq!(export_path(&original, &relative), folder.join(relative));
    }

    #[test]
    fn hidden_exports_map_to_tab_paths_by_name_regardless_of_case() {
        use super::{HashMap, HashSet, PathBuf, hidden_tab_files};

        let export = PathBuf::from("shoot/Photo-Export.JPG");
        let files = [export.clone(), PathBuf::from("shoot/other.jpg")];
        let hidden = HashMap::from([("photo-export.jpg".to_owned(), "photo.arw".to_owned())]);

        assert_eq!(hidden_tab_files(&files, &hidden), HashSet::from([export]));
    }

    #[test]
    fn a_hidden_current_export_selects_its_original_if_it_is_in_the_tab() {
        use super::{HashMap, PathBuf, original_index};

        let files = [
            PathBuf::from("shoot/PHOTO-Export.JPG"),
            PathBuf::from("shoot/OTHER-Export.JPG"),
            PathBuf::from("shoot/Photo.ARW"),
        ];
        let hidden = HashMap::from([
            ("photo-export.jpg".to_owned(), "photo.arw".to_owned()),
            ("other-export.jpg".to_owned(), "other.arw".to_owned()),
        ]);

        assert_eq!(original_index(&files, 0, &hidden), Some(2));
        assert_eq!(original_index(&files, 1, &hidden), None);
        assert_eq!(original_index(&files, 2, &hidden), None);
    }

    #[test]
    fn export_keys_follow_the_resolved_image_into_its_export_subfolder() {
        use super::{Path, export_key};

        let cwd = std::env::temp_dir();
        let image = Path::new("shoot/photo.arw");
        let export = Path::new("edits/photo.jpg");
        let expected = cwd.join("shoot").join(export);

        assert_eq!(export_key(image, export, Some(&cwd)), expected);
        let absolute = cwd.join(image);
        assert_eq!(
            export_key(&absolute, export, Some(&cwd.join("elsewhere"))),
            expected
        );
        assert_eq!(
            export_key(image, export, None),
            Path::new("shoot").join(export)
        );
    }

    #[test]
    fn forgetting_editor_files_removes_all_spellings_of_the_folder() {
        use super::{EditorFiles, without_folder};
        use std::path::PathBuf;

        let folder = std::env::temp_dir();
        let trailing = PathBuf::from(format!("{}{}", folder.display(), std::path::MAIN_SEPARATOR));
        let other = folder.join("rawstride-t415-other");
        let mut entries = vec![
            (folder, EditorFiles::default()),
            (other.clone(), EditorFiles::default()),
            (trailing.clone(), EditorFiles::default()),
        ];
        without_folder(&mut entries, &trailing);
        assert_eq!(entries, vec![(other, EditorFiles::default())]);
    }

    #[test]
    fn pruning_editor_files_keeps_only_open_folders() {
        use super::{EditorFiles, keep_open_folders};

        let open = std::env::temp_dir();
        let closed = open.join("rawstride-t415-closed");
        let mut entries = vec![
            (open.clone(), EditorFiles::default()),
            (closed, EditorFiles::default()),
        ];
        keep_open_folders(&mut entries, std::slice::from_ref(&open));
        assert_eq!(entries, vec![(open, EditorFiles::default())]);
    }

    #[test]
    fn program_row_changes_keep_profile_drafts_aligned() {
        use super::move_program_rows;
        use rawstride::{EditorProfile, ExternalProgram, ProfileTexts, dxo_photolab_profile};
        use std::path::PathBuf;

        let programs = ["First", "Second", "Third"].map(|name| ExternalProgram {
            name: name.to_owned(),
            path: PathBuf::from(format!("{name}.exe")),
            profile: if name == "Third" {
                dxo_photolab_profile()
            } else {
                EditorProfile::default()
            },
        });
        let drafts = programs.each_ref().map(|program| ProfileTexts {
            edit_file: format!("{{file}}.{}", program.name),
            export: String::new(),
        });

        for (move_up, remove, expected) in [
            (Some(2), None, &[0, 2, 1][..]),
            (Some(0), None, &[0, 1, 2]),
            (None, Some(1), &[0, 2]),
            (Some(3), Some(3), &[0, 1, 2]),
            (None, None, &[0, 1, 2]),
        ] {
            let mut rows = programs.to_vec();
            let mut texts = drafts.to_vec();
            move_program_rows(&mut rows, &mut texts, move_up, remove);
            assert_eq!(
                rows,
                expected
                    .iter()
                    .map(|&index| programs[index].clone())
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                texts,
                expected
                    .iter()
                    .map(|&index| drafts[index].clone())
                    .collect::<Vec<_>>()
            );
        }

        let mut rows = programs.to_vec();
        let mut texts = drafts[..2].to_vec();
        move_program_rows(&mut rows, &mut texts, None, Some(1));
        assert_eq!(rows, [programs[0].clone(), programs[2].clone()]);
        assert_eq!(
            texts,
            rows.iter()
                .map(|program| ProfileTexts::from_profile(&program.profile))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn library_band_menus_follow_the_section() {
        use super::{BandItem, BandSection, EditorSection, band_menu};

        assert_eq!(band_menu(BandSection::Folders), &[BandItem::Refresh]);
        assert_eq!(band_menu(BandSection::Recent), &[BandItem::ClearRecent]);
        assert!(band_menu(BandSection::Favourites).is_empty());
        assert!(band_menu(BandSection::Tasks).is_empty());
        assert!(band_menu(BandSection::InspectorInfo).is_empty());
        assert!(band_menu(BandSection::InspectorMetadata).is_empty());
        assert!(band_menu(BandSection::InspectorHistogram).is_empty());
        assert!(band_menu(BandSection::PreviewInfo).is_empty());
        assert!(band_menu(BandSection::PreviewZoom).is_empty());
        assert!(band_menu(BandSection::PreviewHistogram).is_empty());
        assert!(band_menu(BandSection::PreviewClipping).is_empty());
        for section in EditorSection::ALL {
            assert!(band_menu(BandSection::Editor(section)).is_empty());
        }
    }

    #[test]
    fn recent_folders_can_be_added_only_if_they_exist_and_are_not_favourites() {
        use super::can_add_recent_to_favourites;

        assert!(can_add_recent_to_favourites(true, false));
        assert!(!can_add_recent_to_favourites(true, true));
        assert!(!can_add_recent_to_favourites(false, false));
        assert!(!can_add_recent_to_favourites(false, true));
    }

    #[test]
    fn library_band_symbols_follow_the_open_state() {
        use super::{ColumnState, LibraryText, band_symbol};

        assert_eq!(band_symbol(ColumnState::Open), LibraryText::Collapse);
        assert_eq!(band_symbol(ColumnState::Collapsed), LibraryText::Expand);
    }

    #[test]
    fn library_band_titles_draw_the_section_names_in_capitals() {
        use super::{LibraryText, TasksText, band_title, library_text, tasks_text};

        for (name, expected) in [
            (library_text(LibraryText::Folders), "FOLDERS"),
            (library_text(LibraryText::Favourites), "FAVORITES"),
            (library_text(LibraryText::Recent), "RECENT"),
            (tasks_text(TasksText::Tasks), "TASKS"),
        ] {
            assert_eq!(band_title(name), expected);
        }
    }

    #[test]
    fn tree_names_align_with_or_without_a_triangle_at_each_depth() {
        use super::{TREE_INDENT, tree_row_layout};

        let triangle_width = 14.0;
        for (depth, triangle_start, name_start) in
            [(0, 0.0, 14.0), (1, 12.0, 26.0), (3, 36.0, 50.0)]
        {
            // Both folder kinds reserve the same triangle square, even when it is empty.
            let (triangle_x, name_x) = tree_row_layout(depth, TREE_INDENT, triangle_width);
            assert_eq!((triangle_x, name_x), (triangle_start, name_start));
        }
    }

    #[test]
    fn tree_rows_fill_the_column_and_make_room_for_the_widest_name() {
        use super::tree_row_width;

        assert_eq!(tree_row_width(200.0, 120.0), 200.0);
        assert_eq!(tree_row_width(200.0, 340.0), 340.0);
    }

    #[test]
    fn icon_and_name_x_follow_the_row() {
        use super::icon_and_name_x;

        let row = egui::Rect::from_min_size(egui::pos2(0.0, 10.0), egui::vec2(200.0, 20.0));
        for (left, name_x) in [(14.0, 38.0), (26.0, 50.0), (50.0, 74.0)] {
            let square = egui::Rect::from_min_size(egui::pos2(left, 12.0), egui::Vec2::splat(16.0));
            assert_eq!(icon_and_name_x(left, row), (square, name_x));
        }
    }

    use super::section_estimates;
    use super::{ApplyPlan, apply_allowed, marked_subjects, metadata_subject};
    use super::{
        FALLBACK_CHOICES, LABEL_TEXT, fallback_text, index_span, label_color, label_pill,
        other_values, resolve_path, resolve_paths, window_editor_properties,
    };
    use super::{LeaveDecision, SaveAnswer, WriteOutcome, leave_decision};
    use super::{WindowLeave, WindowRefilter, metadata_window_position, window_refilter};
    use egui::{Color32, Rect, pos2, vec2};
    use rawstride::{EditorField, EditorForm, Tab, ViewMode};
    use rawstride::{EditorItem, EditorLayout, EditorSection, Language, property_label};
    use rawstride::{TEXT_CONTRAST, contrast_ratio};
    use rawstride_metadata::iim::Fallback;
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    mod search {
        use super::super::{
            FilterMenuChoice, FilterWindowState, LabelFilter, ReadScope, SearchCounts, StarFilter,
            Tabs, filter_read_changed, filter_read_scopes, filter_window_opening,
            filter_window_tab_matches, fixed_image_key, search_apply_due, search_counts,
            set_tab_rows, set_tab_search, value_list_progress_text,
        };
        use egui::Key;
        use rawstride::filter_values::{ExifSummary, TabValues};
        use rawstride::filter_window::FilterDraft;
        use rawstride::meta_filter::{Condition, ConditionKind, Field, Filter, Group, Row};
        use rawstride::{KeyChord, KeyView, LabelChoice, StarCondition};
        use std::path::{Path, PathBuf};
        use std::time::{Duration, Instant};

        #[test]
        fn filter_read_scopes_follow_the_applied_filter_and_draft_value_lists() {
            use ReadScope::{Filter as Applied, Folder, None as NoRead};

            let draft_with = |field, kind| {
                let mut draft = FilterDraft::default();
                draft.add();
                draft.rows_mut()[0].set_field(field);
                draft.rows_mut()[0].set_kind(kind);
                draft
            };
            let empty = Filter::default();
            assert_eq!(filter_read_scopes(&empty, None), (NoRead, NoRead));

            let mut applied = Filter::default();
            applied.set_search("needle");
            assert_eq!(filter_read_scopes(&applied, None), (NoRead, Applied));
            applied.set_search("");

            let camera = draft_with(Field::Camera, ConditionKind::OneOf);
            assert_eq!(filter_read_scopes(&empty, Some(&camera)), (Folder, NoRead));

            let city = draft_with(Field::City, ConditionKind::OneOf);
            applied.set_rows(vec![
                Row::new(Field::Iso, Condition::AtLeast(1600.0)).unwrap(),
            ]);
            assert_eq!(filter_read_scopes(&applied, Some(&city)), (Applied, Folder));

            applied.set_rows(vec![
                Row::new(Field::City, Condition::Is("Uppsala".into())).unwrap(),
            ]);
            assert_eq!(filter_read_scopes(&applied, Some(&city)), (NoRead, Folder));

            let camera_text = draft_with(Field::Camera, ConditionKind::Contains);
            assert_eq!(
                filter_read_scopes(&empty, Some(&camera_text)),
                (NoRead, NoRead)
            );
        }

        #[test]
        fn value_list_progress_counts_unreadable_iptc_and_completed_exif_inspections() {
            let files = ["a.jpg", "b.jpg"].map(PathBuf::from);
            let mut values = TabValues::default();
            values.mark_unreadable(&files[..1]);
            assert_eq!(
                value_list_progress_text(values.counts(Group::Iptc, &files)).as_deref(),
                Some("Reading metadata 1 of 2 …")
            );
            values.mark_in_flight(&files[1..]);
            values.record_iptc(&files[1], Ok(&Default::default()));
            assert_eq!(
                value_list_progress_text(values.counts(Group::Iptc, &files)).as_deref(),
                Some("1 image could not be read")
            );
            values.record_exif(&files[0], None);
            values.record_xmp_capture(&files[0], None);
            assert_eq!(
                value_list_progress_text(values.counts(Group::Exif, &files)).as_deref(),
                Some("Reading metadata 1 of 2 …")
            );
            values.record_exif(&files[1], None);
            values.record_xmp_capture(&files[1], None);
            assert_eq!(
                value_list_progress_text(values.counts(Group::Exif, &files)),
                None
            );
        }

        #[test]
        fn image_keys_wait_for_the_keyboard_even_when_search_just_released_it() {
            for key in [Key::Escape, Key::Enter, Key::Space, Key::ArrowLeft] {
                let chord = KeyChord {
                    key,
                    ctrl: false,
                    shift: false,
                    alt: false,
                };
                let view = KeyView::Sheet;
                assert!(fixed_image_key(chord, view, false).is_some());
                for (text_has_keyboard, search_took_key) in
                    [(true, false), (false, true), (true, true)]
                {
                    assert_eq!(
                        fixed_image_key(chord, view, text_has_keyboard || search_took_key),
                        None
                    );
                }
            }
        }

        #[test]
        fn search_applies_after_three_hundred_milliseconds_or_on_enter_or_escape() {
            let edited = Instant::now();
            assert!(!search_apply_due(None, edited, false));
            assert!(!search_apply_due(
                Some(edited),
                edited + Duration::from_millis(299),
                false
            ));
            assert!(search_apply_due(
                Some(edited),
                edited + Duration::from_millis(300),
                false
            ));
            assert!(search_apply_due(Some(edited), edited, true));
            assert!(search_apply_due(None, edited, true));
        }

        fn two_images() -> Tabs {
            let mut tabs = Tabs::default();
            tabs.open_in_active("first".into(), vec!["a.jpg".into(), "b.jpg".into()], 0);
            tabs
        }

        fn apply(tabs: &mut Tabs, text: &str) {
            assert!(set_tab_search(tabs, text));
            tabs.active_mut().unwrap().refilter(true, &|_| None, None);
        }

        fn contains(field: Field, text: &str) -> Row {
            Row::new(field, Condition::Contains(text.to_owned())).unwrap()
        }

        #[test]
        fn setting_rows_refilters_only_the_active_tab_and_keeps_its_search() {
            let mut tabs = two_images();
            assert!(set_tab_rows(
                &mut tabs,
                vec![contains(Field::FileName, "a.jpg")]
            ));
            tabs.active_mut().unwrap().refilter(true, &|_| None, None);
            let first = tabs.active().unwrap().clone();
            tabs.open_new("second".into(), vec!["c.jpg".into(), "d.jpg".into()], 0);
            let tab = tabs.active_mut().unwrap();
            tab.filter_values.mark_in_flight(&tab.files);
            for path in ["c.jpg", "d.jpg"] {
                tabs.record_iptc(
                    None,
                    Path::new(path),
                    Ok(&rawstride_metadata::FilterValues::default()),
                );
            }
            apply(&mut tabs, ".jpg");
            assert_eq!(tabs.active().unwrap().visible, [0, 1]);

            let rows = vec![contains(Field::FileName, "d.jpg")];
            assert!(set_tab_rows(&mut tabs, rows.clone()));
            tabs.active_mut().unwrap().refilter(true, &|_| None, None);
            let second = tabs.active().unwrap().clone();
            assert_eq!(second.meta_filter.search(), ".jpg");
            assert_eq!(second.meta_filter.rows(), rows);
            assert_eq!(second.visible, [1]);
            assert_eq!(tabs.tabs().first(), Some(&first));
            assert!(!set_tab_rows(&mut tabs, rows));
            assert_eq!(tabs.active(), Some(&second));
        }

        #[test]
        fn an_exif_row_keeps_marks_only_on_hidden_images_that_are_still_unknown() {
            let mut tabs = two_images();
            tabs.record_capture(Path::new("a.jpg"), None, None);
            tabs.record_xmp_captures(None, vec![("a.jpg".into(), None)]);
            tabs.active_mut().unwrap().selection.all(&[0, 1]);
            assert!(set_tab_rows(&mut tabs, vec![contains(Field::Camera, "x")]));

            let tab = tabs.active_mut().unwrap();
            tab.refilter(true, &|_| None, None);
            assert!(tab.visible.is_empty());
            assert!(!tab.selection.is_marked(0));
            assert!(tab.selection.is_marked(1));
        }

        #[test]
        fn status_count_waits_for_both_the_exif_row_and_the_search_metadata() {
            let mut tabs = two_images();
            set_tab_rows(&mut tabs, vec![contains(Field::Camera, "x")]);
            set_tab_search(&mut tabs, "needle");
            let a = Path::new("a.jpg");
            let b = Path::new("b.jpg");
            let iptc = rawstride_metadata::FilterValues::default();
            let tab = tabs.active_mut().unwrap();
            tab.filter_values.mark_in_flight(&tab.files);
            tabs.record_capture(a, None, None);
            tabs.record_xmp_captures(None, vec![(a.to_owned(), None)]);
            tabs.record_iptc(None, b, Ok(&iptc));
            let counts = |tabs: &Tabs| search_counts(tabs.active().unwrap(), true, &|_| None);
            assert_eq!(
                counts(&tabs),
                Some(SearchCounts {
                    done: 0,
                    total: 2,
                    unreadable: 0
                })
            );
            tabs.record_iptc(None, a, Ok(&iptc));
            assert_eq!(
                counts(&tabs),
                Some(SearchCounts {
                    done: 1,
                    total: 2,
                    unreadable: 0
                })
            );
            tabs.record_capture(b, None, None);
            tabs.record_xmp_captures(None, vec![(b.to_owned(), None)]);
            assert_eq!(
                counts(&tabs),
                Some(SearchCounts {
                    done: 2,
                    total: 2,
                    unreadable: 0
                })
            );
        }

        #[test]
        fn filter_window_opens_only_with_a_tab_and_no_dialog_and_leaves_the_preview() {
            for preview in [false, true] {
                assert_eq!(filter_window_opening(false, false, preview), (false, false));
                assert_eq!(filter_window_opening(false, true, preview), (false, false));
                assert_eq!(filter_window_opening(true, true, preview), (false, false));
                assert_eq!(filter_window_opening(true, false, preview), (true, preview));
            }
        }

        #[test]
        fn filter_window_matches_only_the_original_tab_index_and_folder() {
            let mut tabs = two_images();
            tabs.open_new("second".into(), vec![], 0);
            let window = FilterWindowState {
                draft: Default::default(),
                index: tabs.active_index(),
                folder: tabs.active().unwrap().folder.clone(),
                escape: false,
            };
            assert!(filter_window_tab_matches(&window, &tabs));
            assert!(tabs.activate(0));
            tabs.close_active();
            assert_eq!(tabs.active().unwrap().folder, window.folder);
            assert!(!filter_window_tab_matches(&window, &tabs));
            tabs.open_in_active("third".into(), vec![], 0);
            let window = FilterWindowState {
                index: tabs.active_index(),
                ..window
            };
            assert!(!filter_window_tab_matches(&window, &tabs));
        }

        #[test]
        fn filter_reads_refilter_for_each_kind_of_update() {
            assert!(!filter_read_changed(false, false, false));
            assert!(filter_read_changed(true, false, false));
            assert!(filter_read_changed(false, true, false));
            assert!(filter_read_changed(false, false, true));
        }

        #[test]
        fn an_exif_only_row_shows_the_match_after_the_capture_answer_and_refilter() {
            let mut tabs = two_images();
            set_tab_rows(&mut tabs, vec![contains(Field::Camera, "x")]);
            let tab = tabs.active_mut().unwrap();
            tab.refilter(true, &|_| None, None);
            assert!(tab.visible.is_empty());
            assert!(tab.meta_filter.search().is_empty());

            let exif = ExifSummary {
                make: Some("X".to_owned()),
                ..Default::default()
            };
            tabs.record_capture(Path::new("b.jpg"), None, Some(&exif));
            tabs.record_xmp_captures(None, vec![("b.jpg".into(), None)]);
            let tab = tabs.active_mut().unwrap();
            tab.refilter(true, &|_| None, None);
            assert_eq!(tab.visible, [1]);
        }

        #[test]
        fn setting_search_refilters_only_the_active_tab() {
            let mut tabs = two_images();
            apply(&mut tabs, "first search");
            let first = tabs.active().unwrap().clone();
            tabs.open_new("second".into(), vec!["c.jpg".into(), "d.jpg".into()], 0);
            assert_eq!(tabs.active().unwrap().visible, [0, 1]);

            apply(&mut tabs, "second search");

            let second = tabs.active().unwrap();
            assert_eq!(second.meta_filter.search(), "second search");
            assert!(second.visible.is_empty());
            assert_eq!(tabs.tabs().first(), Some(&first));
            assert!(!set_tab_search(&mut tabs, "second search"));
        }

        #[test]
        fn show_all_clears_search_stars_and_labels() {
            let mut tabs = two_images();
            apply(&mut tabs, "needle");
            assert!(set_tab_rows(
                &mut tabs,
                vec![contains(Field::FileName, "a.jpg")]
            ));
            let tab = tabs.active_mut().unwrap();
            tab.filter.stars = StarFilter::Stars(3);
            tab.filter.label = LabelFilter::only(LabelChoice::NoLabel);
            tab.filter.condition = StarCondition::Exactly;
            let condition = tab.filter.condition;
            let (filter, search) = FilterMenuChoice::ShowAll.filter_and_search(tab.filter);

            assert!(set_tab_rows(&mut tabs, Vec::new()));
            tabs.set_filter(filter);
            apply(&mut tabs, search.unwrap());

            let tab = tabs.active().unwrap();
            assert!(tab.meta_filter.rows().is_empty());
            assert!(tab.meta_filter.search().is_empty());
            assert_eq!(tab.filter.condition, condition);
            assert_eq!(tab.filter.stars, StarFilter::All);
            assert!(tab.filter.label.is_all());
            assert_eq!(tab.visible, [0, 1]);
        }

        #[test]
        fn a_search_of_spaces_shows_every_image() {
            let mut tabs = two_images();
            apply(&mut tabs, "needle");
            assert!(tabs.active().unwrap().visible.is_empty());
            apply(&mut tabs, "   ");
            assert_eq!(tabs.active().unwrap().visible, [0, 1]);
        }
    }

    mod preview_exposure {
        use rawstride::{Action, Command, KeyChord, ViewMode};
        use rawstride_viewcore::{
            AdjustState, Channel, Config, ExposureMode, ViewCore, Wb, WbMode, WbPreset,
            WhiteBalanceState, native::NativeBackend,
        };

        use super::super::{
            PickEvent, PreviewExposure, command_available_in_view, exposure_buttons, pick_ends,
            pointer_in_view, wb_checked, wb_on, wb_to_send,
        };

        #[test]
        fn pick_gray_toggles_only_on_a_fresh_key_or_menu_click_when_available() {
            let mut state = PreviewExposure::default();
            state.toggle_pick(false, false);
            state.toggle_pick(true, true);
            assert!(!state.picking);
            state.toggle_pick(false, true);
            assert!(state.picking);
            state.toggle_pick(true, true);
            state.toggle_pick(false, false);
            assert!(state.picking);
            state.toggle_pick(false, true);
            assert!(!state.picking);
        }

        #[test]
        fn pick_gray_ends_on_view_changes_and_either_kind_of_click() {
            for event in [
                PickEvent::Escape,
                PickEvent::ImageChanged,
                PickEvent::LeftPreview,
                PickEvent::FrameCanPick(false),
                PickEvent::OutsideClick,
                PickEvent::ImageClick,
            ] {
                assert!(pick_ends(true, event));
            }
            for action in [
                Action::Fit,
                Action::ToggleZoom,
                Action::ZoomStep(1),
                Action::ZoomStep(-1),
                Action::ToggleMode,
                Action::ToggleAnchor,
                Action::ToggleInfo,
            ] {
                assert!(pick_ends(true, PickEvent::ViewAction(action)), "{action:?}");
            }
            for command in [
                Command::WhiteBalanceShot,
                Command::AutoWhiteBalance,
                Command::WhiteBalanceDaylight,
                Command::WhiteBalancePreset(0),
                Command::FineDetails,
                Command::Sharpening,
                Command::Shadows,
                Command::ExposureBrighter,
                Command::ExposureDarker,
                Command::ResetExposure,
                Command::AutoExposure,
                Command::CameraBrightness,
                Command::NextChannel,
                Command::PreviousChannel,
                Command::Channel(Channel::Red),
                Command::ResetAdjustments,
                Command::ClipHighlights,
                Command::ClipShadows,
                Command::FocusMarking,
                Command::FocusPoint,
                Command::Compare,
                Command::HoldImage,
                Command::SwapImages,
                Command::AboveBelow,
                Command::LockZoom,
                Command::ShowExport,
                Command::ToggleColumns,
                Command::LeftColumn,
                Command::RotateLeft,
                Command::RotateRight,
            ] {
                assert!(pick_ends(true, PickEvent::Command(command)), "{command:?}");
            }
            assert!(!pick_ends(false, PickEvent::Escape));
            assert!(!pick_ends(true, PickEvent::FrameCanPick(true)));
            assert!(!pick_ends(true, PickEvent::Command(Command::PickGray)));
            assert!(!pick_ends(true, PickEvent::Command(Command::Metadata)));
        }

        #[test]
        fn pick_gray_uses_physical_pixels_relative_to_the_side_clicked() {
            let rect = egui::Rect::from_min_size(egui::pos2(80.0, 40.0), egui::vec2(200.0, 180.0));
            let pos = egui::pos2(96.0, 70.0);
            assert_eq!(pointer_in_view(pos, rect, 1.0), [16.0, 30.0]);
            assert_eq!(pointer_in_view(pos, rect, 1.5), [24.0, 45.0]);
        }

        #[test]
        fn pick_gray_is_enabled_only_for_a_preview_that_can_measure() {
            for view in [None, Some(ViewMode::Grid), Some(ViewMode::Loupe)] {
                for can_pick in [false, true] {
                    assert_eq!(
                        command_available_in_view(Command::PickGray, view, can_pick),
                        view == Some(ViewMode::Loupe) && can_pick
                    );
                }
            }
        }
        use std::path::PathBuf;

        mod jpeg_fixture {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../rawstride-thumbcache/src/jpeg_fixture.rs"
            ));
        }

        #[test]
        fn exposure_starts_in_the_configured_mode_with_shadows_off() {
            for (auto, expected) in [(true, ExposureMode::Auto), (false, ExposureMode::Off)] {
                let state = PreviewExposure::at_start(auto);
                assert_eq!(state.exposure_mode, expected);
                assert!(!state.shadows);
            }
        }

        #[test]
        fn the_session_mode_follows_changes_to_the_start_setting() {
            use ExposureMode::{Auto, Camera, Off};

            for (old, new, mode, expected) in [
                (false, true, Off, Auto),
                (false, true, Auto, Auto),
                (false, true, Camera, Auto),
                (true, false, Off, Off),
                (true, false, Auto, Off),
                (true, false, Camera, Camera),
            ] {
                let mut state = PreviewExposure {
                    exposure_mode: mode,
                    ..PreviewExposure::default()
                };
                state.follow_setting(old, new);
                assert_eq!(
                    state.exposure_mode, expected,
                    "{old} -> {new} from {mode:?}"
                );
            }
        }

        #[test]
        fn saving_the_same_start_setting_keeps_the_session_mode() {
            for setting in [true, false] {
                for mode in [ExposureMode::Off, ExposureMode::Auto, ExposureMode::Camera] {
                    let mut state = PreviewExposure {
                        exposure_mode: mode,
                        ..PreviewExposure::default()
                    };
                    state.follow_setting(setting, setting);
                    assert_eq!(state.exposure_mode, mode, "{setting}");
                }
            }
        }

        #[test]
        fn exposure_buttons_follow_the_mode_menu_availability_and_key_map() {
            let keys = [egui::Key::D, egui::Key::B, egui::Key::F].map(|key| {
                Some(KeyChord {
                    key,
                    ctrl: false,
                    shift: true,
                    alt: false,
                })
            });
            for (mode, auto_on) in [
                (ExposureMode::Auto, true),
                (ExposureMode::Off, false),
                (ExposureMode::Camera, false),
            ] {
                for enabled in [true, false] {
                    let buttons = exposure_buttons(mode, enabled, keys);
                    assert_eq!(buttons.auto_on, auto_on);
                    assert_eq!(buttons.enabled, enabled);
                    assert_eq!(
                        buttons.hovers,
                        [
                            "Darker by ⅓ EV (Shift+D).",
                            "Auto exposure on or off (Shift+B).",
                            "Brighter by ⅓ EV (Shift+F).",
                        ]
                    );
                }
            }
        }

        fn cores_with_manual_steps() -> [ViewCore<NativeBackend>; 2] {
            ["current.dng", "held.dng"].map(|file| {
                let core = ViewCore::start(NativeBackend::default(), Config::default()).unwrap();
                core.set_files(vec![PathBuf::from(file)], 0);
                assert!(core.step_exposure(1));
                assert_eq!(core.frame([1, 1]).exposure.steps, 1);
                core
            })
        }

        #[test]
        fn exposure_toggles_between_off_auto_and_camera_and_ignores_repeats() {
            let mut state = PreviewExposure::default();
            state.toggle_mode(ExposureMode::Auto, false);
            assert_eq!(state.exposure_mode, ExposureMode::Auto);
            state.toggle_mode(ExposureMode::Auto, true);
            assert_eq!(state.exposure_mode, ExposureMode::Auto);
            state.toggle_mode(ExposureMode::Auto, false);
            assert_eq!(state.exposure_mode, ExposureMode::Off);
            state.toggle_mode(ExposureMode::Auto, false);
            state.toggle_mode(ExposureMode::Camera, false);
            assert_eq!(state.exposure_mode, ExposureMode::Camera);
            state.toggle_mode(ExposureMode::Camera, true);
            assert_eq!(state.exposure_mode, ExposureMode::Camera);
            state.toggle_mode(ExposureMode::Camera, false);
            assert_eq!(state.exposure_mode, ExposureMode::Off);
            state.toggle_shadows(false);
            state.toggle_shadows(true);
            assert!(state.shadows);
        }

        #[test]
        fn channel_steps_in_both_directions_and_ignores_repeats() {
            let mut state = PreviewExposure::default();
            assert_eq!(state.channel, Channel::Color);
            state.step_channel(false, false);
            assert_eq!(state.channel, Channel::Luminance);
            state.step_channel(true, false);
            assert_eq!(state.channel, Channel::Color);
            for channel in [Channel::Red, Channel::Green, Channel::Blue] {
                state.step_channel(true, false);
                assert_eq!(state.channel, channel);
                state.step_channel(true, true);
                assert_eq!(state.channel, channel);
            }
        }

        #[test]
        fn selecting_and_resetting_a_channel_updates_the_tick_and_adjustment_state() {
            let [current, held] = cores_with_manual_steps();
            let mut state = PreviewExposure::default();
            assert!(!state.channel_on());
            state.set_channel(Channel::Blue);
            assert_eq!(state.channel, Channel::Blue);
            assert!(state.channel_on());
            for channel in [
                Channel::Color,
                Channel::Red,
                Channel::Green,
                Channel::Blue,
                Channel::Luminance,
            ] {
                assert_eq!(state.channel_checked(channel), channel == Channel::Blue);
            }
            state.reset([&current, &held]);
            assert_eq!(state.channel, Channel::Color);
            assert!(state.channel_checked(Channel::Color));
            assert!(!state.channel_on());
        }

        #[test]
        fn only_visible_preview_cores_receive_the_channel_view() {
            let file = std::env::temp_dir()
                .join(format!("rawstride-channel-view-{}.jpg", std::process::id()));
            std::fs::write(&file, jpeg_fixture::SMALL).unwrap();
            let [current, held] = cores_with_manual_steps();
            // A failed decode would mask the channel state. Use the JPEG fixture and leave
            // its views unaccepted so that a requested channel stays in Waiting.
            for core in [&current, &held] {
                core.set_files(vec![file.clone()], 0);
            }
            let mut state = PreviewExposure::default();
            state.set_channel(Channel::Blue);
            for (in_preview, comparing, current_state, held_state) in [
                (true, false, AdjustState::Waiting, AdjustState::Off),
                (true, true, AdjustState::Waiting, AdjustState::Waiting),
                (true, false, AdjustState::Waiting, AdjustState::Off),
                (false, true, AdjustState::Off, AdjustState::Off),
            ] {
                state.wish(
                    in_preview,
                    comparing,
                    50,
                    [&current, &held],
                    [&WbMode::Shot; 2],
                );
                assert_eq!(current.frame([1, 1]).channel, current_state);
                assert_eq!(held.frame([1, 1]).channel, held_state);
            }
            assert_eq!(state.channel, Channel::Blue);
            drop((current, held));
            // a scanner may hold the new file for a moment; a leftover in %TEMP% is harmless
            let _ = std::fs::remove_file(file);
        }

        #[test]
        fn white_balance_choices_clear_both_sent_modes_and_ignore_repeats() {
            let mut state = PreviewExposure::default();
            assert_eq!(state.white_balance, WbMode::Shot);
            for (effective, expected) in [
                (WbMode::Auto, WbMode::Shot),
                (WbMode::Shot, WbMode::Auto),
                (WbMode::Grey, WbMode::Auto),
            ] {
                state.set_white_balance(WbMode::Daylight);
                state.wb_sent = [Some(WbMode::Daylight), Some(WbMode::Shot)];
                state.toggle_auto_white_balance(true, &effective);
                assert_eq!(state.white_balance, WbMode::Daylight);
                assert_eq!(state.wb_sent, [Some(WbMode::Daylight), Some(WbMode::Shot)]);
                state.toggle_auto_white_balance(false, &effective);
                assert_eq!(state.white_balance, expected);
                assert_eq!(state.wb_sent, [None, None]);
            }
            for mode in [WbMode::Shot, WbMode::Daylight] {
                state.wb_sent = [Some(WbMode::Auto), Some(WbMode::Shot)];
                state.set_white_balance(mode.clone());
                assert_eq!(state.white_balance, mode);
                assert_eq!(state.wb_sent, [None, None]);
            }
            let presets = [
                WbPreset {
                    name: "Daylight".to_owned(),
                    wb: Wb::Mul { r: 2100, b: 1500 },
                },
                WbPreset {
                    name: "Shade".to_owned(),
                    wb: Wb::Mul { r: 2500, b: 1300 },
                },
            ];
            state.wb_sent = [Some(WbMode::Daylight), Some(WbMode::Shot)];
            state.set_preset(95, &presets);
            assert_eq!(state.white_balance, WbMode::Daylight);
            assert_eq!(state.wb_sent, [Some(WbMode::Daylight), Some(WbMode::Shot)]);
            state.set_preset(1, &presets);
            assert_eq!(state.white_balance, WbMode::Preset("Shade".to_owned()));
            assert_eq!(state.wb_sent, [None, None]);
        }

        #[test]
        fn white_balance_is_resent_after_a_core_reset_and_preserves_a_gray_sample() {
            for (sent, frame, expected) in [
                (Some(WbMode::Auto), WbMode::Auto, None),
                (None, WbMode::Auto, Some(WbMode::Auto)),
                (Some(WbMode::Shot), WbMode::Auto, Some(WbMode::Auto)),
                (Some(WbMode::Auto), WbMode::Shot, Some(WbMode::Auto)),
                (Some(WbMode::Auto), WbMode::Grey, None),
                (None, WbMode::Grey, Some(WbMode::Auto)),
            ] {
                assert_eq!(wb_to_send(&WbMode::Auto, &sent, &frame), expected);
            }
        }

        #[test]
        fn white_balance_checks_follow_the_current_frame_and_match_presets_by_name() {
            let mut frame = WhiteBalanceState::off();
            frame.presets = [
                WbPreset {
                    name: "Daylight".to_owned(),
                    wb: Wb::Mul { r: 2100, b: 1500 },
                },
                WbPreset {
                    name: "Shade".to_owned(),
                    wb: Wb::Mul { r: 2500, b: 1300 },
                },
            ]
            .into();
            let commands = [
                Command::WhiteBalanceShot,
                Command::AutoWhiteBalance,
                Command::WhiteBalanceDaylight,
                Command::PickGray,
                Command::WhiteBalancePreset(0),
                Command::WhiteBalancePreset(1),
                Command::WhiteBalancePreset(95),
            ];
            for (mode, selected) in [
                (WbMode::Shot, Some(Command::WhiteBalanceShot)),
                (WbMode::Auto, Some(Command::AutoWhiteBalance)),
                (WbMode::Daylight, Some(Command::WhiteBalanceDaylight)),
                (WbMode::Grey, Some(Command::PickGray)),
                (
                    WbMode::Preset("Shade".to_owned()),
                    Some(Command::WhiteBalancePreset(1)),
                ),
                (WbMode::Preset("Cloudy".to_owned()), None),
            ] {
                frame.mode = mode;
                assert_eq!(wb_on(&frame), selected != Some(Command::WhiteBalanceShot));
                for command in commands {
                    assert_eq!(wb_checked(command, &frame), Some(Some(command) == selected));
                }
                assert_eq!(wb_checked(Command::Shadows, &frame), None);
            }
        }

        #[test]
        fn only_visible_preview_cores_receive_the_white_balance_mode() {
            let file = std::env::temp_dir().join(format!(
                "rawstride-white-balance-{}.jpg",
                std::process::id()
            ));
            std::fs::write(&file, jpeg_fixture::SMALL).unwrap();
            let [current, held] = cores_with_manual_steps();
            for core in [&current, &held] {
                core.set_files(vec![file.clone()], 0);
            }
            let mut state = PreviewExposure::default();
            state.set_white_balance(WbMode::Auto);
            for (in_preview, comparing, expected) in [
                (true, false, [WbMode::Auto, WbMode::Shot]),
                (true, true, [WbMode::Auto, WbMode::Auto]),
                (true, false, [WbMode::Auto, WbMode::Shot]),
                (false, true, [WbMode::Shot, WbMode::Shot]),
                (true, true, [WbMode::Auto, WbMode::Auto]),
            ] {
                let cores = [&current, &held];
                let modes = cores.map(|core| core.frame([1, 1]).white_balance.mode);
                state.wish(in_preview, comparing, 50, cores, [&modes[0], &modes[1]]);
                assert_eq!(
                    cores.map(|core| core.frame([1, 1]).white_balance.mode),
                    expected
                );
            }
            state.reset([&current, &held]);
            assert_eq!(state.white_balance, WbMode::Shot);
            assert_eq!(state.wb_sent, [None, None]);
            assert_eq!(
                [&current, &held].map(|core| core.frame([1, 1]).white_balance.mode),
                [WbMode::Shot, WbMode::Shot]
            );
            drop((current, held));
            let _ = std::fs::remove_file(file);
        }

        #[test]
        fn resetting_adjustments_turns_the_mode_and_shadows_off_and_clears_both_steps() {
            let [current, held] = cores_with_manual_steps();
            let mut state = PreviewExposure::default();
            state.toggle_mode(ExposureMode::Camera, false);
            state.toggle_shadows(false);
            state.toggle_pick(false, true);
            state.reset([&current, &held]);
            assert_eq!(state.exposure_mode, ExposureMode::Off);
            assert!(!state.shadows);
            assert!(!state.picking);
            for core in [&current, &held] {
                assert_eq!(core.frame([1, 1]).exposure.steps, 0);
            }
        }

        #[test]
        fn leaving_the_preview_resets_both_cores_steps() {
            let [current, held] = cores_with_manual_steps();
            let mut state = PreviewExposure::default();
            state.toggle_mode(ExposureMode::Auto, false);
            state.toggle_shadows(false);
            state.wish(true, true, 50, [&current, &held], [&WbMode::Shot; 2]);
            for core in [&current, &held] {
                let exposure = core.frame([1, 1]).exposure;
                assert_eq!(exposure.mode, ExposureMode::Auto);
                assert_eq!(exposure.steps, 1);
            }
            state.wish(false, false, 50, [&current, &held], [&WbMode::Shot; 2]);
            for core in [&current, &held] {
                let exposure = core.frame([1, 1]).exposure;
                assert_eq!(exposure.mode, ExposureMode::Off);
                assert_eq!(exposure.steps, 0);
            }
            assert_eq!(state.exposure_mode, ExposureMode::Auto);
            assert!(state.shadows);
        }
    }

    // --- The template window's answers and opening (ADR 0017 U13, part U13c, T293) ---

    mod template_window {
        use super::super::{Answered, TemplateWindow, open_template};
        use rawstride::{
            EditorField, Language, SaveError, TemplateEvent, TemplateItem, property_label,
        };
        use rawstride_metadata::template_file::{TemplateFile, TemplateFileError, TemplateRead};
        use rawstride_metadata::value::Value;
        use std::path::PathBuf;

        /// A window whose Headline is typed and checked, so its form has changed.
        fn typed_window() -> TemplateWindow {
            let mut window = TemplateWindow::new();
            if let Some(text) = window.form.form_mut().text_mut(EditorField::Headline) {
                text.push_str("News");
            }
            window.form.notice_typing();
            assert!(window.form.changed());
            assert!(
                window
                    .form
                    .checked(TemplateItem::Field(EditorField::Headline))
            );
            window
        }

        #[test]
        fn opening_twice_gives_one_window_and_loads_only_into_a_new_one() {
            let mut slot = None;
            assert_eq!(open_template(&mut slot, None), None);
            let Some(window) = slot.as_mut() else {
                panic!("the window is open");
            };
            window.file = Some(PathBuf::from(r"C:\t\kept.xmp"));
            // The open window is kept as it is, and no path is loaded over its form.
            assert_eq!(
                open_template(&mut slot, Some(PathBuf::from(r"C:\t\b.xmp"))),
                None
            );
            assert_eq!(
                slot.as_ref().and_then(|window| window.file.clone()),
                Some(PathBuf::from(r"C:\t\kept.xmp"))
            );
            // A window newly opened with a path loads it.
            let mut empty = None;
            assert_eq!(
                open_template(&mut empty, Some(PathBuf::from(r"C:\t\a.xmp"))),
                Some(PathBuf::from(r"C:\t\a.xmp"))
            );
            assert!(empty.is_some());
        }

        #[test]
        fn an_answer_with_another_id_changes_nothing() {
            let mut window = typed_window();
            window.wait_for(2);
            let answered = window.answer(TemplateEvent::Saved {
                id: 1,
                path: PathBuf::from(r"C:\t\a.xmp"),
                result: Ok(()),
            });
            assert_eq!(answered, None);
            assert_eq!(window.waiting, Some(2));
            assert_eq!(window.file, None);
            assert!(window.status.is_empty());
            assert!(window.form.changed());
        }

        #[test]
        fn a_saved_answer_makes_the_path_the_file_and_the_form_unchanged() {
            let mut window = typed_window();
            window.wait_for(1);
            let path = PathBuf::from(r"C:\t\News.xmp");
            let answered = window.answer(TemplateEvent::Saved {
                id: 1,
                path: path.clone(),
                result: Ok(()),
            });
            assert_eq!(answered, Some(Answered::Saved(path.clone())));
            assert_eq!(window.waiting, None);
            assert_eq!(window.file, Some(path));
            assert!(!window.form.changed());
            assert_eq!(window.title(), "Metadata Template – News.xmp");
            assert_eq!(window.status.len(), 1);
            assert_eq!(window.status[0].text, "Saved News.xmp.");
            assert!(!window.status[0].error);
        }

        #[test]
        fn a_failed_save_keeps_the_form_and_says_why() {
            let mut window = typed_window();
            window.wait_for(1);
            let answered = window.answer(TemplateEvent::Saved {
                id: 1,
                path: PathBuf::from(r"C:\t\a.xmp"),
                result: Err(SaveError::NoConfig("LOCALAPPDATA is not set".to_string())),
            });
            assert_eq!(answered, Some(Answered::Failed));
            assert_eq!(window.file, None);
            assert!(window.form.changed());
            assert_eq!(window.status.len(), 1);
            assert!(window.status[0].error);
            assert_eq!(
                window.status[0].text,
                "Not saved: ExifTool cannot use its settings file for templates \
                 (LOCALAPPDATA is not set)."
            );
        }

        #[test]
        fn a_failed_load_leaves_the_form_as_it_was_with_one_error_line() {
            let mut window = typed_window();
            let before = window.form.template();
            window.wait_for(1);
            let answered = window.answer(TemplateEvent::Loaded {
                id: 1,
                path: PathBuf::from(r"C:\t\a.xmp"),
                result: Err(TemplateFileError::NotFound(PathBuf::from(r"C:\t\a.xmp"))),
            });
            assert_eq!(answered, Some(Answered::Failed));
            assert_eq!(window.form.template(), before);
            assert!(window.form.changed());
            assert_eq!(window.file, None);
            assert_eq!(window.status.len(), 1);
            assert!(window.status[0].error);
            assert_eq!(
                window.status[0].text,
                r"a.xmp was not loaded: C:\t\a.xmp does not exist"
            );
        }

        #[test]
        fn a_load_with_a_skipped_field_says_loaded_and_names_it_as_an_error() {
            let mut window = typed_window();
            window.wait_for(1);
            let path = PathBuf::from(r"C:\t\Sport.xmp");
            let read = TemplateRead {
                template: TemplateFile::new(
                    vec![(
                        "photoshop:Headline".to_string(),
                        Value::Text("Sport".to_string()),
                    )],
                    Vec::new(),
                ),
                skipped: vec!["xmp:Rating".to_string()],
                dropped: Vec::new(),
                unreadable: Vec::new(),
            };
            let answered = window.answer(TemplateEvent::Loaded {
                id: 1,
                path: path.clone(),
                result: Ok(read),
            });
            assert_eq!(answered, Some(Answered::Loaded(path.clone())));
            assert_eq!(window.file, Some(path));
            assert_eq!(window.form.form().text(EditorField::Headline), "Sport");
            assert!(!window.form.changed());
            assert_eq!(window.status.len(), 2);
            assert_eq!(window.status[0].text, "Loaded Sport.xmp.");
            assert!(!window.status[0].error);
            assert_eq!(
                window.status[1].text,
                format!(
                    "1 field of the file was not loaded: {}.",
                    property_label("xmp:Rating", Language::En)
                )
            );
            assert!(window.status[1].error);
        }

        #[test]
        fn a_refused_save_shows_its_errors_until_clear_form() {
            let mut window = TemplateWindow::new();
            let Err(refused) = window.form.template() else {
                panic!("an empty form makes no template");
            };
            window.refused(&refused);
            assert_eq!(window.status.len(), 1);
            assert_eq!(
                window.status[0].text,
                "Not saved: no checked field has a value."
            );
            assert!(window.status[0].error);
            window.file = Some(PathBuf::from(r"C:\t\a.xmp"));
            window.clear_form();
            assert!(window.errors.is_empty());
            // Clear Form keeps the window's file.
            assert_eq!(window.file, Some(PathBuf::from(r"C:\t\a.xmp")));
        }

        #[test]
        fn a_load_or_save_that_cannot_be_sent_says_the_reader_has_stopped() {
            let mut window = TemplateWindow::new();
            window.load_stopped(&PathBuf::from(r"C:\t\a.xmp"));
            assert_eq!(
                window.status[0].text,
                "a.xmp was not loaded: the template reader has stopped"
            );
            assert!(window.status[0].error);
            window.save_stopped();
            assert_eq!(
                window.status[0].text,
                "Not saved: the template reader has stopped"
            );
            assert_eq!(window.waiting, None);
        }
    }

    // --- Load Template… and Save as Template… in the metadata window (ADR 0017 U13d, T301) ---

    mod window_template_status {
        use super::super::{refused_field_errors, window_load_status, window_save_status};
        use rawstride::{
            EditorField, EditorForm, Language, SaveError, TemplateFieldError, TemplateItem,
            property_label,
        };
        use rawstride_metadata::template_file::{TemplateFile, TemplateFileError, TemplateRead};
        use rawstride_metadata::value::Value;
        use std::path::PathBuf;

        #[test]
        fn a_load_says_loaded_then_names_the_skipped_and_not_loaded_fields_as_errors() {
            let read = TemplateRead {
                template: TemplateFile::new(
                    vec![(
                        "photoshop:Headline".to_string(),
                        Value::Text("Sport".to_string()),
                    )],
                    Vec::new(),
                ),
                skipped: vec!["xmp:Rating".to_string()],
                dropped: Vec::new(),
                unreadable: Vec::new(),
            };
            let not_loaded = vec!["photoshop:CaptionWriter".to_string()];
            let lines = window_load_status(&PathBuf::from(r"C:\t\Sport.xmp"), &read, &not_loaded);
            assert_eq!(lines.len(), 2);
            assert_eq!(lines[0].text, "Loaded Sport.xmp.");
            assert!(!lines[0].error);
            assert_eq!(
                lines[1].text,
                format!(
                    "2 fields of the file were not loaded: {}, {}.",
                    property_label("xmp:Rating", Language::En),
                    property_label("photoshop:CaptionWriter", Language::En)
                )
            );
            assert!(lines[1].error);
        }

        #[test]
        fn a_load_with_nothing_left_out_says_only_loaded() {
            let read = TemplateRead {
                template: TemplateFile::default(),
                skipped: Vec::new(),
                dropped: Vec::new(),
                unreadable: Vec::new(),
            };
            let lines = window_load_status(&PathBuf::from(r"C:\t\a.xmp"), &read, &[]);
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].text, "Loaded a.xmp.");
            assert!(!lines[0].error);
        }

        #[test]
        fn the_status_of_a_save_saved_not_saved_without_config_and_stopped() {
            let path = PathBuf::from(r"C:\t\News.xmp");
            let saved = window_save_status(&path, Some(&Ok(())));
            assert_eq!(saved.len(), 1);
            assert_eq!(saved[0].text, "Saved News.xmp.");
            assert!(!saved[0].error);

            let failed = window_save_status(
                &path,
                Some(&Err(SaveError::File(TemplateFileError::NotFound(
                    PathBuf::from(r"C:\t"),
                )))),
            );
            assert_eq!(failed.len(), 1);
            assert_eq!(failed[0].text, r"Not saved: C:\t does not exist");
            assert!(failed[0].error);

            let no_config = window_save_status(
                &path,
                Some(&Err(SaveError::NoConfig(
                    "LOCALAPPDATA is not set".to_string(),
                ))),
            );
            assert_eq!(no_config.len(), 1);
            assert_eq!(
                no_config[0].text,
                "Not saved: ExifTool cannot use its settings file for templates \
                 (LOCALAPPDATA is not set)."
            );
            assert!(no_config[0].error);

            let stopped = window_save_status(&path, None);
            assert_eq!(stopped.len(), 1);
            assert_eq!(
                stopped[0].text,
                "Not saved: the template reader has stopped"
            );
            assert!(stopped[0].error);
        }

        #[test]
        fn a_refused_save_gives_the_field_errors_and_each_list_once() {
            let error = |item, entry, text: &str| TemplateFieldError {
                item,
                entry,
                text: text.to_string(),
            };
            let (fields, lists) = refused_field_errors(&[
                error(TemplateItem::Field(EditorField::Headline), None, "a"),
                error(TemplateItem::LocationField("Iptc4xmpExt:City"), None, "b"),
                error(
                    TemplateItem::LocationField("Iptc4xmpExt:CountryName"),
                    None,
                    "c",
                ),
                error(
                    TemplateItem::ContactField(EditorField::ContactCity),
                    None,
                    "d",
                ),
            ]);
            assert_eq!(
                fields,
                vec![
                    (EditorField::Headline, "a".to_string()),
                    (EditorField::ContactCity, "d".to_string()),
                ]
            );
            assert_eq!(lists, vec![EditorForm::LOCATION_CREATED]);
        }
    }

    // --- The import's metadata template (ADR 0017 U13, part U13c, T295) ---

    mod import_template {
        use super::super::{
            ImportTemplateWait, missing_template_error, saved_sets_import_template,
        };
        use rawstride::{ImportDialogState, TemplateEvent};
        use rawstride_metadata::template_file::{TemplateFile, TemplateFileError, TemplateRead};
        use rawstride_metadata::value::Value;
        use std::path::PathBuf;

        fn wait() -> ImportTemplateWait {
            ImportTemplateWait {
                id: 7,
                path: PathBuf::from(r"C:\t\News.xmp"),
            }
        }

        fn loaded(id: u64, template: TemplateFile) -> TemplateEvent {
            TemplateEvent::Loaded {
                id,
                path: PathBuf::from(r"C:\t\News.xmp"),
                result: Ok(TemplateRead {
                    template,
                    skipped: vec!["xmp:Rating".to_string()],
                    dropped: Vec::new(),
                    unreadable: Vec::new(),
                }),
            }
        }

        fn headline(text: &str) -> TemplateFile {
            TemplateFile::new(
                vec![(
                    "photoshop:Headline".to_string(),
                    Value::Text(text.to_string()),
                )],
                Vec::new(),
            )
        }

        #[test]
        fn a_missing_template_file_gives_the_message_and_a_file_none() {
            let gone = std::env::temp_dir()
                .join(format!("rawstride-t295-gone-{}.xmp", std::process::id()));
            assert_eq!(
                missing_template_error(&gone),
                Some(format!(
                    "The metadata template {} was not found. Choose another or None.",
                    gone.file_name()
                        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
                ))
            );
            let there = std::env::temp_dir()
                .join(format!("rawstride-t295-there-{}.xmp", std::process::id()));
            std::fs::write(&there, b"<x:xmpmeta/>").unwrap();
            let answer = missing_template_error(&there);
            let _ = std::fs::remove_file(&there);
            assert_eq!(answer, None);
        }

        #[test]
        fn a_template_with_no_field_stops_the_import() {
            assert_eq!(
                wait().answer(&loaded(7, TemplateFile::default())),
                Some(Err(
                    "The metadata template News.xmp has no field to write.".to_string()
                ))
            );
        }

        #[test]
        fn a_template_with_an_unknown_variable_stops_the_import() {
            assert_eq!(
                wait().answer(&loaded(7, headline("{job}"))),
                Some(Err(
                    "The metadata template News.xmp cannot be used: {job} is not a variable. \
                     Variables: {date} {year} {month} {day} {time} {make} {model} {name} \
                     {folder}. Write {{ or }} for a brace."
                        .to_string()
                ))
            );
        }

        #[test]
        fn a_failed_read_gives_the_read_message() {
            let event = TemplateEvent::Loaded {
                id: 7,
                path: PathBuf::from(r"C:\t\News.xmp"),
                result: Err(TemplateFileError::NotFound(PathBuf::from(r"C:\t\News.xmp"))),
            };
            assert_eq!(
                wait().answer(&event),
                Some(Err(
                    r"The metadata template News.xmp could not be read: C:\t\News.xmp does not exist"
                        .to_string()
                ))
            );
        }

        #[test]
        fn a_good_template_is_given_to_the_import_even_with_a_skipped_field() {
            let template = headline("{date} {name}");
            assert_eq!(
                wait().answer(&loaded(7, template.clone())),
                Some(Ok(template))
            );
        }

        #[test]
        fn an_answer_to_another_request_is_not_the_imports() {
            assert_eq!(wait().answer(&loaded(8, headline("News"))), None);
            let saved = TemplateEvent::Saved {
                id: 7,
                path: PathBuf::from(r"C:\t\News.xmp"),
                result: Ok(()),
            };
            assert_eq!(wait().answer(&saved), None);
        }

        #[test]
        fn a_save_sets_the_imports_template_only_from_the_import_dialog_while_editing() {
            let editing = ImportDialogState::Editing {
                preview: None,
                error: None,
            };
            assert!(saved_sets_import_template(true, Some(&editing)));
            assert!(saved_sets_import_template(
                true,
                Some(&ImportDialogState::Previewing)
            ));
            assert!(!saved_sets_import_template(false, Some(&editing)));
            assert!(!saved_sets_import_template(
                true,
                Some(&ImportDialogState::Running { progress: None })
            ));
            assert!(!saved_sets_import_template(true, None));
        }
    }

    // --- The template changed for one import only (ADR 0017 U13-Q21, T298) ---

    mod import_template_edit {
        use super::super::{ImportTemplateEdit, template_row_text};
        use rawstride_metadata::template_file::TemplateFile;
        use rawstride_metadata::value::Value;
        use std::path::{Path, PathBuf};

        fn edit(file: Option<&str>) -> ImportTemplateEdit {
            ImportTemplateEdit {
                file: file.map(PathBuf::from),
                template: TemplateFile::new(
                    vec![(
                        "photoshop:Headline".to_string(),
                        Value::Text("Sport".to_string()),
                    )],
                    Vec::new(),
                ),
            }
        }

        #[test]
        fn an_edit_applies_only_while_its_file_is_the_chosen_one() {
            let news = edit(Some(r"C:\t\News.xmp"));
            assert!(news.applies(Some(Path::new(r"C:\t\News.xmp"))));
            assert!(!news.applies(Some(Path::new(r"C:\t\Sport.xmp"))));
            assert!(!news.applies(None));
            let unsaved = edit(None);
            assert!(unsaved.applies(None));
            assert!(!unsaved.applies(Some(Path::new(r"C:\t\News.xmp"))));
        }

        #[test]
        fn the_template_row_shows_none_a_file_or_the_edit() {
            let news = Path::new(r"C:\t\News.xmp");
            assert_eq!(template_row_text(None, None), ("None".to_string(), true));
            assert_eq!(
                template_row_text(Some(news), None),
                ("News.xmp".to_string(), false)
            );
            assert_eq!(
                template_row_text(Some(news), Some(&edit(Some(r"C:\t\News.xmp")))),
                ("News.xmp (changed for this import)".to_string(), false)
            );
            assert_eq!(
                template_row_text(None, Some(&edit(None))),
                ("Not saved (this import only)".to_string(), false)
            );
            // An edit made with another file does not count: the row is as without it.
            assert_eq!(
                template_row_text(Some(news), Some(&edit(Some(r"C:\t\Sport.xmp")))),
                ("News.xmp".to_string(), false)
            );
            assert_eq!(
                template_row_text(None, Some(&edit(Some(r"C:\t\Sport.xmp")))),
                ("None".to_string(), true)
            );
        }
    }

    // --- The failed images of a batch are marked as errors (T290) ---

    mod batch_failures_in_error_colour {
        use super::super::metadata::{BatchSummary, StatusLine};
        use super::super::{EditorEvent, EditorStatus, MetadataWindow};
        use rawstride::{PanelText, panel_text};
        use std::path::PathBuf;

        #[test]
        fn a_failed_image_and_a_failed_read_after_the_batch_are_error_lines() {
            let path = PathBuf::from("rawstride-batch-a.jpg");
            let marked = vec![path.clone(), PathBuf::from("rawstride-batch-b.ARW")];
            let mut window = MetadataWindow::new(path.clone(), marked);
            let failure =
                "Could not save metadata for rawstride-batch-b.ARW: the file is read-only"
                    .to_owned();
            let summary = BatchSummary {
                written: 1,
                total: 2,
                failed: vec![failure.clone()],
                kept: Vec::new(),
                notices: Vec::new(),
            };
            assert_eq!(window.apply(EditorEvent::BatchDone(summary)), None);
            let mut expected = vec![
                StatusLine {
                    text: "Written to 1 of 2 images.".to_owned(),
                    error: false,
                },
                StatusLine {
                    text: failure,
                    error: true,
                },
            ];
            assert_eq!(window.status, EditorStatus::Batch(expected.clone()));

            let error = "the file could not be read".to_owned();
            assert_eq!(
                window.apply(EditorEvent::Reloaded {
                    path,
                    result: Err(error.clone()),
                }),
                None
            );
            expected.push(StatusLine {
                text: panel_text(&PanelText::ReadError(error)),
                error: true,
            });
            assert_eq!(window.status, EditorStatus::Batch(expected));
        }
    }

    // --- The capture-time window's reads (ADR 0020 C5-Q2, C5-Q3, T388) ---

    mod capture_window {
        use super::super::{CaptureDialog, capture_window_requests};
        use rawstride::filter_values::ExifSummary;
        use rawstride::{CameraKey, CaptureTime, CaptureWindow, SerialPart, Tabs};
        use std::collections::HashSet;
        use std::path::{Path, PathBuf};

        fn camera(serial: &str) -> ExifSummary {
            ExifSummary {
                make: Some("Maker".into()),
                model: Some("Model".into()),
                serial_number: Some(serial.into()),
                ..Default::default()
            }
        }

        fn record(tabs: &mut Tabs, path: &Path, exif: Option<&ExifSummary>) {
            tabs.record_capture(path, CaptureTime::parse("2026:12:01 10:00:00"), exif);
        }

        fn refresh(dialog: &mut CaptureDialog, tabs: &Tabs) {
            dialog.refresh(tabs.active().unwrap());
        }

        /// A tab with both reads recorded for every file, and a window on all of them.
        fn opened(cameras: &[ExifSummary]) -> (Tabs, Vec<PathBuf>, CaptureDialog) {
            let folder = std::env::temp_dir().join("rawstride-t388");
            let files: Vec<_> = (0..cameras.len())
                .map(|index| folder.join(format!("{index}.JPG")))
                .collect();
            let mut tabs = Tabs::default();
            tabs.open_in_active(folder.clone(), files.clone(), 0);
            for (path, exif) in files.iter().zip(cameras) {
                record(&mut tabs, path, Some(exif));
            }
            let xmp = files.iter().map(|path| (path.clone(), None)).collect();
            tabs.record_xmp_captures(None, xmp);
            let dialog = CaptureDialog {
                window: CaptureWindow::new(files.clone(), files[0].clone()),
                index: tabs.active_index(),
                folder: Some(folder),
                focus_cancel: false,
                escape: false,
            };
            (tabs, files, dialog)
        }

        fn groups(dialog: &CaptureDialog) -> Vec<(Option<&str>, SerialPart, usize)> {
            dialog
                .window
                .groups()
                .iter()
                .map(|group| {
                    let CameraKey { camera, serial } = &group.key;
                    (camera.as_deref(), serial.clone(), group.count)
                })
                .collect()
        }

        fn number(serial: &str) -> SerialPart {
            SerialPart::Number(serial.into())
        }

        #[test]
        fn after_a_reload_the_window_waits_for_every_camera() {
            let cameras = [camera("1"), camera("2"), camera("1")];
            let (mut tabs, files, mut dialog) = opened(&cameras);
            let none = HashSet::new();
            assert!(capture_window_requests(tabs.active().unwrap(), &files, &none).is_empty());

            // As Reload Folder: the capture times are kept, the cameras are not.
            tabs.active_mut().unwrap().filter_values.clear();
            let tab = tabs.active().unwrap();
            assert!(files.iter().all(|path| tab.capture.is_read(path)));
            assert_eq!(capture_window_requests(tab, &files, &none), files);
            let in_flight = HashSet::from([files[1].clone()]);
            assert_eq!(
                capture_window_requests(tab, &files, &in_flight),
                [files[0].clone(), files[2].clone()]
            );
            refresh(&mut dialog, &tabs);
            assert_eq!(dialog.window.reading(), Some((0, 3)));

            for (index, (path, exif)) in files.iter().zip(&cameras).enumerate() {
                assert_eq!(dialog.window.reading(), Some((index, 3)));
                record(&mut tabs, path, Some(exif));
                refresh(&mut dialog, &tabs);
            }
            assert_eq!(dialog.window.reading(), None);
            assert_eq!(
                groups(&dialog),
                [
                    (Some("Maker Model"), number("1"), 2),
                    (Some("Maker Model"), number("2"), 1),
                ]
            );
        }

        #[test]
        fn an_image_that_left_and_came_back_is_asked_for_and_joins_its_own_camera() {
            let cameras = [camera("1"), camera("2")];
            let (mut tabs, files, mut dialog) = opened(&cameras);
            let tab = tabs.active_mut().unwrap();
            assert!(tab.replace_files(vec![files[0].clone()], None, true, &|_| None));
            assert!(tab.replace_files(files.clone(), None, true, &|_| None));
            assert!(tab.capture.is_read(&files[1]));
            assert_eq!(
                capture_window_requests(tab, &files, &HashSet::new()),
                [files[1].clone()]
            );
            refresh(&mut dialog, &tabs);
            assert_eq!(dialog.window.reading(), Some((1, 2)));
            record(&mut tabs, &files[1], Some(&cameras[1]));
            refresh(&mut dialog, &tabs);
            assert_eq!(
                groups(&dialog),
                [
                    (Some("Maker Model"), number("1"), 1),
                    (Some("Maker Model"), number("2"), 1),
                ]
            );
        }

        #[test]
        fn an_image_whose_read_failed_is_ready_as_an_unknown_camera() {
            let (mut tabs, files, mut dialog) = opened(&[camera("1"), camera("2")]);
            record(&mut tabs, &files[1], None);
            let tab = tabs.active().unwrap();
            assert!(capture_window_requests(tab, &files, &HashSet::new()).is_empty());
            refresh(&mut dialog, &tabs);
            assert_eq!(dialog.window.reading(), None);
            assert_eq!(
                groups(&dialog),
                [
                    (Some("Maker Model"), SerialPart::Any, 1),
                    (None, SerialPart::Any, 1),
                ]
            );
        }
    }

    // --- The right-click menu's Apply Template (ADR 0017 U13-Q27, T303) ---

    mod apply_template {
        use super::super::metadata::BatchSummary;
        use super::super::{TemplateBatchReport, template_batch_report, template_targets};
        use std::path::{Path, PathBuf};

        /// The targets resolved against the working folder as the metadata cache keys them, in
        /// their order; the kinds without metadata support left out and counted.
        #[test]
        fn the_targets_less_the_files_without_metadata_support() {
            let paths = [
                PathBuf::from("a.ARW"),
                PathBuf::from("notes.txt"),
                PathBuf::from(r"C:\f\b.jpg"),
                PathBuf::from("c.NEF"),
                PathBuf::from("clip.mp4"),
            ];
            let cwd = Path::new(r"C:\work");
            assert_eq!(
                template_targets(&paths, Some(cwd)),
                (
                    vec![
                        PathBuf::from(r"C:\work\a.ARW"),
                        PathBuf::from(r"C:\f\b.jpg"),
                        PathBuf::from(r"C:\work\c.NEF"),
                    ],
                    2
                )
            );
            // Without a working folder the paths stay as the tab names them.
            assert_eq!(
                template_targets(&paths[..2], None),
                (vec![PathBuf::from("a.ARW")], 1)
            );
            assert_eq!(template_targets(&[], Some(cwd)), (Vec::new(), 0));
            assert_eq!(
                template_targets(&[PathBuf::from("notes.txt")], Some(cwd)),
                (Vec::new(), 1)
            );
        }

        fn summary(written: usize, total: usize, failed: usize, kept: usize) -> BatchSummary {
            BatchSummary {
                written,
                total,
                failed: (1..=failed)
                    .map(|n| format!("Could not save metadata for {n}.jpg: read-only"))
                    .collect(),
                kept: (1..=kept)
                    .map(|n| format!("Unresolved conflict kept: Keywords ({n}.jpg)"))
                    .collect(),
                notices: Vec::new(),
            }
        }

        /// Nothing failed and no notice: only the status line's text, singular and plural.
        #[test]
        fn a_batch_with_nothing_to_say_gives_the_done_line() {
            assert_eq!(
                template_batch_report("News", &summary(3, 3, 0, 0)),
                TemplateBatchReport::Applied("Template News applied to 3 images.".to_string())
            );
            assert_eq!(
                template_batch_report("News", &summary(1, 1, 0, 0)),
                TemplateBatchReport::Applied("Template News applied to 1 image.".to_string())
            );
        }

        /// A failure or a notice: the summary's lines in the message box (the written count, the
        /// failed files, the notices) and the written count in the status line.
        #[test]
        fn a_batch_with_a_failure_or_a_notice_gives_the_message_box() {
            let report = template_batch_report("News", &summary(2, 3, 1, 1));
            assert_eq!(
                report,
                TemplateBatchReport::Listed {
                    lines: vec![
                        "Written to 2 of 3 images.".to_string(),
                        "Could not save metadata for 1.jpg: read-only".to_string(),
                        "Unresolved conflict kept: Keywords (1.jpg)".to_string(),
                    ],
                    message: "Written to 2 of 3 images.".to_string(),
                }
            );
            let notice_only = template_batch_report("News", &summary(3, 3, 0, 1));
            assert!(matches!(notice_only, TemplateBatchReport::Listed { .. }));
        }

        /// At most 20 lines, then "… and {more} more"; exactly 20 lines get no "more" line.
        #[test]
        fn the_message_box_shows_at_most_twenty_lines() {
            let TemplateBatchReport::Listed { lines, message } =
                template_batch_report("News", &summary(5, 30, 25, 0))
            else {
                panic!("a batch with failures is listed");
            };
            assert_eq!(lines.len(), 21);
            assert_eq!(lines[0], "Written to 5 of 30 images.");
            assert_eq!(lines[19], "Could not save metadata for 19.jpg: read-only");
            assert_eq!(lines[20], "… and 6 more");
            assert_eq!(message, "Written to 5 of 30 images.");

            let TemplateBatchReport::Listed { lines, .. } =
                template_batch_report("News", &summary(11, 30, 19, 0))
            else {
                panic!("a batch with failures is listed");
            };
            assert_eq!(lines.len(), 20);
            assert_eq!(lines[19], "Could not save metadata for 19.jpg: read-only");
        }
    }

    // --- A metadata write waits for the inspector's histogram read (U7c-Q4, T144) ---

    mod write_waits_for_the_histogram_read {
        use super::super::{release_before_write, release_in_both};
        use rawstride::{HistogramReader, HistogramReads, HistogramSubmit, file_stamp};
        use rawstride_metadata::safe_write::ImageCheck;
        use rawstride_viewcore::{
            Backend, DecodeError, ImageSize, Levels, Rect, Rgb, Source, Statistics,
            StatisticsOrigin,
        };
        use std::path::{Path, PathBuf};
        use std::sync::{Arc, Condvar, Mutex, mpsc};
        use std::time::{Duration, Instant};

        type Log = Arc<Mutex<Vec<&'static str>>>;

        fn note(log: &Log, step: &'static str) {
            log.lock().unwrap_or_else(|e| e.into_inner()).push(step);
        }

        fn steps(log: &Log) -> Vec<&'static str> {
            log.lock().unwrap_or_else(|e| e.into_inner()).clone()
        }

        /// A test reader's backend that records the order of its steps; its statistics wait at a
        /// gate until the test opens it.
        #[derive(Clone)]
        struct Recording {
            log: Log,
            gate: Arc<(Mutex<(bool, bool)>, Condvar)>,
        }

        impl Recording {
            fn wait_until_reading(&self) {
                let (state, changed) = &*self.gate;
                let end = Instant::now() + Duration::from_secs(10);
                let mut state = state.lock().unwrap_or_else(|e| e.into_inner());
                while !state.0 {
                    let now = Instant::now();
                    assert!(now < end, "the read did not start");
                    state = match changed.wait_timeout(state, end - now) {
                        Ok((state, _)) => state,
                        Err(e) => e.into_inner().0,
                    };
                }
            }

            fn open_gate(&self) {
                let (state, changed) = &*self.gate;
                state.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
                changed.notify_all();
            }
        }

        /// The session notes when it is dropped, so the test sees the file let go.
        struct Session(Log);

        impl Drop for Session {
            fn drop(&mut self) {
                note(&self.0, "session dropped");
            }
        }

        impl Backend for Recording {
            type Session = Session;
            fn open(&self, _: &Path, _: Source) -> Result<(Session, ImageSize), DecodeError> {
                note(&self.log, "opened");
                Ok((
                    Session(self.log.clone()),
                    ImageSize {
                        w: 2,
                        h: 2,
                        flip: 0,
                    },
                ))
            }
            fn render_half(&self, _: &mut Session) -> Result<Rgb, DecodeError> {
                Err(DecodeError::new("nothing is rendered"))
            }
            fn render_region(&self, _: &mut Session, _: Rect) -> Result<Rgb, DecodeError> {
                Err(DecodeError::new("nothing is rendered"))
            }
            fn statistics(
                &self,
                _: &mut Session,
                _levels: rawstride_viewcore::Levels,
            ) -> Option<Statistics> {
                let (state, changed) = &*self.gate;
                let mut state = state.lock().unwrap_or_else(|e| e.into_inner());
                state.0 = true;
                changed.notify_all();
                while !state.1 {
                    state = match changed.wait(state) {
                        Ok(state) => state,
                        Err(e) => e.into_inner(),
                    };
                }
                drop(state);
                note(&self.log, "statistics");
                Some(Statistics::of_rgb8(StatisticsOrigin::Tiff, &[0; 12]))
            }
        }

        #[test]
        fn a_write_of_the_file_being_read_waits_for_the_read() {
            let log: Log = Arc::default();
            let backend = Recording {
                log: log.clone(),
                gate: Arc::default(),
            };
            let reads = HistogramReads::default();
            let mut reader = HistogramReader::start(backend.clone(), reads.clone());
            let path = std::env::temp_dir().join("rawstride-write-waits.DNG");
            assert!(
                reader
                    .read_histogram(path.clone(), Source::Raw, Levels::DEFAULT)
                    .is_ok()
            );
            backend.wait_until_reading();

            let core_log = log.clone();
            let check = release_before_write(
                move |_: &Path| note(&core_log, "view core released"),
                reads,
                true,
            );
            let (done, finished) = mpsc::channel();
            let write_log = log.clone();
            let write_path: PathBuf = path.clone();
            let writer = std::thread::spawn(move || {
                check.release(&write_path);
                note(&write_log, "written");
                let _ = done.send(());
            });
            // the write waits while the read holds the file
            assert_eq!(
                finished.recv_timeout(Duration::from_millis(300)),
                Err(mpsc::RecvTimeoutError::Timeout)
            );
            backend.open_gate();
            assert_eq!(finished.recv_timeout(Duration::from_secs(10)), Ok(()));
            assert!(writer.join().is_ok());
            assert_eq!(
                steps(&log),
                [
                    "opened",
                    "view core released",
                    "statistics",
                    "session dropped",
                    "written"
                ]
            );
            // the read's result still comes back
            let end = Instant::now() + Duration::from_secs(10);
            let read = loop {
                if let Ok(read) = reader.try_recv() {
                    break read;
                }
                assert!(Instant::now() < end, "no result");
                std::thread::sleep(Duration::from_millis(5));
            };
            assert_eq!(read.path, path);
            assert!(matches!(
                read.statistics,
                rawstride_viewcore::ImageStatistics::Available(_)
            ));

            // a write of another file does not wait
            let other = release_before_write(|_: &Path| {}, HistogramReads::default(), true);
            let t0 = Instant::now();
            other.release(Path::new("elsewhere.DNG"));
            assert!(t0.elapsed() < Duration::from_secs(1));
        }

        /// The release before a move waits for the histogram read too (review of T177): a move
        /// must not meet a file the reader has open.
        #[test]
        fn a_move_of_the_file_being_read_waits_for_the_read() {
            let log: Log = Arc::default();
            let backend = Recording {
                log: log.clone(),
                gate: Arc::default(),
            };
            let reads = HistogramReads::default();
            let mut reader = HistogramReader::start(backend.clone(), reads.clone());
            let path = std::env::temp_dir().join("rawstride-move-waits.DNG");
            assert!(
                reader
                    .read_histogram(path.clone(), Source::Raw, Levels::DEFAULT)
                    .is_ok()
            );
            backend.wait_until_reading();

            let core_log = log.clone();
            let check = release_before_write(
                move |_: &Path| note(&core_log, "view core released"),
                reads.clone(),
                true,
            );
            let (done, finished) = mpsc::channel();
            let move_log = log.clone();
            let move_path: PathBuf = path.clone();
            let mover = std::thread::spawn(move || {
                check.release_for_move(&move_path);
                note(&move_log, "moved");
                let _ = done.send(());
            });
            // the move waits while the read holds the file
            assert_eq!(
                finished.recv_timeout(Duration::from_millis(300)),
                Err(mpsc::RecvTimeoutError::Timeout)
            );
            backend.open_gate();
            assert_eq!(finished.recv_timeout(Duration::from_secs(10)), Ok(()));
            assert!(mover.join().is_ok());
            assert_eq!(
                steps(&log),
                [
                    "opened",
                    "view core released",
                    "statistics",
                    "session dropped",
                    "moved"
                ]
            );
            // and notes no stamp
            assert_eq!(reads.take_before_write(&path), None);
        }

        #[test]
        fn a_write_releases_the_file_in_both_view_cores_before_it_waits_for_the_read() {
            let log: Log = Arc::default();
            let backend = Recording {
                log: log.clone(),
                gate: Arc::default(),
            };
            let reads = HistogramReads::default();
            let reader_reads = reads.clone();
            let mut reader = HistogramReader::start(backend.clone(), reader_reads);
            let path = std::env::temp_dir().join("rawstride-write-releases-both.DNG");
            assert!(
                reader
                    .read_histogram(path.clone(), Source::Raw, Levels::DEFAULT)
                    .is_ok()
            );
            backend.wait_until_reading();

            let second_log = log.clone();
            let first_log = log.clone();
            let check = release_before_write(
                release_in_both(
                    move |_: &Path| note(&second_log, "second view core released"),
                    move |_: &Path| note(&first_log, "view core released"),
                ),
                reads,
                true,
            );
            let (done, finished) = mpsc::channel();
            let write_log = log.clone();
            let write_path: PathBuf = path.clone();
            let writer = std::thread::spawn(move || {
                check.release(&write_path);
                note(&write_log, "written");
                let _ = done.send(());
            });
            // both cores have let go, the second first, while the write still waits for the read
            assert_eq!(
                finished.recv_timeout(Duration::from_millis(300)),
                Err(mpsc::RecvTimeoutError::Timeout)
            );
            assert_eq!(
                steps(&log),
                ["opened", "second view core released", "view core released"]
            );
            backend.open_gate();
            assert_eq!(finished.recv_timeout(Duration::from_secs(10)), Ok(()));
            assert!(writer.join().is_ok());
            assert_eq!(
                steps(&log),
                [
                    "opened",
                    "second view core released",
                    "view core released",
                    "statistics",
                    "session dropped",
                    "written"
                ]
            );
        }

        #[test]
        fn the_release_notes_the_stamp_before_the_write_when_asked_to() {
            let folder = std::env::temp_dir()
                .join(format!("rawstride-release-notes-{}", std::process::id()));
            assert!(std::fs::create_dir_all(&folder).is_ok());
            let path = folder.join("noted.DNG");
            assert!(std::fs::write(&path, b"before").is_ok());
            let before = file_stamp(&path);
            assert!(before.is_some());

            let log: Log = Arc::default();
            let core_log = log.clone();
            let reads = HistogramReads::default();
            let check = release_before_write(
                move |_: &Path| note(&core_log, "view core released"),
                reads.clone(),
                true,
            );
            check.release(&path);
            // noted when the release returns, after the view core let go
            assert_eq!(steps(&log), ["view core released"]);
            // the write changes the file; the noted stamp is the one before it
            assert!(std::fs::write(&path, b"after the metadata write").is_ok());
            assert_eq!(reads.take_before_write(&path), Some(before));
            assert_eq!(reads.take_before_write(&path), None);

            // the import's check notes nothing
            let import = release_before_write(|_: &Path| {}, reads.clone(), false);
            import.release(&path);
            assert_eq!(reads.take_before_write(&path), None);
            let _ = std::fs::remove_dir_all(&folder);
        }

        #[test]
        fn the_release_before_a_move_notes_no_stamp() {
            let folder =
                std::env::temp_dir().join(format!("rawstride-move-release-{}", std::process::id()));
            assert!(std::fs::create_dir_all(&folder).is_ok());
            let path = folder.join("moved.DNG");
            assert!(std::fs::write(&path, b"before").is_ok());
            let before = file_stamp(&path);
            assert!(before.is_some());

            let log: Log = Arc::default();
            let core_log = log.clone();
            let reads = HistogramReads::default();
            let check = release_before_write(
                move |_: &Path| note(&core_log, "view core released"),
                reads.clone(),
                true,
            );
            check.release_for_move(&path);
            // the view core let go, but no stamp is noted: no write answer would take it
            assert_eq!(steps(&log), ["view core released"]);
            assert_eq!(reads.take_before_write(&path), None);

            // a write's release afterwards still notes one
            check.release(&path);
            assert_eq!(steps(&log), ["view core released", "view core released"]);
            assert_eq!(reads.take_before_write(&path), Some(before));
            let _ = std::fs::remove_dir_all(&folder);
        }
    }

    // --- Where the metadata window opens (T131) ---

    /// The program window the placement tests use: 1600 × 1000 at the origin.
    fn placement_screen() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 1000.0))
    }

    #[test]
    fn metadata_window_opens_centred_on_a_larger_image_area() {
        let screen = placement_screen();
        let image_area = Rect::from_min_max(pos2(0.0, 60.0), pos2(1600.0, 970.0));
        let size = vec2(460.0, 640.0);
        let position = metadata_window_position(image_area, size, screen);
        let window = Rect::from_min_size(position, size);
        assert_eq!(window.center(), image_area.center());
        assert_eq!(position, pos2(570.0, 195.0));
    }

    #[test]
    fn metadata_window_opens_centred_on_an_image_area_beside_a_left_column() {
        let screen = placement_screen();
        // A left column 300 wide: the image area's centre is not the screen's.
        let image_area = Rect::from_min_max(pos2(300.0, 60.0), pos2(1600.0, 970.0));
        let size = vec2(460.0, 640.0);
        let position = metadata_window_position(image_area, size, screen);
        let window = Rect::from_min_size(position, size);
        assert_eq!(window.center(), image_area.center());
        assert_ne!(window.center().x, screen.center().x);
        assert_eq!(position, pos2(720.0, 195.0));
    }

    #[test]
    fn metadata_window_taller_than_the_image_area_keeps_its_top_inside_the_program_window() {
        // An image area 400 high in a program window 500 high: the window (640 high) is taller
        // than both, so centring alone would put its title bar above the program window.
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 500.0));
        let image_area = Rect::from_min_max(pos2(300.0, 60.0), pos2(1600.0, 460.0));
        let size = vec2(460.0, 640.0);
        let position = metadata_window_position(image_area, size, screen);
        assert!(
            position.y >= screen.top(),
            "top {} above the screen",
            position.y
        );
        assert_eq!(position.y, 0.0);
        // Still centred across.
        assert_eq!(position.x + size.x / 2.0, image_area.center().x);
    }

    #[test]
    fn metadata_window_lower_than_the_window_stays_centred_on_the_image_area() {
        // An image area lower than the window but a program window tall enough: the window is
        // centred on the area and stays inside the program window.
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 800.0));
        let image_area = Rect::from_min_max(pos2(0.0, 300.0), pos2(1600.0, 700.0));
        let size = vec2(460.0, 640.0);
        let position = metadata_window_position(image_area, size, screen);
        let window = Rect::from_min_size(position, size);
        assert!(window.top() >= screen.top());
        assert!(screen.contains_rect(window));
        // Centring alone would end at 820, below the program window: moved up to fit.
        assert_eq!(position.y, 160.0);
    }

    // --- The metadata window's two columns (ADR 0017 U10b-Q10, T304) ---

    /// The item counts of the default layout's shown sections, Rating and Label (no items)
    /// counted as one.
    fn item_counts(layout: &EditorLayout) -> Vec<f32> {
        layout
            .shown_sections()
            .into_iter()
            .map(|section| {
                let items = layout.shown_items(section).len();
                if section == EditorSection::RatingLabel {
                    assert_eq!(items, 0);
                    1.0
                } else {
                    assert!(items > 0, "{section:?} shows items");
                    items as f32
                }
            })
            .collect()
    }

    /// With no heights yet (the first frame), the split uses the item counts.
    #[test]
    fn section_estimates_without_heights_are_the_item_counts() {
        let layout = EditorLayout::default();
        let sections = layout.shown_sections();
        assert!(sections.contains(&EditorSection::RatingLabel));
        let estimates = section_estimates(&sections, &layout, &HashMap::new());
        assert_eq!(estimates, item_counts(&layout));
    }

    /// With every shown section's height from the last frame, the split uses the heights.
    #[test]
    fn section_estimates_with_every_height_are_the_heights() {
        let layout = EditorLayout::default();
        let sections = layout.shown_sections();
        let heights: HashMap<EditorSection, f32> = sections
            .iter()
            .enumerate()
            .map(|(index, section)| (*section, 100.0 + 10.0 * index as f32))
            .collect();
        let estimates = section_estimates(&sections, &layout, &heights);
        let expected: Vec<f32> = (0..sections.len())
            .map(|index| 100.0 + 10.0 * index as f32)
            .collect();
        assert_eq!(estimates, expected);
    }

    /// With one shown section's height missing, the item counts are used for all of them.
    #[test]
    fn section_estimates_with_one_height_missing_are_the_item_counts() {
        let layout = EditorLayout::default();
        let sections = layout.shown_sections();
        let mut heights: HashMap<EditorSection, f32> =
            sections.iter().map(|section| (*section, 250.0)).collect();
        heights.remove(&EditorSection::RatingLabel);
        let estimates = section_estimates(&sections, &layout, &heights);
        assert_eq!(estimates, item_counts(&layout));
        // A height kept for a section that is not shown does not count.
        heights.insert(EditorSection::RatingLabel, 250.0);
        let without_first = &sections[1..];
        assert_eq!(
            section_estimates(without_first, &layout, &heights),
            vec![250.0; without_first.len()]
        );
    }

    // --- `M` and "Apply to All Marked" with several images marked (ADR 0017 U12c, T126) ---

    /// A tab of six files shown in reverse order (5, 4, … 0), `current` the current one and
    /// `marked` Ctrl+clicked in that order.
    fn tab_with(mode: ViewMode, current: usize, marked: &[usize]) -> Tab {
        let mut tab = Tab {
            files: (0..6)
                .map(|n| PathBuf::from(format!("img{n}.jpg")))
                .collect(),
            current,
            mode,
            visible: (0..6).rev().collect(),
            ..Tab::default()
        };
        for &index in marked {
            tab.selection.ctrl_click(index, index);
        }
        tab
    }

    #[test]
    fn with_several_marked_m_opens_on_the_current_image_if_marked_else_the_first_marked_shown() {
        for mode in [ViewMode::Grid, ViewMode::Loupe] {
            // The current image is marked: it is the window's image.
            let tab = tab_with(mode, 3, &[1, 3, 4]);
            assert_eq!(tab.selection.count(), 3);
            assert_eq!(
                metadata_subject(Some(&tab), None),
                Some(PathBuf::from("img3.jpg")),
                "{mode:?}"
            );
            // It is not: the first marked image in the shown order (4, not 1).
            let tab = tab_with(mode, 0, &[1, 3, 4]);
            assert_eq!(
                metadata_subject(Some(&tab), None),
                Some(PathBuf::from("img4.jpg")),
                "{mode:?}"
            );
            // The marked images in the shown order.
            assert_eq!(
                marked_subjects(Some(&tab), None),
                [
                    PathBuf::from("img4.jpg"),
                    PathBuf::from("img3.jpg"),
                    PathBuf::from("img1.jpg")
                ],
                "{mode:?}"
            );
        }
    }

    #[test]
    fn with_one_marked_or_none_m_opens_on_the_current_image_as_before() {
        for mode in [ViewMode::Grid, ViewMode::Loupe] {
            let one = tab_with(mode, 2, &[4]);
            assert_eq!(one.selection.count(), 1);
            assert_eq!(
                metadata_subject(Some(&one), None),
                Some(PathBuf::from("img2.jpg")),
                "{mode:?}"
            );
            assert!(marked_subjects(Some(&one), None).is_empty());
            let none = tab_with(mode, 5, &[]);
            assert_eq!(
                metadata_subject(Some(&none), None),
                Some(PathBuf::from("img5.jpg")),
                "{mode:?}"
            );
            assert!(marked_subjects(Some(&none), None).is_empty());
            // A current image that is not shown opens nothing.
            let mut hidden = tab_with(mode, 5, &[]);
            hidden.visible.retain(|&index| index != 5);
            assert_eq!(metadata_subject(Some(&hidden), None), None, "{mode:?}");
        }
        assert_eq!(metadata_subject(None, None), None);
        assert!(marked_subjects(None, None).is_empty());
    }

    #[test]
    fn the_apply_plan_writes_the_other_supported_marked_images_and_counts_the_skipped() {
        let read = rawstride_metadata::read::MetadataRead {
            reconciled: rawstride_metadata::reconcile::Reconciled {
                metadata: rawstride_metadata::value::Metadata::new(),
                notices: Vec::new(),
                suggested_date_created: None,
            },
            file_notices: Vec::new(),
            state: rawstride_metadata::write_plan::FileState {
                kind: rawstride_metadata::reconcile::FileKind::Jpeg,
                iim_present: false,
                iim_charset: rawstride_metadata::iim::CodedCharset::Absent,
                iim_values: Vec::new(),
                digest: rawstride_metadata::reconcile::IimDigest::Missing,
                exif_present: rawstride_metadata::write_plan::ExifPresent::default(),
                xmp_present: rawstride_metadata::write_plan::XmpPresent::default(),
            },
        };
        let mut form = EditorForm::from_read(&read);
        match form.text_mut(EditorField::Headline) {
            Some(text) => *text = "Hav".to_owned(),
            None => panic!("the form has a headline field"),
        }
        let marked = [
            PathBuf::from("a.jpg"),
            PathBuf::from("b.png"),
            PathBuf::from("c.ARW"),
            PathBuf::from("d.DNG"),
        ];

        let plan = match ApplyPlan::new(&form, Path::new("a.jpg"), &marked) {
            Ok(plan) => plan,
            Err(errors) => panic!("no field error expected: {errors:?}"),
        };

        let others: Vec<&PathBuf> = plan.others.iter().map(|(path, _)| path).collect();
        assert_eq!(others, [&marked[2], &marked[3]]);
        assert!(
            plan.others
                .iter()
                .all(|(_, edits)| *edits == plan.this_image)
        );
        assert_eq!(
            plan.lines,
            [
                "Write 1 changed field to 3 images?",
                "Changed: Headline",
                "Skipped: 1 file",
            ]
        );

        // A field error gives no plan.
        match form.text_mut(EditorField::DateCreated) {
            Some(text) => *text = "igår".to_owned(),
            None => panic!("the form has a date field"),
        }
        assert!(ApplyPlan::new(&form, Path::new("a.jpg"), &marked).is_err());
    }

    /// "Apply to {n} Marked" only for a marked window image with something to write to the other
    /// images (review of T126).
    #[test]
    fn apply_needs_a_marked_window_image_and_something_for_the_other_images() {
        let mut metadata = rawstride_metadata::value::Metadata::new();
        for (id, value) in [("photoshop:Headline", "Hav"), ("dc:rights", "Copyright")] {
            let value = if id == "dc:rights" {
                rawstride_metadata::value::Value::LangAlt(
                    rawstride_metadata::value::LangAlt::from_entries(vec![(
                        "x-default".to_owned(),
                        value.to_owned(),
                    )]),
                )
            } else {
                rawstride_metadata::value::Value::Text(value.to_owned())
            };
            if let Err(error) =
                metadata.insert_read(id, value, rawstride_metadata::value::Origin::XmpEmbedded)
            {
                panic!("{id} inserted: {error:?}");
            }
        }
        let read = rawstride_metadata::read::MetadataRead {
            reconciled: rawstride_metadata::reconcile::Reconciled {
                metadata,
                notices: Vec::new(),
                suggested_date_created: None,
            },
            file_notices: Vec::new(),
            state: rawstride_metadata::write_plan::FileState {
                kind: rawstride_metadata::reconcile::FileKind::Jpeg,
                iim_present: false,
                iim_charset: rawstride_metadata::iim::CodedCharset::Absent,
                iim_values: Vec::new(),
                digest: rawstride_metadata::reconcile::IimDigest::Missing,
                exif_present: rawstride_metadata::write_plan::ExifPresent::default(),
                xmp_present: rawstride_metadata::write_plan::XmpPresent::default(),
            },
        };
        let marked = [PathBuf::from("a.jpg"), PathBuf::from("b.jpg")];
        let set_text =
            |form: &mut EditorForm, field: EditorField, text: &str| match form.text_mut(field) {
                Some(target) => *target = text.to_owned(),
                None => panic!("{field:?} is editable"),
            };

        // Nothing changed: nothing to apply.
        let untouched = EditorForm::from_read(&read);
        assert!(!apply_allowed(&untouched, Path::new("a.jpg"), &marked));

        // A changed field on a marked window image: allowed.
        let mut changed = EditorForm::from_read(&read);
        set_text(&mut changed, EditorField::Headline, "Kväll");
        assert!(apply_allowed(&changed, Path::new("a.jpg"), &marked));
        // The window moved to an image that is not marked: not allowed.
        assert!(!apply_allowed(&changed, Path::new("c.jpg"), &marked));
        // One image marked: not allowed.
        assert!(!apply_allowed(&changed, Path::new("a.jpg"), &marked[..1]));

        // Only an emptied copyright field, which stays on the window's image: nothing to write to
        // the other images, so not allowed (no write without edits to them).
        let mut copyright_only = EditorForm::from_read(&read);
        set_text(&mut copyright_only, EditorField::Copyright, "");
        assert!(copyright_only.edits().is_ok_and(|edits| !edits.is_empty()));
        assert!(!apply_allowed(&copyright_only, Path::new("a.jpg"), &marked));

        // A field error: not allowed.
        let mut bad_date = EditorForm::from_read(&read);
        set_text(&mut bad_date, EditorField::Headline, "Kväll");
        set_text(&mut bad_date, EditorField::DateCreated, "igår");
        assert!(!apply_allowed(&bad_date, Path::new("a.jpg"), &marked));
    }

    // --- rows as high as their buttons, the fields' frame (ADR 0017 U19, T395) ---

    /// What `measure` gives in a `Ui` with the program's fonts, text sizes, corners and spacing
    /// (T395). The fonts are set one frame before.
    fn measured<R>(mut measure: impl FnMut(&mut egui::Ui) -> R) -> R {
        let ctx = egui::Context::default();
        ctx.set_fonts(super::font_definitions());
        ctx.all_styles_mut(|style| {
            super::apply_text_sizes(style);
            super::apply_shapes(style, &super::LabValues::default());
        });
        ctx.run_ui(Default::default(), |_| {})
            .drop_without_applying_deltas();
        let mut result = None;
        ctx.run_ui(Default::default(), |ui| result = Some(measure(ui)))
            .drop_without_applying_deltas();
        result.expect("the frame was drawn")
    }

    #[test]
    fn button_row_height_is_the_height_of_a_button_and_a_field() {
        let (row, interact, heights) = measured(|ui| {
            let button = ui.button("Change").rect;
            let field = ui.text_edit_singleline(&mut String::from("text")).rect;
            let arrow = super::values_button(ui).rect;
            (
                super::button_row_height(ui),
                ui.spacing().interact_size.y,
                [
                    button.height(),
                    field.height(),
                    arrow.width(),
                    arrow.height(),
                ],
            )
        });
        for height in heights {
            assert!(
                (height - row).abs() <= 0.5,
                "{height} beside a row of {row}"
            );
            assert!(height > interact, "{height} is not above {interact}");
        }
        assert!(row > interact, "{row} is not above {interact}");
    }

    /// Each item's centre is at the same height, within 0.5 points (T400).
    fn assert_centred(what: &str, centres: &[f32]) {
        let first = centres.first().expect("an item");
        for centre in centres {
            assert!((centre - first).abs() <= 0.5, "{what}: {centres:?}");
        }
    }

    #[test]
    fn button_row_centres_a_label_and_a_check_box_before_a_field() {
        for wrap in [false, true] {
            let centres = measured(|ui| {
                super::button_row(ui, wrap, |ui| {
                    let mut text = String::from("text");
                    [
                        ui.label("Job"),
                        ui.add(egui::TextEdit::singleline(&mut text).desired_width(80.0)),
                        ui.label("First number"),
                        ui.add(egui::DragValue::new(&mut 1)),
                        ui.checkbox(&mut true, "Backup"),
                        ui.button("Choose"),
                    ]
                    .map(|response| response.rect.center().y)
                })
            });
            assert_centred(&format!("wrap {wrap}"), &centres);
        }
    }

    #[test]
    fn button_row_wraps_only_when_asked() {
        let row = |wrap: bool| {
            measured(|ui| {
                ui.set_max_width(150.0);
                super::button_row(ui, wrap, |ui| {
                    let wide = || egui::Button::new("Choose").min_size(egui::vec2(100.0, 0.0));
                    (ui.add(wide()).rect, ui.add(wide()).rect)
                })
            })
        };
        let (first, second) = row(true);
        assert!(first.width() > 75.0 && second.width() > 75.0);
        assert!(
            second.top() >= first.bottom(),
            "{second:?} is not below {first:?}"
        );
        let (first, second) = row(false);
        assert!(first.width() > 75.0 && second.width() > 75.0);
        assert_centred("not wrapped", &[first.center().y, second.center().y]);
    }

    #[test]
    fn button_row_centres_what_add_enabled_ui_holds() {
        let centres = measured(|ui| {
            super::button_row(ui, false, |ui| {
                let check = ui.checkbox(&mut true, "Backup").rect;
                let (field, button) = ui
                    .add_enabled_ui(true, |ui| {
                        let mut text = String::from("text");
                        (
                            ui.add(egui::TextEdit::singleline(&mut text).desired_width(80.0))
                                .rect,
                            ui.button("Choose").rect,
                        )
                    })
                    .inner;
                [check, field, button].map(|rect| rect.center().y)
            })
        });
        assert_centred("in add_enabled_ui", &centres);
    }

    /// The rows of T397's tests: a short row, a long label and a long value.
    const LABEL_VALUE_ROWS: [(&str, &str, Option<&str>); 3] = [
        ("ISO", "100", None),
        ("A label that is about forty letters long", "0", None),
        (
            "Lens",
            "A value with many words that is about eighty letters long so that it has to wrap",
            None,
        ),
    ];

    /// The rects of `rows` drawn `width` points wide, the `Ui`'s left and its item spacing.
    fn label_value_rects(
        width: f32,
        rows: &[(&str, &str, Option<&str>)],
    ) -> (Vec<[Rect; 2]>, f32, egui::Vec2) {
        measured(|ui| {
            ui.set_max_width(width);
            let left = ui.max_rect().left();
            let rects = super::draw_label_value_rows(ui, rows);
            (rects, left, ui.spacing().item_spacing)
        })
    }

    /// `actual` is `expected` within 0.5 points (T397).
    fn assert_near(what: &str, actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() <= 0.5,
            "{what}: {actual}, not {expected}"
        );
    }

    #[test]
    fn label_value_rows_put_values_in_one_column() {
        let (rects, left, spacing) = label_value_rects(300.0, &LABEL_VALUE_ROWS);
        assert_eq!(rects.len(), LABEL_VALUE_ROWS.len());
        for [label, value] in &rects {
            assert_near("value's left", value.left(), left + 120.0 + spacing.x);
            assert!(label.right() <= left + 120.0 + 0.5, "{label:?}");
            assert!(value.right() <= left + 300.0 + 0.5, "{value:?}");
            assert_near("tops", label.top(), value.top());
        }
        let [short, long_label, long_value] = [rects[0], rects[1], rects[2]];
        assert!(long_label[0].height() > short[0].height() + 0.5);
        assert!(long_value[1].height() > short[1].height() + 0.5);
        for pair in rects.windows(2) {
            let bottom = pair[0][0].bottom().max(pair[0][1].bottom());
            assert_near(
                "next row's top",
                pair[1][0].top(),
                bottom + spacing.y + super::PANEL_ROW_SPACING,
            );
        }
    }

    #[test]
    fn label_value_rows_use_the_widest_label() {
        let (rects, left, spacing) =
            label_value_rects(300.0, &[("ISO", "100", None), ("Lens", "x", None)]);
        assert_eq!(rects.len(), 2);
        let widest = rects[0][0].width().max(rects[1][0].width());
        for [_, value] in &rects {
            assert_near("value's left", value.left(), left + widest + spacing.x);
        }
    }

    #[test]
    fn label_value_rows_put_the_label_above_below_240_points() {
        let (rects, _, spacing) = label_value_rects(239.0, &LABEL_VALUE_ROWS);
        assert_eq!(rects.len(), LABEL_VALUE_ROWS.len());
        for [label, value] in &rects {
            assert_near("value's left", value.left(), label.left());
            assert_near("value's top", value.top(), label.bottom() + spacing.y);
        }
    }

    #[test]
    fn key_columns_rows_hold_their_buttons() {
        let (row, button) = measured(|ui| {
            let columns = super::key_columns(ui, &super::KeyMap::default(), 220.0, 800.0);
            (columns.row_height, ui.button("Change").rect.height())
        });
        assert!(row >= button, "a button of {button} in a row of {row}");
    }

    #[test]
    fn with_field_border_shows_a_frame_in_a_menu_and_puts_the_stroke_back() {
        use egui::Stroke;

        for theme in super::THEMES {
            let border = super::palette(theme).field_border;
            measured(|ui| {
                let inactive = |ui: &egui::Ui| ui.visuals().widgets.inactive.bg_stroke;
                *ui.visuals_mut() = super::visuals(theme);
                egui::containers::menu::menu_style(ui.style_mut());
                assert_eq!(inactive(ui), Stroke::NONE);
                let inside = super::with_field_border(ui, |ui| inactive(ui));
                assert_eq!(inside, Stroke::new(1.0, border), "{theme:?}");
                assert_eq!(inactive(ui), Stroke::NONE, "{theme:?}");

                let wide = Stroke::new(1.5, Color32::RED);
                ui.visuals_mut().widgets.inactive.bg_stroke = wide;
                let inside = super::with_field_border(ui, |ui| inactive(ui));
                assert_eq!(inside, Stroke::new(1.5, border), "{theme:?}");
                assert_eq!(inactive(ui), wide, "{theme:?}");
            });
        }
    }

    #[test]
    fn with_field_border_shows_the_accent_in_a_menu_under_the_pointer() {
        use egui::Stroke;

        for theme in super::THEMES {
            let accent = Stroke::new(1.0, super::palette(theme).accent);
            measured(|ui| {
                // The strokes of `hovered`, `active` and `open`.
                let strokes = |ui: &egui::Ui| {
                    let widgets = &ui.visuals().widgets;
                    [
                        widgets.hovered.bg_stroke,
                        widgets.active.bg_stroke,
                        widgets.open.bg_stroke,
                    ]
                };
                *ui.visuals_mut() = super::visuals(theme);
                egui::containers::menu::menu_style(ui.style_mut());
                let none = [Stroke::NONE; 3];
                assert_eq!(strokes(ui), none);
                let inside = super::with_field_border(ui, |ui| strokes(ui));
                assert_eq!(inside, [accent, accent, Stroke::NONE], "{theme:?}");
                assert_eq!(strokes(ui), none, "{theme:?}");

                let red = Stroke::new(1.5, Color32::RED);
                let blue = Stroke::new(2.5, Color32::BLUE);
                ui.visuals_mut().widgets.hovered.bg_stroke = red;
                ui.visuals_mut().widgets.active.bg_stroke = blue;
                let wide = [red, blue, Stroke::NONE];
                let inside = super::with_field_border(ui, |ui| strokes(ui));
                assert_eq!(inside, wide, "{theme:?}");
                assert_eq!(strokes(ui), wide, "{theme:?}");

                ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
                let mixed = [Stroke::NONE, blue, Stroke::NONE];
                let inside = super::with_field_border(ui, |ui| strokes(ui));
                assert_eq!(inside, [accent, blue, Stroke::NONE], "{theme:?}");
                assert_eq!(strokes(ui), mixed, "{theme:?}");
            });
        }
    }

    // --- no user-visible string literal in the drawing code (T116, rule 13) ---

    /// Drawing calls checked in every Rust source file for direct string literal arguments.
    const TEXT_CALLS: [&str; 12] = [
        "label(",
        "button(",
        "Button::new(",
        "checkbox(",
        "on_hover_text(",
        "hint_text(",
        "selectable_label(",
        "selectable_value(",
        "pick_folder(",
        "small_button(",
        "menu_button(",
        "colored_label(",
    ];

    /// Finds direct string literal arguments to [`TEXT_CALLS`] before the first private or
    /// `pub(crate)` test module in `source`. It skips comment lines, longer identifiers and
    /// literals in nested calls. Each finding names the file and the line where the call starts.
    fn literal_text_calls(file: &str, source: &str) -> Vec<String> {
        let code_end = [
            "\n#[cfg(test)]\nmod tests",
            "\n#[cfg(test)]\npub(crate) mod tests",
        ]
        .iter()
        .filter_map(|marker| source.find(marker))
        .min()
        .unwrap_or(source.len());
        // The non-comment lines as one text, and the 1-based line number of each byte in it.
        let mut text = String::new();
        let mut line_of = Vec::new();
        for (index, line) in source[..code_end].lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            text.push_str(line);
            text.push('\n');
            line_of.extend(std::iter::repeat_n(index + 1, line.len() + 1));
        }
        let bytes = text.as_bytes();
        let mut found = Vec::new();
        for call in TEXT_CALLS {
            for (start, _) in text.match_indices(call) {
                if start > 0
                    && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_')
                {
                    continue;
                }
                let mut at = start + call.len();
                let mut depth = 1;
                while at < bytes.len() && depth > 0 {
                    match bytes[at] {
                        b'"' if depth == 1 => {
                            found.push(format!(
                                "{file}:{}: a string literal is passed to `{call}`",
                                line_of[start]
                            ));
                            break;
                        }
                        b'"' => {
                            // Skip a nested string, with its escapes.
                            at += 1;
                            while at < bytes.len() && bytes[at] != b'"' {
                                if bytes[at] == b'\\' {
                                    at += 1;
                                }
                                at += 1;
                            }
                        }
                        b'\'' if bytes.get(at + 2) == Some(&b'\'') => at += 2,
                        b'(' | b'[' | b'{' => depth += 1,
                        b')' | b']' | b'}' => depth -= 1,
                        _ => {}
                    }
                    at += 1;
                }
            }
        }
        found
    }

    #[test]
    fn the_check_finds_a_literal_passed_to_a_text_call() {
        let source = "fn draw(ui: &mut egui::Ui) {\n\
                      ui.label(\"Källa\");\n\
                      ui.checkbox(\n    &mut on,\n    \"Backup\",\n);\n\
                      // ui.button(\"Stäng\");\n\
                      ui.label(text);\n\
                      ui.label(format!(\"{n}\"));\n\
                      }\n\
                      #[cfg(test)]\nmod tests {\n    ui.label(\"test\");\n}\n";
        assert_eq!(
            literal_text_calls("main.rs", source),
            [
                "main.rs:2: a string literal is passed to `label(`",
                "main.rs:3: a string literal is passed to `checkbox(`",
            ]
        );
    }

    #[test]
    fn the_check_ignores_a_longer_name_that_ends_in_a_text_call() {
        let source = "fn f() {\n    property_label(\"dc:title\", Language::En);\n    my_button(\"x\");\n    ui.colored_label(red, \"x\");\n    ui.label(\"x\");\n}\n";
        assert_eq!(
            literal_text_calls("a.rs", source),
            [
                "a.rs:5: a string literal is passed to `label(`",
                "a.rs:4: a string literal is passed to `colored_label(`",
            ]
        );
    }

    #[test]
    fn the_check_names_the_file_it_reads() {
        assert_eq!(
            literal_text_calls("shell/menu.rs", "ui.button(\"x\");\n"),
            ["shell/menu.rs:1: a string literal is passed to `button(`"]
        );
    }

    /// Adds the `.rs` files under `folder`, with their sources, to `out`, sorted by path.
    fn rust_sources(folder: &Path, out: &mut Vec<(PathBuf, String)>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(folder)
            .unwrap_or_else(|error| panic!("read {}: {error}", folder.display()))
            .map(|entry| entry.unwrap_or_else(|error| panic!("{error}")).path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                rust_sources(&path, out);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let source = std::fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
                out.push((path, source));
            }
        }
    }

    #[test]
    fn the_drawing_code_passes_no_string_literal_to_a_text_call() {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
        let mut sources = Vec::new();
        rust_sources(root, &mut sources);
        let sources: Vec<_> = sources
            .into_iter()
            .map(|(path, source)| {
                let name = path.strip_prefix(root).expect("source is under src");
                (name.display().to_string().replace('\\', "/"), source)
            })
            .collect();
        for required in ["main.rs", "lib.rs", "editor.rs"] {
            assert!(
                sources.iter().any(|(name, _)| name == required),
                "did not read {required}"
            );
        }
        let found: Vec<_> = sources
            .iter()
            .flat_map(|(name, source)| literal_text_calls(name, source))
            .collect();
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    // --- the metadata window's move and close (ADR 0017 §2.3.1, U12-Q4, U12-Q5, T112) ---

    #[test]
    fn without_edits_a_move_or_close_is_done_at_once_whatever_the_answer_or_outcome() {
        let outcomes = [
            None,
            Some(WriteOutcome::Success),
            Some(WriteOutcome::Notices),
            Some(WriteOutcome::Failure),
            Some(WriteOutcome::FieldErrors),
        ];
        for answer in [SaveAnswer::Save, SaveAnswer::Discard, SaveAnswer::Cancel] {
            for outcome in outcomes {
                assert_eq!(
                    leave_decision(false, answer, outcome),
                    LeaveDecision::Leave,
                    "{answer:?} {outcome:?}"
                );
            }
        }
    }

    #[test]
    fn with_edits_spara_writes_first_and_its_outcome_decides() {
        assert_eq!(
            leave_decision(true, SaveAnswer::Save, None),
            LeaveDecision::Write
        );
        assert_eq!(
            leave_decision(true, SaveAnswer::Save, Some(WriteOutcome::Success)),
            LeaveDecision::Leave,
            "success without notices: the move or the close is done"
        );
        assert_eq!(
            leave_decision(true, SaveAnswer::Save, Some(WriteOutcome::Failure)),
            LeaveDecision::StayWithEdits,
            "a failure keeps the window on the image with the edits"
        );
        assert_eq!(
            leave_decision(true, SaveAnswer::Save, Some(WriteOutcome::FieldErrors)),
            LeaveDecision::StayWithEdits,
            "field errors: nothing written, no move"
        );
        assert_eq!(
            leave_decision(true, SaveAnswer::Save, Some(WriteOutcome::Notices)),
            LeaveDecision::StayShowingNotices,
            "notices: the window stays and shows them"
        );
    }

    #[test]
    fn with_edits_slang_leaves_and_avbryt_stays_with_the_edits() {
        let outcomes = [
            None,
            Some(WriteOutcome::Success),
            Some(WriteOutcome::Notices),
            Some(WriteOutcome::Failure),
            Some(WriteOutcome::FieldErrors),
        ];
        for outcome in outcomes {
            assert_eq!(
                leave_decision(true, SaveAnswer::Discard, outcome),
                LeaveDecision::Leave,
                "{outcome:?}"
            );
            assert_eq!(
                leave_decision(true, SaveAnswer::Cancel, outcome),
                LeaveDecision::StayWithEdits,
                "{outcome:?}"
            );
        }
    }

    #[test]
    fn every_encoding_choice_has_a_text() {
        assert_eq!(FALLBACK_CHOICES, [Fallback::Windows1252, Fallback::Latin1]);
        assert_eq!(
            fallback_text(Fallback::Windows1252),
            "Windows-1252 (Western European)"
        );
        assert_eq!(fallback_text(Fallback::Latin1), "ISO 8859-1 (Latin-1)");
        for fallback in FALLBACK_CHOICES {
            assert!(!fallback_text(fallback).is_empty(), "{fallback:?}");
        }
    }

    #[test]
    fn a_relative_path_is_resolved_from_the_current_folder_and_an_absolute_one_is_kept() {
        let cwd = std::env::temp_dir().join("rawstride-cwd");
        assert_eq!(
            resolve_path(&cwd, Path::new("shoot/IMG_001.ARW")),
            cwd.join("shoot").join("IMG_001.ARW")
        );
        assert_eq!(
            resolve_path(&cwd, Path::new("IMG_001.ARW")),
            cwd.join("IMG_001.ARW")
        );
        let absolute = std::env::temp_dir().join("other").join("IMG_002.ARW");
        assert!(absolute.is_absolute());
        assert_eq!(resolve_path(&cwd, &absolute), absolute);

        // The same result as `resolve_paths`, which the view core and the metadata cache get.
        let files = [PathBuf::from("shoot/IMG_001.ARW"), absolute.clone()];
        let current_dir = match std::env::current_dir() {
            Ok(current_dir) => current_dir,
            Err(error) => panic!("current directory should be available: {error}"),
        };
        let resolved = match resolve_paths(&files) {
            Ok(resolved) => resolved,
            Err(error) => panic!("current directory should be available: {error}"),
        };
        assert_eq!(
            resolved,
            [resolve_path(&current_dir, &files[0]), absolute.clone()]
        );
        assert!(resolved.iter().all(|path| path.is_absolute()));
    }

    #[test]
    fn thumbnail_priority_span_runs_from_the_smallest_to_the_largest_file_index() {
        // The visible cells under a filter (ADR 0014 §4.2): file indexes with gaps.
        assert_eq!(index_span([0, 4, 8, 9].into_iter()), 0..10);
        assert_eq!(index_span([9, 2, 5].into_iter()), 2..10);
        assert_eq!(index_span([7].into_iter()), 7..8);
        assert_eq!(index_span(std::iter::empty()), 0..0);
        assert_eq!(index_span([usize::MAX].into_iter()), usize::MAX..usize::MAX);
    }

    #[test]
    fn label_pill_is_inset_six_points_sideways_and_two_vertically() {
        let row = Rect::from_min_max(pos2(100.0, 282.0), pos2(300.0, 300.0));

        let pill = label_pill(row);

        assert_eq!(
            pill,
            Rect::from_min_max(pos2(106.0, 284.0), pos2(294.0, 298.0))
        );
        assert!(row.contains_rect(pill));
    }

    #[test]
    fn the_windows_other_metadata_leaves_out_every_field_and_the_contact_info() {
        let properties = window_editor_properties();

        // 47 fields, eight of them (the address, Email, Phone, Web URL) in the contact structure,
        // which is now left out as a whole (T123, point 7); and the rating and the label, shown in
        // the Rating and Label section (T124, point 6). The seven fields of the Licence (PLUS)
        // section (T128) are seven of them. Location Created and Location Shown, edited in Time
        // and Place (T136), and Genre, Image Creator, Copyright Owner, Licensor and Image
        // Supplier, edited in Assignment and Licence (PLUS) (T139), are left out too, and so are
        // Person Shown with Details, Product Shown, Artwork or Object, Contributor, CV-Term About
        // Image and Image Registry Entry (T143).
        assert_eq!(properties.len(), 55);
        for id in [
            "dc:title",
            "dc:description",
            "dc:subject",
            "photoshop:City",
            "Iptc4xmpCore:CreatorContactInfo",
            "Iptc4xmpCore:ExtDescrAccessibility",
            "photoshop:CaptionWriter",
            "Iptc4xmpExt:PersonInImage",
            "Iptc4xmpExt:OrganisationInImageName",
            "Iptc4xmpExt:OrganisationInImageCode",
            "Iptc4xmpExt:Event",
            "xmpRights:WebStatement",
            "xmpRights:Marked",
            "Iptc4xmpCore:SubjectCode",
            "Iptc4xmpCore:Scene",
            "photoshop:Urgency",
            "photoshop:Category",
            "photoshop:SupplementalCategories",
            "xmp:Rating",
            "xmp:Label",
            "Iptc4xmpExt:LocationCreated",
            "Iptc4xmpExt:LocationShown",
            "Iptc4xmpExt:Genre",
            "plus:ImageCreator",
            "plus:CopyrightOwner",
            "plus:Licensor",
            "plus:ImageSupplier",
            "Iptc4xmpExt:PersonInImageWDetails",
            "Iptc4xmpExt:ProductInImage",
            "Iptc4xmpExt:ArtworkOrObject",
            "Iptc4xmpExt:Contributor",
            "Iptc4xmpExt:AboutCvTerm",
            "Iptc4xmpExt:RegistryId",
        ] {
            assert!(properties.contains(&id), "{id}");
        }
        // Each property once.
        let mut unique = properties.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), properties.len());
        // The other structures (Image Region and the rights expressions, not in U11c-Q1) and
        // Intellectual Genre (U10-Q4) stay under Other Metadata.
        for id in [
            "Iptc4xmpCore:IntellectualGenre",
            "Iptc4xmpExt:ImageRegion",
            "Iptc4xmpExt:EmbdEncRightsExpr",
            "Iptc4xmpExt:LinkedEncRightsExpr",
        ] {
            assert!(!properties.contains(&id), "{id}");
        }
    }

    /// Other Metadata of a read with new fields, the deprecated fields, the contact structure and
    /// one property that is not a field: only that one is listed (T123, point 7).
    #[test]
    fn other_metadata_lists_no_new_field() {
        use rawstride_metadata::iim::CodedCharset;
        use rawstride_metadata::read::MetadataRead;
        use rawstride_metadata::reconcile::{FileKind, IimDigest, Reconciled};
        use rawstride_metadata::value::{Metadata, Origin, StructValue, Value};
        use rawstride_metadata::write_plan::{ExifPresent, FileState, XmpPresent};

        let text = |s: &str| Value::Text(s.to_string());
        let mut metadata = Metadata::new();
        for (id, value) in [
            ("photoshop:CaptionWriter", text("Anna")),
            ("Iptc4xmpExt:PersonInImage", Value::List(vec!["Per".into()])),
            ("Iptc4xmpCore:Scene", Value::List(vec!["011900".into()])),
            ("xmpRights:WebStatement", text("https://example.com")),
            ("xmpRights:Marked", text("True")),
            ("photoshop:Urgency", Value::Number("5".into())),
            ("photoshop:Category", text("SPO")),
            (
                "Iptc4xmpCore:CreatorContactInfo",
                Value::Struct(StructValue {
                    fields: vec![("Iptc4xmpCore:CiAdrCity".into(), text("Umeå"))],
                }),
            ),
            ("Iptc4xmpCore:IntellectualGenre", text("Nyhet")),
            // Shown by the Rating and Label section (T124, point 6).
            ("xmp:Rating", Value::Number("3".into())),
            ("xmp:Label", text("Red")),
        ] {
            metadata
                .insert_read(id, value, Origin::XmpEmbedded)
                .unwrap();
        }
        let read = MetadataRead {
            reconciled: Reconciled {
                metadata,
                notices: Vec::new(),
                suggested_date_created: None,
            },
            file_notices: Vec::new(),
            state: FileState {
                kind: FileKind::Jpeg,
                iim_present: false,
                iim_charset: CodedCharset::Absent,
                iim_values: Vec::new(),
                digest: IimDigest::Missing,
                exif_present: ExifPresent::default(),
                xmp_present: XmpPresent::default(),
            },
        };
        let rows = other_values(&read, &window_editor_properties());
        let labels: Vec<&str> = rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, ["Intellectual Genre"]);
    }

    /// The Licence (PLUS) section's properties are fields, left out of Other Metadata (T128,
    /// point 7), and so are its PLUS structures, edited as lists (T139, point 5); Model Age stays
    /// there.
    #[test]
    fn other_metadata_leaves_out_the_licence_fields() {
        use rawstride_metadata::iim::CodedCharset;
        use rawstride_metadata::read::MetadataRead;
        use rawstride_metadata::reconcile::{FileKind, IimDigest, Reconciled};
        use rawstride_metadata::value::{Metadata, Origin, StructValue, Value};
        use rawstride_metadata::write_plan::{ExifPresent, FileState, XmpPresent};

        let properties = window_editor_properties();
        let licence = [
            "plus:ModelReleaseStatus",
            "plus:ModelReleaseID",
            "plus:MinorModelAgeDisclosure",
            "plus:PropertyReleaseStatus",
            "plus:PropertyReleaseID",
            "plus:DataMining",
            "Iptc4xmpExt:DigitalSourceType",
        ];
        for id in licence {
            assert!(properties.contains(&id), "{id}");
        }
        for id in [
            "plus:ImageCreator",
            "plus:CopyrightOwner",
            "plus:Licensor",
            "plus:ImageSupplier",
        ] {
            assert!(properties.contains(&id), "{id}");
        }
        assert!(!properties.contains(&"Iptc4xmpExt:ModelAge"));

        let text = |s: &str| Value::Text(s.to_string());
        let mut metadata = Metadata::new();
        for (id, value) in [
            ("plus:ModelReleaseStatus", text("MR-NAP")),
            ("plus:ModelReleaseID", Value::List(vec!["MR-1".into()])),
            ("plus:MinorModelAgeDisclosure", text("AG-A25")),
            ("plus:PropertyReleaseStatus", text("PR-NON")),
            ("plus:PropertyReleaseID", Value::List(vec!["PR-1".into()])),
            ("plus:DataMining", text("DMI-UNSPECIFIED")),
            (
                "Iptc4xmpExt:DigitalSourceType",
                text("http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture"),
            ),
            ("Iptc4xmpExt:ModelAge", Value::List(vec!["25".into()])),
            (
                "plus:Licensor",
                Value::StructList(vec![StructValue {
                    fields: vec![("plus:LicensorName".into(), text("Bildbyrån"))],
                }]),
            ),
        ] {
            metadata
                .insert_read(id, value, Origin::XmpEmbedded)
                .unwrap();
        }
        let read = MetadataRead {
            reconciled: Reconciled {
                metadata,
                notices: Vec::new(),
                suggested_date_created: None,
            },
            file_notices: Vec::new(),
            state: FileState {
                kind: FileKind::Jpeg,
                iim_present: false,
                iim_charset: CodedCharset::Absent,
                iim_values: Vec::new(),
                digest: IimDigest::Missing,
                exif_present: ExifPresent::default(),
                xmp_present: XmpPresent::default(),
            },
        };
        let rows = other_values(&read, &properties);
        let labels: Vec<&str> = rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, ["Model Age"]);
    }

    /// A JPEG's read holding `values`, read from embedded XMP (T278's tests).
    fn read_with(
        values: Vec<(&str, rawstride_metadata::value::Value)>,
    ) -> rawstride_metadata::read::MetadataRead {
        use rawstride_metadata::iim::CodedCharset;
        use rawstride_metadata::read::MetadataRead;
        use rawstride_metadata::reconcile::{FileKind, IimDigest, Reconciled};
        use rawstride_metadata::value::{Metadata, Origin};
        use rawstride_metadata::write_plan::{ExifPresent, FileState, XmpPresent};

        let mut metadata = Metadata::new();
        for (id, value) in values {
            metadata
                .insert_read(id, value, Origin::XmpEmbedded)
                .unwrap();
        }
        MetadataRead {
            reconciled: Reconciled {
                metadata,
                notices: Vec::new(),
                suggested_date_created: None,
            },
            file_notices: Vec::new(),
            state: FileState {
                kind: FileKind::Jpeg,
                iim_present: false,
                iim_charset: CodedCharset::Absent,
                iim_values: Vec::new(),
                digest: IimDigest::Missing,
                exif_present: ExifPresent::default(),
                xmp_present: XmpPresent::default(),
            },
        }
    }

    /// The labels of the form's Other Metadata rows for `read` with `layout` (U10b-Q3, T278).
    fn other_labels(
        read: &rawstride_metadata::read::MetadataRead,
        layout: &EditorLayout,
    ) -> Vec<String> {
        other_values(read, &layout.shown_properties())
            .into_iter()
            .map(|row| row.label)
            .collect()
    }

    /// A hidden field's value is shown read-only under Other Metadata; with the default layout it
    /// is not (U10b-Q3, T278).
    #[test]
    fn other_metadata_shows_a_hidden_fields_value() {
        use rawstride_metadata::value::{LangAlt, Value};

        let read = read_with(vec![(
            "dc:title",
            Value::LangAlt(LangAlt::from_entries(vec![(
                "x-default".to_owned(),
                "Hav".to_owned(),
            )])),
        )]);
        let title = property_label("dc:title", Language::En);
        assert!(other_labels(&read, &EditorLayout::default()).is_empty());
        let mut layout = EditorLayout::default();
        layout.set_item_shown(EditorItem::Field(EditorField::Title), false);
        assert_eq!(other_labels(&read, &layout), [title]);
    }

    /// The field of a hidden section (Instructions in a hidden Assignment) is shown read-only
    /// under Other Metadata; with the default layout it is not (U10b-Q3, T278).
    #[test]
    fn other_metadata_shows_a_hidden_sections_field() {
        use rawstride_metadata::value::Value;

        let read = read_with(vec![(
            "photoshop:Instructions",
            Value::Text("Embargo".to_owned()),
        )]);
        let instructions = property_label("photoshop:Instructions", Language::En);
        assert!(other_labels(&read, &EditorLayout::default()).is_empty());
        let mut layout = EditorLayout::default();
        layout.set_section_shown(EditorSection::Assignment, false);
        assert!(
            layout
                .items(EditorSection::Assignment)
                .iter()
                .all(|(_, shown)| *shown)
        );
        assert_eq!(other_labels(&read, &layout), [instructions]);
    }

    /// With Rating and Label hidden, the rating read when the window opened is not an Other
    /// Metadata row (U10b-Q9, T278); the window's own line of the current rating is checked by
    /// hand.
    #[test]
    fn other_metadata_holds_no_rating_row_with_rating_and_label_hidden() {
        use rawstride_metadata::value::Value;

        let read = read_with(vec![
            ("xmp:Rating", Value::Number("3".into())),
            ("xmp:Label", Value::Text("Red".to_owned())),
        ]);
        let mut layout = EditorLayout::default();
        layout.set_section_shown(EditorSection::RatingLabel, false);
        assert!(
            !layout
                .shown_sections()
                .contains(&EditorSection::RatingLabel)
        );
        assert!(other_labels(&read, &layout).is_empty());
    }

    // --- the filter while the metadata window is open (ADR 0017 U10c-Q4, T124) ---

    #[test]
    fn a_rating_in_the_window_refilters_only_when_the_window_moves_or_closes() {
        let previous = Some(WindowLeave::Move { forward: false });
        let next = Some(WindowLeave::Move { forward: true });
        let close = Some(WindowLeave::Close);
        // Rated: a move keeps the neighbour it found in the list as it was; a close refilters
        // as after a key in the contact sheet.
        assert_eq!(
            window_refilter(true, next, Some(7)),
            WindowRefilter::KeepNeighbour(7)
        );
        assert_eq!(
            window_refilter(true, previous, Some(2)),
            WindowRefilter::KeepNeighbour(2)
        );
        assert_eq!(
            window_refilter(true, close, None),
            WindowRefilter::AsAfterKey
        );
        // While the window stays (no move or close, or a move that found nothing): nothing.
        assert_eq!(window_refilter(true, None, None), WindowRefilter::Nothing);
        assert_eq!(window_refilter(true, next, None), WindowRefilter::Nothing);
        // Nothing rated in the window: nothing, whatever the window does.
        for (leave, neighbour) in [
            (None, None),
            (next, Some(7)),
            (previous, Some(2)),
            (close, None),
        ] {
            assert_eq!(
                window_refilter(false, leave, neighbour),
                WindowRefilter::Nothing,
                "{leave:?}"
            );
        }
    }

    #[test]
    fn rating_label_colours_match_the_accepted_palette() {
        for (label, expected) in [
            ("Red", Color32::from_rgb(0xe5, 0x48, 0x4d)),
            ("Yellow", Color32::from_rgb(0xf5, 0xc4, 0x00)),
            ("Green", Color32::from_rgb(0x3f, 0xb9, 0x50)),
            ("Blue", Color32::from_rgb(0x4c, 0x8d, 0xff)),
            ("Purple", Color32::from_rgb(0xa3, 0x71, 0xf7)),
        ] {
            assert_eq!(label_color(label), Some(expected), "{label}");
        }
        assert_eq!(label_color("unknown"), None);
    }

    #[test]
    fn label_text_meets_wcag_aa_on_every_label_colour() {
        for label in ["Red", "Yellow", "Green", "Blue", "Purple"] {
            let ratio = contrast_ratio(LABEL_TEXT, label_color(label).unwrap());
            assert!(ratio >= TEXT_CONTRAST, "{label}: {ratio:.2}");
        }
    }

    // --- The window's icon (ADR 0031 RL-Q11, T226) ---

    #[test]
    fn window_icon_is_the_128_px_png() {
        let icon = super::window_icon().unwrap();
        assert_eq!((icon.width, icon.height), (128, 128));
        assert_eq!(icon.rgba.len(), 128 * 128 * 4);
    }

    // --- "Reload Folder" and the tabs listed again after a move or an undo (ADR 0026 F1, T242) ---

    mod reload_folder {
        use super::super::{
            AnchorStep, EmbeddedCaptureReads, GRID_SPACING, GridView, PlacedTabs, anchor_step,
            capture_answer_changes_file, capture_requests, capture_reread_paths,
            capture_sort_waiting, deliver_capture_reads, disk_change_text, disk_listing_held,
            finish_capture_sort, grid_note, leave_out_waiting, list_into_tab, opened_during_import,
            placed_tabs, preview_must_leave, relist_tab, reload_enabled, reload_tab, resolve_paths,
        };
        use crate::metadata::{CaptureAnswer, CaptureBatchDone};
        use rawstride::{
            CaptureTime, ImportTabs, Relisted, SortFollow, SortKey, SortOrder, Tab, Tabs, ViewMode,
            anchored_offset, folder_changed_text, folder_gone_text, list_folder,
            removed_by_another_program_text,
        };
        use std::collections::{HashMap, HashSet};
        use std::path::{Path, PathBuf};
        use std::time::{Duration, SystemTime};

        const NAME: SortOrder = SortOrder {
            key: SortKey::Name,
            descending: false,
        };
        const MODIFIED: SortOrder = SortOrder {
            key: SortKey::Modified,
            descending: false,
        };
        const CAPTURE: SortOrder = SortOrder {
            key: SortKey::Capture,
            descending: false,
        };

        fn nothing_pending(_: &Path) -> bool {
            false
        }

        /// A new temporary folder `name` (under a folder of its own) holding `files`.
        fn folder(name: &str, files: &[&str]) -> PathBuf {
            let root =
                std::env::temp_dir().join(format!("rawstride-t242-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            for file in files {
                std::fs::write(dir.join(file), b"x").unwrap();
            }
            dir
        }

        fn remove_folder(dir: &Path) {
            if let Some(root) = dir.parent() {
                let _ = std::fs::remove_dir_all(root);
            }
        }

        fn listing(dir: &Path) -> Result<Vec<PathBuf>, String> {
            list_folder(dir).map(|(files, _)| files)
        }

        /// The folder opened in a tab with file `current` current and `order` applied, as
        /// opening it and `follow_sort` leave it.
        fn opened(
            dir: &Path,
            current: usize,
            order: SortOrder,
            modified_of: &dyn Fn(&Path) -> Option<SystemTime>,
        ) -> Tab {
            let mut tabs = Tabs::default();
            tabs.open_in_active(dir.to_path_buf(), listing(dir).unwrap(), current);
            tabs.follow_sort(order, true, &|_| None, modified_of);
            let tab = tabs.active().cloned().unwrap();
            assert_eq!(tab.sorted, Some(order));
            tab
        }

        fn names(tab: &Tab) -> Vec<String> {
            tab.files
                .iter()
                .filter_map(|path| path.file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .collect()
        }

        fn current_name(tab: &Tab) -> String {
            names(tab).get(tab.current).cloned().unwrap_or_default()
        }

        fn marked_names(tab: &Tab) -> Vec<String> {
            let all: Vec<usize> = (0..tab.files.len()).collect();
            let names = names(tab);
            tab.selection
                .marked_in(&all)
                .into_iter()
                .filter_map(|index| names.get(index).cloned())
                .collect()
        }

        /// Modification times by file name, in seconds.
        fn times(seconds: &[(&str, u64)]) -> impl Fn(&Path) -> Option<SystemTime> {
            let times: HashMap<String, SystemTime> = seconds
                .iter()
                .map(|(name, seconds)| {
                    (
                        (*name).to_owned(),
                        SystemTime::UNIX_EPOCH + Duration::from_secs(*seconds),
                    )
                })
                .collect();
            move |path: &Path| {
                path.file_name()
                    .and_then(|name| times.get(name.to_string_lossy().as_ref()).copied())
            }
        }

        #[test]
        fn a_reload_places_a_new_file_by_name_drops_a_removed_one_and_keeps_current_and_marks() {
            let dir = folder("added", &["a.jpg", "c.jpg", "e.jpg"]);
            let mut tab = opened(&dir, 2, NAME, &|_| None);
            tab.selection.all(&[0, 2]);
            std::fs::write(dir.join("b.jpg"), b"x").unwrap();
            std::fs::remove_file(dir.join("c.jpg")).unwrap();

            let text = reload_tab(
                &mut tab,
                listing(&dir),
                &nothing_pending,
                NAME,
                true,
                &|_| None,
                &|_| None,
            );

            assert_eq!(text, Ok(None));
            assert_eq!(names(&tab), ["a.jpg", "b.jpg", "e.jpg"]);
            assert_eq!(current_name(&tab), "e.jpg");
            assert_eq!(marked_names(&tab), ["a.jpg", "e.jpg"]);
            assert_eq!(tab.visible, [0, 1, 2]);
            remove_folder(&dir);
        }

        #[test]
        fn a_reload_whose_current_file_was_removed_makes_the_following_file_current_and_says_so() {
            let dir = folder("current-removed", &["a.jpg", "c.jpg", "e.jpg"]);
            let mut tab = opened(&dir, 1, NAME, &|_| None);
            std::fs::remove_file(dir.join("c.jpg")).unwrap();

            let text = reload_tab(
                &mut tab,
                listing(&dir),
                &nothing_pending,
                NAME,
                true,
                &|_| None,
                &|_| None,
            );

            assert_eq!(
                text,
                Ok(Some(removed_by_another_program_text(&dir.join("c.jpg"))))
            );
            assert_eq!(names(&tab), ["a.jpg", "e.jpg"]);
            assert_eq!(current_name(&tab), "e.jpg");
            remove_folder(&dir);
        }

        #[test]
        fn a_reload_of_a_deleted_folder_keeps_the_tab_and_says_the_folder_is_gone() {
            let dir = folder("gone", &["a.jpg", "b.jpg"]);
            let mut tab = opened(&dir, 1, NAME, &|_| None);
            tab.selection.all(&[0]);
            let before = tab.clone();
            remove_folder(&dir);

            let text = reload_tab(
                &mut tab,
                listing(&dir),
                &nothing_pending,
                NAME,
                true,
                &|_| None,
                &|_| None,
            );

            assert_eq!(text, Err(folder_gone_text(&dir)));
            assert_eq!(tab, before);
        }

        #[test]
        fn a_reload_keeps_a_file_being_written_that_the_listing_lacks() {
            let dir = folder("pending", &["a.jpg", "b.jpg", "c.jpg"]);
            let mut tab = opened(&dir, 1, NAME, &|_| None);
            // The safe write has renamed the original away for a moment.
            std::fs::remove_file(dir.join("b.jpg")).unwrap();
            let written = dir.join("b.jpg");
            let pending = |path: &Path| path == written;

            let text = reload_tab(
                &mut tab,
                listing(&dir),
                &pending,
                NAME,
                true,
                &|_| None,
                &|_| None,
            );

            assert_eq!(text, Ok(None));
            assert_eq!(names(&tab), ["a.jpg", "b.jpg", "c.jpg"]);
            assert_eq!(current_name(&tab), "b.jpg");
            remove_folder(&dir);
        }

        #[test]
        fn reload_is_enabled_for_a_folder_tab_with_or_without_images_and_not_while_busy() {
            let empty_folder = Tab {
                folder: Some(PathBuf::from("D:/x/empty")),
                ..Tab::default()
            };
            let with_images = Tab {
                folder: Some(PathBuf::from("D:/x/shoot")),
                files: vec![PathBuf::from("D:/x/shoot/a.jpg")],
                visible: vec![0],
                ..Tab::default()
            };
            let without_folder = Tab {
                files: vec![PathBuf::from("D:/x/shoot/a.jpg")],
                visible: vec![0],
                ..Tab::default()
            };
            assert!(!reload_enabled(None, false));
            assert!(!reload_enabled(Some(&without_folder), false));
            assert!(!reload_enabled(Some(&with_images), true));
            assert!(!reload_enabled(Some(&empty_folder), true));
            assert!(reload_enabled(Some(&with_images), false));
            assert!(reload_enabled(Some(&empty_folder), false));
        }

        #[test]
        fn the_relist_of_a_picked_tab_sorted_by_modified_places_the_new_file_and_moves_nothing_else()
         {
            let dir = folder("_picked", &["a.jpg", "b.jpg", "c.jpg"]);
            let before = times(&[("a.jpg", 30), ("b.jpg", 10), ("c.jpg", 20)]);
            let mut tab = opened(&dir, 0, MODIFIED, &before);
            assert_eq!(names(&tab), ["b.jpg", "c.jpg", "a.jpg"]);
            let current = current_name(&tab);
            // A move to `_picked` brings d.jpg; a.jpg's time changed since the order was applied,
            // and it still does not move.
            std::fs::write(dir.join("d.jpg"), b"x").unwrap();
            let after = times(&[("a.jpg", 5), ("b.jpg", 10), ("c.jpg", 20), ("d.jpg", 15)]);

            let relisted = relist_tab(
                &mut tab,
                listing(&dir).unwrap(),
                None,
                &nothing_pending,
                MODIFIED,
                false,
                &|_| None,
                &after,
            );

            assert_eq!(relisted.added, 1);
            assert_eq!(relisted.removed, 0);
            assert_eq!(names(&tab), ["b.jpg", "d.jpg", "c.jpg", "a.jpg"]);
            assert_eq!(current_name(&tab), current);
            assert_eq!(tab.sorted, Some(MODIFIED));
            assert!(tab.unplaced.is_empty());
            remove_folder(&dir);
        }

        #[test]
        fn the_relist_of_an_undo_sorted_by_modified_places_the_file_brought_back_and_makes_it_current()
         {
            let dir = folder("undo", &["a.jpg", "c.jpg"]);
            let modified = times(&[("a.jpg", 30), ("b.jpg", 10), ("c.jpg", 20)]);
            let mut tab = opened(&dir, 1, MODIFIED, &modified);
            assert_eq!(names(&tab), ["c.jpg", "a.jpg"]);
            tab.selection.all(&[0]);
            // The undo brings b.jpg back.
            std::fs::write(dir.join("b.jpg"), b"x").unwrap();
            let brought_back = dir.join("b.jpg");

            let relisted = relist_tab(
                &mut tab,
                listing(&dir).unwrap(),
                Some(&brought_back),
                &nothing_pending,
                MODIFIED,
                true,
                &|_| None,
                &modified,
            );

            assert_eq!(relisted.added, 1);
            assert_eq!(names(&tab), ["b.jpg", "c.jpg", "a.jpg"]);
            assert_eq!(current_name(&tab), "b.jpg");
            assert_eq!(marked_names(&tab), ["c.jpg"]);

            // A file brought back that the tab already lists (for example as a pending write):
            // nothing new, nothing gone, and it is still made current.
            let again = dir.join("c.jpg");
            let relisted = relist_tab(
                &mut tab,
                listing(&dir).unwrap(),
                Some(&again),
                &nothing_pending,
                MODIFIED,
                true,
                &|_| None,
                &modified,
            );
            assert!(!relisted.changed());
            assert_eq!(names(&tab), ["b.jpg", "c.jpg", "a.jpg"]);
            assert_eq!(current_name(&tab), "c.jpg");
            remove_folder(&dir);
        }

        #[test]
        fn filter_reads_start_at_current_and_wrap_over_star_label_candidates() {
            let files = ["a", "b", "c", "d"].map(PathBuf::from);
            let mut tab = Tab {
                files: files.to_vec(),
                visible: vec![1, 3],
                current: 3,
                ..Default::default()
            };
            tab.meta_filter.set_search("needle");
            assert_eq!(
                crate::filter_read_order(&tab, true, &|_| None),
                [
                    files[3].clone(),
                    files[0].clone(),
                    files[1].clone(),
                    files[2].clone()
                ]
            );
            tab.filter.stars = rawstride::StarFilter::Stars(3);
            let rating_of = |path: &Path| {
                (path != files[1]).then_some(rawstride_metadata::Rating {
                    stars: Some(3),
                    label: None,
                })
            };
            assert_eq!(
                crate::filter_read_order(&tab, true, &rating_of),
                [files[3].clone(), files[0].clone(), files[2].clone()]
            );
            tab.current = 2;
            assert_eq!(
                crate::filter_read_order(&tab, true, &rating_of),
                [files[2].clone(), files[3].clone(), files[0].clone()]
            );
            assert!(crate::filter_read_order(&tab, false, &rating_of).is_empty());
        }

        #[test]
        fn folder_reads_take_star_candidates_from_current_then_the_remaining_tab_paths() {
            let files = [
                "relative/a.jpg",
                "relative/b.jpg",
                "c.jpg",
                "relative/d.jpg",
                "e.jpg",
            ]
            .map(PathBuf::from);
            let mut tab = Tab {
                files: files.to_vec(),
                visible: vec![3],
                current: 3,
                ..Default::default()
            };
            tab.filter.stars = rawstride::StarFilter::Stars(3);
            let rating_of = |path: &Path| {
                (path != files[1] && path != files[4]).then_some(rawstride_metadata::Rating {
                    stars: Some(3),
                    label: None,
                })
            };
            assert_eq!(
                crate::folder_read_order(&tab, true, &rating_of),
                [&files[3], &files[0], &files[2], &files[1], &files[4]].map(PathBuf::from)
            );
        }

        #[test]
        fn select_all_with_nothing_visible_keeps_marks() {
            let mut tab = Tab {
                files: vec!["a.jpg".into(), "b.jpg".into()],
                ..Default::default()
            };
            tab.selection.all(&[0, 1]);
            let kept = tab.selection.clone();
            crate::select_all(Some(&mut tab));
            assert_eq!(tab.selection, kept);
            tab.visible = vec![1];
            crate::select_all(Some(&mut tab));
            assert_eq!(tab.selection.count(), 1);
            assert!(tab.selection.is_marked(1));
        }

        #[test]
        fn search_waits_for_unread_star_label_candidates_only() {
            let files = ["a.jpg", "b.jpg", "c.jpg"].map(PathBuf::from);
            let mut tab = Tab {
                files: files.to_vec(),
                ..Default::default()
            };
            tab.filter.stars = rawstride::StarFilter::Stars(3);
            let rating_of = |path: &Path| {
                (path != files[2]).then_some(rawstride_metadata::Rating {
                    stars: Some(3),
                    label: None,
                })
            };
            assert!(!crate::search_waiting(&tab, true, &rating_of));
            tab.meta_filter.set_search("needle");
            assert!(crate::search_waiting(&tab, true, &rating_of));
            assert!(!crate::search_waiting(&tab, false, &rating_of));
            tab.filter_values.mark_in_flight(&files[..1]);
            tab.filter_values
                .record_iptc(&files[0], Ok(&rawstride_metadata::FilterValues::default()));
            assert!(crate::search_waiting(&tab, true, &rating_of));
            tab.filter_values.mark_unreadable(&files[1..2]);
            assert!(!crate::search_waiting(&tab, true, &rating_of));
        }

        #[test]
        fn changed_working_directory_releases_relative_paths_for_retry() {
            let files = vec![PathBuf::from("album/a.jpg")];
            let mut tabs = Tabs::default();
            tabs.open_in_active("album".into(), files.clone(), 0);
            tabs.active_mut()
                .unwrap()
                .filter_values
                .mark_in_flight(&files);
            crate::apply_filter_answer(
                &mut tabs,
                Some(Path::new("C:/new")),
                &Path::new("C:/old").join(&files[0]),
                Ok(&rawstride_metadata::FilterValues::default()),
                false,
            );
            tabs.end_filter_read(&files);
            let values = &tabs.active().unwrap().filter_values;
            assert_eq!(
                values.counts(rawstride::meta_filter::Group::Iptc, &files),
                (0, 1, 0)
            );
            assert_eq!(values.iptc_chunk(&files, &|_| false), files);
        }

        #[test]
        fn pending_write_discards_filter_answer_and_allows_a_fresh_read() {
            let files = vec![PathBuf::from("a.jpg")];
            let mut tabs = Tabs::default();
            tabs.open_in_active("folder".into(), files.clone(), 0);
            tabs.active_mut()
                .unwrap()
                .filter_values
                .mark_in_flight(&files);
            crate::apply_filter_answer(
                &mut tabs,
                None,
                &files[0],
                Ok(&rawstride_metadata::FilterValues::default()),
                true,
            );
            let values = &tabs.active().unwrap().filter_values;
            assert_eq!(
                values.counts(rawstride::meta_filter::Group::Iptc, &files),
                (0, 1, 0)
            );
            assert!(values.iptc_chunk(&files, &|_| true).is_empty());
            assert_eq!(values.iptc_chunk(&files, &|_| false), files);
        }

        #[test]
        fn capture_requests_ask_only_for_the_waiting_files_once_the_tab_is_in_the_order() {
            let path = |name: &str| PathBuf::from(format!("D:/x/{name}"));
            let mut tab = Tab {
                folder: Some(PathBuf::from("D:/x")),
                files: vec![path("a.jpg"), path("b.jpg"), path("c.jpg")],
                visible: vec![0, 1, 2],
                sorted: Some(CAPTURE),
                unplaced: vec![path("c.jpg")],
                ..Tab::default()
            };
            tab.capture.insert(path("a.jpg"), None);
            tab.capture.insert_xmp(path("a.jpg"), None);
            let none = HashSet::new();
            assert_eq!(capture_requests(&tab, CAPTURE, &none), [path("c.jpg")]);
            let in_flight: HashSet<PathBuf> = [path("c.jpg")].into_iter().collect();
            assert!(capture_requests(&tab, CAPTURE, &in_flight).is_empty());

            // Not in the order yet: every file not read or asked for, from the current one on.
            tab.sorted = None;
            tab.unplaced.clear();
            assert_eq!(
                capture_requests(&tab, CAPTURE, &none),
                [path("b.jpg"), path("c.jpg")]
            );
            assert_eq!(capture_requests(&tab, CAPTURE, &in_flight), [path("b.jpg")]);
        }

        #[test]
        fn capture_requests_skip_embedded_reads_while_xmp_is_pending() {
            let path = PathBuf::from("a.jpg");
            let mut tab = Tab {
                files: vec![path.clone()],
                visible: vec![0],
                ..Tab::default()
            };
            let in_flight = HashSet::new();
            assert_eq!(
                capture_requests(&tab, CAPTURE, &in_flight),
                std::slice::from_ref(&path)
            );
            tab.capture.insert(path.clone(), None);
            assert!(!tab.capture.is_read(&path));
            assert!(capture_requests(&tab, CAPTURE, &in_flight).is_empty());

            tab.sorted = Some(CAPTURE);
            tab.unplaced.push(path);
            assert!(capture_requests(&tab, CAPTURE, &in_flight).is_empty());
        }

        #[test]
        fn capture_sort_waits_for_unplaced_files_once_the_tab_is_sorted() {
            let path = PathBuf::from("a.jpg");
            let mut tab = Tab {
                files: vec![path.clone()],
                sorted: Some(CAPTURE),
                ..Tab::default()
            };
            assert!(!capture_sort_waiting(&tab, CAPTURE));
            tab.unplaced.push(path.clone());
            assert!(capture_sort_waiting(&tab, CAPTURE));
            tab.capture.insert(path.clone(), None);
            assert!(capture_sort_waiting(&tab, CAPTURE));
            tab.capture.insert_xmp(path.clone(), None);
            assert!(!capture_sort_waiting(&tab, CAPTURE));

            tab.sorted = None;
            tab.unplaced.clear();
            tab.files.push(PathBuf::from("b.jpg"));
            assert!(capture_sort_waiting(&tab, CAPTURE));
            assert!(!capture_sort_waiting(&tab, NAME));
        }

        #[test]
        fn capture_answers_reread_written_embedded_files_and_all_uncertain_files() {
            let cwd = std::env::temp_dir();
            let jpg = PathBuf::from("a.jpg");
            let raw = PathBuf::from("b.arw");
            let tab = Tab {
                files: vec![jpg.clone(), raw.clone()],
                ..Tab::default()
            };
            let paths = |new: Option<&str>, file| CaptureAnswer {
                path: cwd.join(file),
                new: new.map(str::to_owned),
            };
            let tabs = &[tab];
            let time = Some("2026:12:01 10:00:00");
            let written = [paths(time, &jpg), paths(time, &raw)];
            assert_eq!(
                capture_reread_paths(tabs, Some(&cwd), &written),
                HashSet::from([jpg.clone()])
            );
            assert!(capture_reread_paths(tabs, None, &written).is_empty());
            let uncertain = [paths(None, &jpg), paths(None, &raw)];
            assert_eq!(
                capture_reread_paths(tabs, Some(&cwd), &uncertain),
                HashSet::from([jpg, raw])
            );
        }

        #[test]
        fn a_capture_answer_changes_the_file_unless_a_raw_was_written() {
            let answer = |file: &str, new: Option<&str>| CaptureAnswer {
                path: std::env::temp_dir().join(file),
                new: new.map(str::to_owned),
            };
            let time = Some("2026:12:01 10:00:00");
            for file in ["a.jpg", "a.JPEG", "a.tif", "a.TIFF", "a.dng", "a.DNG"] {
                assert!(capture_answer_changes_file(&answer(file, time)), "{file}");
                assert!(capture_answer_changes_file(&answer(file, None)), "{file}");
            }
            for file in ["a.arw", "a.ARW", "a.nef", "a.CR2", "a.rw2"] {
                assert!(!capture_answer_changes_file(&answer(file, time)), "{file}");
                assert!(capture_answer_changes_file(&answer(file, None)), "{file}");
            }
        }

        #[test]
        fn capture_answers_match_relative_and_absolute_paths_in_different_tabs() {
            let cwd = std::env::temp_dir();
            let relative = PathBuf::from("shoot/a.jpg");
            let absolute = cwd.join(&relative);
            let mut tabs = Tabs::default();
            tabs.open_in_active(cwd.clone(), vec![relative.clone()], 0);
            tabs.open_new(cwd.join("shoot"), vec![absolute.clone()], 0);
            let answers = [CaptureAnswer {
                path: absolute.clone(),
                new: Some("2026:12:01 10:00:00".into()),
            }];
            assert_eq!(
                capture_reread_paths(tabs.tabs(), Some(&cwd), &answers),
                HashSet::from([relative, absolute])
            );
        }

        #[test]
        fn capture_reread_discards_every_older_answer_and_records_the_latest() {
            let path = PathBuf::from("a.jpg");
            let mut reads = EmbeddedCaptureReads::default();
            let mut tabs = Tabs::default();
            tabs.open_in_active(std::env::temp_dir(), vec![path.clone()], 0);
            assert!(reads.requested(path.clone(), false, true).is_none());
            assert!(reads.requested(path.clone(), true, true).is_none());
            assert_eq!(reads.discard.get(&path), Some(&1));
            assert!(reads.requested(path.clone(), true, true).is_none());
            assert_eq!(reads.discard.get(&path), Some(&2));

            for time in ["2026:12:01 10:00:00", "2026:12:01 11:00:00"] {
                if reads.accept(&path) {
                    tabs.record_capture(&path, CaptureTime::parse(time), None);
                }
                assert!(!tabs.active().unwrap().capture.embedded_read(&path));
                assert!(reads.capture_in_flight.contains(&path));
                assert!(reads.rereads_in_flight(false));
            }
            let time = CaptureTime::parse("2026:12:01 12:00:00").unwrap();
            assert!(reads.accept(&path));
            tabs.record_capture(&path, Some(time.clone()), None);
            assert_eq!(tabs.active().unwrap().capture.get(&path), Some(&time));
            assert!(!reads.capture_in_flight.contains(&path));
            assert!(!reads.rereads_in_flight(false));
        }

        #[test]
        fn capture_batch_resorts_once_after_both_rereads_and_keeps_the_current_image() {
            let first = PathBuf::from("a.jpg");
            let second = PathBuf::from("b.jpg");
            let files = vec![first.clone(), second.clone()];
            for order in [CAPTURE, NAME] {
                let mut tabs = Tabs::default();
                let cwd = std::env::temp_dir();
                tabs.open_in_active(cwd.clone(), files.clone(), 0);
                tabs.open_behind(cwd.join("other"), files.clone());
                for (file, time) in [
                    (&first, "2026:12:01 10:00:00"),
                    (&second, "2026:12:01 11:00:00"),
                ] {
                    tabs.record_capture(file, CaptureTime::parse(time), None);
                }
                tabs.record_xmp_captures(
                    None,
                    files.iter().cloned().map(|path| (path, None)).collect(),
                );
                tabs.follow_sort(order, true, &|_| None, &|_| None);
                let mut kept = None;
                let mut sort_due = false;
                let mut reads = EmbeddedCaptureReads::default();
                finish_capture_sort(&mut tabs, order, &mut kept, &mut sort_due, None, false);
                assert_eq!(tabs.active().unwrap().sorted, Some(order));
                assert!(kept.is_none());

                let done = CaptureBatchDone {
                    total: 1,
                    outcomes: Vec::new(),
                };
                finish_capture_sort(
                    &mut tabs,
                    order,
                    &mut kept,
                    &mut sort_due,
                    Some(done),
                    reads.rereads_in_flight(true),
                );
                assert!(sort_due);
                assert_eq!(kept.as_ref().unwrap().total, 1);
                assert_eq!(tabs.active().unwrap().sorted, Some(order));

                assert!(reads.requested(first.clone(), true, true).is_none());
                finish_capture_sort(
                    &mut tabs,
                    order,
                    &mut kept,
                    &mut sort_due,
                    None,
                    reads.rereads_in_flight(false),
                );
                assert!(sort_due);
                assert_eq!(tabs.active().unwrap().sorted, Some(order));

                assert!(reads.accept(&first));
                tabs.record_capture(&first, CaptureTime::parse("2026:12:01 12:00:00"), None);
                finish_capture_sort(
                    &mut tabs,
                    order,
                    &mut kept,
                    &mut sort_due,
                    None,
                    reads.rereads_in_flight(false),
                );
                assert!(!sort_due);
                let active_change = tabs.follow_sort(order, true, &|_| None, &|_| None);
                if order == CAPTURE {
                    assert_eq!(active_change, SortFollow::Reordered { moved: true });
                    for tab in tabs.tabs() {
                        assert_eq!(tab.files, [second.clone(), first.clone()]);
                    }
                } else {
                    assert_eq!(active_change, SortFollow::Sorted);
                    assert_eq!(tabs.active().unwrap().files, files);
                }
                let tab = tabs.active().unwrap();
                assert_eq!(tab.files[tab.current], first);
                assert_eq!(kept.as_ref().unwrap().total, 1);
                finish_capture_sort(&mut tabs, order, &mut kept, &mut sort_due, None, false);
                assert_eq!(tabs.active().unwrap().sorted, Some(order));
            }
        }

        #[test]
        fn capture_batch_resorts_the_inactive_tab_and_keeps_its_current_image() {
            use crate::metadata::{
                MetadataCache,
                tests::{FakeSubmit, capture_change, capture_written_report, queue_capture_answer},
            };
            use rawstride_metadata::WorkerEvent;

            let folder = std::env::temp_dir().join("rawstride-capture-shoot");
            let first = folder.join("a.jpg");
            let second = folder.join("b.jpg");
            let files = vec![first.clone(), second.clone()];
            let mut tabs = Tabs::default();
            tabs.open_in_active(folder, files.clone(), 0);
            let change = capture_change();
            tabs.record_capture(&first, CaptureTime::parse(&change.expected), None);
            tabs.record_capture(&second, CaptureTime::parse("2026:11:29 10:30:00"), None);
            tabs.record_xmp_captures(None, vec![(first.clone(), None), (second.clone(), None)]);
            tabs.follow_sort(CAPTURE, true, &|_| None, &|_| None);
            let tab = tabs.active().unwrap();
            assert_eq!(tab.sorted, Some(CAPTURE));
            assert_eq!(tab.files, files);
            assert_eq!(tab.files[tab.current], first);

            let mut metadata = MetadataCache::default();
            let mut worker = FakeSubmit::new([Ok(41), Ok(42)]);
            metadata.begin_load(files, &mut worker).unwrap();
            worker.events.push_back(WorkerEvent::RatingsRead {
                id: 41,
                result: Ok(HashMap::new()),
                orientations: HashMap::new(),
                capture_times: HashMap::new(),
                preserved_names: HashMap::new(),
            });
            assert!(metadata.poll(&mut worker).is_empty());
            let _ = deliver_capture_reads(&mut tabs, &mut metadata);
            assert!(metadata.start_capture_batch(vec![(first.clone(), change)], &mut worker));

            let other = std::env::temp_dir().join("rawstride-capture-other");
            let other_files = vec![other.join("c.jpg")];
            tabs.open_new(other.clone(), other_files.clone(), 0);
            metadata.begin_load(other_files, &mut worker).unwrap();
            assert!(!metadata.has_image(&first));
            queue_capture_answer(&mut worker, 0, Ok(capture_written_report()));
            assert!(metadata.poll(&mut worker).is_empty());
            assert_eq!(deliver_capture_reads(&mut tabs, &mut metadata), Some(false));
            assert_eq!(deliver_capture_reads(&mut tabs, &mut metadata), None);
            let shifted = CaptureTime::parse("2026:11:29 11:00:00+01:00").unwrap();
            assert_eq!(tabs.tabs()[0].capture.get(&first), Some(&shifted));

            let paths = capture_reread_paths(tabs.tabs(), None, &metadata.take_capture_answers());
            assert_eq!(paths, HashSet::from([first.clone()]));
            let mut reads = EmbeddedCaptureReads::default();
            for path in paths {
                assert!(reads.requested(path, true, true).is_none());
            }
            let mut kept = None;
            let mut sort_due = false;
            finish_capture_sort(
                &mut tabs,
                CAPTURE,
                &mut kept,
                &mut sort_due,
                metadata.take_capture_batch_done(),
                reads.rereads_in_flight(metadata.capture_rereads_pending()),
            );
            assert!(sort_due);
            assert_eq!(kept.as_ref().unwrap().total, 1);
            assert_eq!(tabs.tabs()[0].files, [first.clone(), second.clone()]);

            assert!(reads.accept(&first));
            tabs.record_capture(&first, CaptureTime::parse("2026:11:29 11:00:00"), None);
            finish_capture_sort(
                &mut tabs,
                CAPTURE,
                &mut kept,
                &mut sort_due,
                None,
                reads.rereads_in_flight(metadata.capture_rereads_pending()),
            );
            assert!(!sort_due);
            tabs.follow_sort(CAPTURE, true, &|_| None, &|_| None);

            assert_eq!(tabs.active().unwrap().folder.as_ref(), Some(&other));
            let tab = &tabs.tabs()[0];
            assert_eq!(tab.sorted, Some(CAPTURE));
            assert_eq!(tab.files, [second, first.clone()]);
            assert_eq!(tab.files[tab.current], first);
        }

        #[test]
        fn stopped_capture_reader_clears_the_reread_and_records_no_time() {
            let path = PathBuf::from("a.jpg");
            let mut reads = EmbeddedCaptureReads::default();
            let mut tabs = Tabs::default();
            tabs.open_in_active(std::env::temp_dir(), vec![path.clone()], 0);
            tabs.record_capture(&path, CaptureTime::parse("2026:12:01 10:00:00"), None);
            assert!(reads.requested(path.clone(), false, true).is_none());
            assert!(reads.requested(path.clone(), true, true).is_none());
            let missing = reads.requested(path.clone(), true, false).unwrap();
            assert_eq!(missing.path, path);
            tabs.record_capture(&missing.path, missing.time, missing.exif.as_ref());
            assert!(!reads.capture_in_flight.contains(&path));
            assert!(!reads.discard.contains_key(&path));
            assert!(!reads.rereads_in_flight(false));
            assert!(!reads.accept(&path));
            let kept = &tabs.active().unwrap().capture;
            assert!(kept.embedded_read(&path));
            assert_eq!(kept.get(&path), None);
        }

        #[test]
        fn undo_reuses_the_kept_xmp_time_for_a_restored_files_exif_group() {
            use crate::metadata::{MetadataCache, tests::FakeSubmit};
            use rawstride::filter_values::ExifSummary;
            use rawstride::meta_filter::{Field, Group, Value};
            use rawstride_metadata::WorkerEvent;

            let folder = std::env::temp_dir();
            let path = folder.join("restored.jpg");
            let files = vec![path.clone()];
            let mut tabs = Tabs::default();
            tabs.open_in_active(folder, files.clone(), 0);
            let exif = ExifSummary {
                date_time_original: Some("1970:01:01 00:00:00".into()),
                ..Default::default()
            };
            let mut metadata = MetadataCache::default();
            let mut worker = FakeSubmit::new([Ok(41)]);
            metadata.begin_load(files.clone(), &mut worker).unwrap();
            worker.events.push_back(WorkerEvent::RatingsRead {
                id: 41,
                result: Ok(HashMap::new()),
                orientations: HashMap::new(),
                capture_times: HashMap::from([(path.clone(), "1970:01:02 00:00:00".into())]),
                preserved_names: HashMap::new(),
            });
            assert!(metadata.poll(&mut worker).is_empty());
            tabs.record_capture(&path, None, Some(&exif));
            let _ = deliver_capture_reads(&mut tabs, &mut metadata);
            let tab = tabs.active_mut().unwrap();
            assert!(
                tab.filter_values
                    .values(&path)
                    .unwrap()
                    .is_read(Group::Exif)
            );
            assert!(tab.replace_files(Vec::new(), None, true, &|_| None));
            assert!(tab.filter_values.values(&path).is_none());
            assert!(tab.replace_files(files.clone(), Some(&path), true, &|_| None));

            tabs.record_capture(&path, None, Some(&exif));
            let tab = tabs.active().unwrap();
            assert!(
                !tab.filter_values
                    .values(&path)
                    .unwrap()
                    .is_read(Group::Exif)
            );
            let resolved = resolve_paths(&tab.files).unwrap();
            assert!(
                metadata
                    .add_files(resolved, &mut worker)
                    .unwrap()
                    .is_empty()
            );
            let _ = deliver_capture_reads(&mut tabs, &mut metadata);

            let image = tabs.active().unwrap().filter_values.values(&path).unwrap();
            assert!(image.is_read(Group::Exif));
            assert_eq!(image.value(Field::CaptureDate), Some(&Value::Date(86_400)));
            assert_eq!(worker.read_attempts, [files]);
        }

        #[test]
        fn the_preview_leaves_with_nothing_visible_once_the_ratings_are_ready() {
            let path = |name: &str| PathBuf::from(format!("D:/x/{name}"));
            let preview = |files: Vec<PathBuf>, visible: Vec<usize>| Tab {
                folder: Some(PathBuf::from("D:/x")),
                files,
                visible,
                mode: ViewMode::Loupe,
                ..Tab::default()
            };
            // Every image removed: the tab has no files.
            let emptied = preview(Vec::new(), Vec::new());
            assert!(preview_must_leave(Some(&emptied), true, false));
            // A filter no file matches: files, nothing visible; it waits while the ratings are
            // read.
            let unmatched = preview(vec![path("a.jpg"), path("b.jpg")], Vec::new());
            assert!(!preview_must_leave(Some(&unmatched), false, false));
            assert!(preview_must_leave(Some(&unmatched), true, false));
            // Something shown, the contact sheet, or no tab: it stays.
            let shown = preview(vec![path("a.jpg")], vec![0]);
            assert!(!preview_must_leave(Some(&shown), true, false));
            let sheet = Tab {
                mode: ViewMode::Grid,
                ..unmatched.clone()
            };
            assert!(!preview_must_leave(Some(&sheet), true, false));
            assert!(!preview_must_leave(None, true, false));
        }

        #[test]
        fn the_empty_preview_leaves_only_after_the_search_finishes() {
            let tab = Tab {
                files: vec!["a.jpg".into()],
                mode: ViewMode::Loupe,
                ..Default::default()
            };
            assert!(!preview_must_leave(Some(&tab), true, true));
            assert!(preview_must_leave(Some(&tab), true, false));
        }

        #[test]
        fn the_anchor_keeps_the_top_image_or_the_next_one_and_waits_while_nothing_is_shown() {
            let cell_size = 100;
            let stride = cell_size as f32 + GRID_SPACING;
            let columns = 4;
            let path = |name: String| PathBuf::from(format!("D:/x/{name}.jpg"));
            let tab_of = |names: Vec<String>| Tab {
                folder: Some(PathBuf::from("D:/x")),
                visible: (0..names.len()).collect(),
                files: names.into_iter().map(path).collect(),
                ..Tab::default()
            };
            let old: Vec<String> = (0..20).map(|i| format!("f{i:02}")).collect();
            let offset = 2.0 * stride + 5.0;
            let anchor = grid_note(
                &tab_of(old.clone()),
                0,
                GridView {
                    offset,
                    height: 2.0 * stride,
                    columns,
                    cell_size,
                },
            );
            assert_eq!(anchor.top, 8);
            assert_eq!(anchor.from_top.first(), Some(&path("f08".to_owned())));

            // Four files added above the top image: one row lower.
            let mut added: Vec<String> = (0..4).map(|i| format!("a{i}")).collect();
            added.extend(old.iter().cloned());
            assert_eq!(
                anchor_step(&anchor, &tab_of(added), true, stride, columns),
                AnchorStep::Set(anchored_offset(offset, stride, columns, 8, 12))
            );
            assert_eq!(
                anchored_offset(offset, stride, columns, 8, 12),
                offset + stride
            );

            // The top image and the first row gone: the next file, f09, now at 4, decides.
            let gone: Vec<String> = old
                .iter()
                .enumerate()
                .filter(|(index, _)| *index >= 4 && *index != 8)
                .map(|(_, name)| name.clone())
                .collect();
            assert_eq!(
                anchor_step(&anchor, &tab_of(gone), true, stride, columns),
                AnchorStep::Set(anchored_offset(offset, stride, columns, 8, 4))
            );

            // Nothing shown (an active filter while the ratings are read): no offset yet; once
            // the ratings are ready with none of its files shown, it is dropped.
            let mut hidden = tab_of(old.clone());
            hidden.visible.clear();
            assert_eq!(
                anchor_step(&anchor, &hidden, false, stride, columns),
                AnchorStep::Wait
            );
            assert_eq!(
                anchor_step(&anchor, &hidden, true, stride, columns),
                AnchorStep::Drop
            );
            let others = tab_of((0..4).map(|i| format!("o{i}")).collect());
            assert_eq!(
                anchor_step(&anchor, &others, false, stride, columns),
                AnchorStep::Drop
            );
        }

        // --- The tabs follow their folders on disk (ADR 0026 F3, T251) ---

        #[test]
        fn a_disk_listing_is_held_while_rawstride_moves_deletes_shows_a_dialog_or_imports_into_it()
        {
            let folder = Path::new("D:/Photos/2026/shoot");
            // nothing running
            assert!(!disk_listing_held(false, false, false, None, folder));
            // moves or an undo, a delete, a dialog
            assert!(disk_listing_held(true, false, false, None, folder));
            assert!(disk_listing_held(false, true, false, None, folder));
            assert!(disk_listing_held(false, false, true, None, folder));
            // inside or equal to the import's destination
            let destination = Path::new("D:/Photos/2026");
            assert!(disk_listing_held(
                false,
                false,
                false,
                Some(destination),
                folder
            ));
            assert!(disk_listing_held(false, false, false, Some(folder), folder));
            // outside it: a sibling with a longer name
            assert!(!disk_listing_held(
                false,
                false,
                false,
                Some(folder),
                Path::new("D:/Photos/2026/shoot-2")
            ));
            // no import
            assert!(!disk_listing_held(false, false, false, None, destination));
            assert!(!disk_listing_held(
                false,
                false,
                false,
                Some(Path::new("D:/Photos/2026/shoot-2")),
                folder
            ));
        }

        // --- The destination tabs fill while importing (ADR 0026 §3.4, T260) ---

        #[test]
        fn a_placed_group_fills_its_folders_tabs_or_opens_one_at_its_first_group() {
            // tabs of the folder exist: filled, whatever else holds
            for first_in_folder in [false, true] {
                for make_active in [false, true] {
                    assert_eq!(
                        placed_tabs(true, first_in_folder, make_active),
                        PlacedTabs::Fill
                    );
                }
            }
            // no tab, the folder's first group: a folder made active opens active, another one
            // behind
            assert_eq!(placed_tabs(false, true, true), PlacedTabs::OpenActive);
            assert_eq!(placed_tabs(false, true, false), PlacedTabs::OpenBehind);
            // no tab, images placed before: the user closed it, not opened again
            assert_eq!(placed_tabs(false, false, false), PlacedTabs::Closed);
            assert_eq!(placed_tabs(false, false, true), PlacedTabs::Closed);
        }

        fn import_of(planned: &[&str], placed: &[&str]) -> ImportTabs {
            let mut import = ImportTabs::new(planned.iter().map(PathBuf::from).collect());
            import.place(&placed.iter().map(PathBuf::from).collect::<Vec<_>>());
            import
        }

        fn paths(names: &[&str]) -> Vec<PathBuf> {
            names.iter().map(PathBuf::from).collect()
        }

        #[test]
        fn a_listing_leaves_out_the_images_an_import_has_not_shown_and_is_kept_without_one() {
            let listing = paths(&["D:/Shoot/old.nef", "D:/Shoot/a.nef", "D:/Shoot/b.nef"]);
            assert_eq!(leave_out_waiting(None, listing.clone()), listing);
            let import = import_of(&["D:/Shoot/a.nef", "D:/Shoot/b.nef"], &["D:/Shoot/a.nef"]);
            assert_eq!(
                leave_out_waiting(Some(&import), listing),
                paths(&["D:/Shoot/old.nef", "D:/Shoot/a.nef"])
            );
        }

        #[test]
        fn a_file_opened_during_an_import_keeps_its_position_in_the_filtered_listing() {
            let listing = paths(&[
                "D:/Shoot/a.nef",
                "D:/Shoot/b.nef",
                "D:/Shoot/c.nef",
                "D:/Shoot/d.nef",
            ]);
            // no import: unchanged
            assert_eq!(
                opened_during_import(None, listing.clone(), 2, true),
                (listing.clone(), 2)
            );
            let import = import_of(&["D:/Shoot/b.nef", "D:/Shoot/c.nef"], &["D:/Shoot/c.nef"]);
            let kept = paths(&["D:/Shoot/a.nef", "D:/Shoot/c.nef", "D:/Shoot/d.nef"]);
            // the opened file found again by its path
            assert_eq!(
                opened_during_import(Some(&import), listing.clone(), 2, true),
                (kept.clone(), 1)
            );
            assert_eq!(
                opened_during_import(Some(&import), listing.clone(), 3, true),
                (kept.clone(), 2)
            );
            // the opened file left out: the first file
            assert_eq!(
                opened_during_import(Some(&import), listing.clone(), 1, true),
                (kept.clone(), 0)
            );
            // a folder opened: the position kept within the files
            assert_eq!(
                opened_during_import(Some(&import), listing.clone(), 0, false),
                (kept.clone(), 0)
            );
            assert_eq!(
                opened_during_import(Some(&import), listing, 3, false),
                (kept, 2)
            );
            // everything left out: an empty listing at 0
            let all = import_of(&["D:/Shoot/a.nef"], &[]);
            assert_eq!(
                opened_during_import(Some(&all), paths(&["D:/Shoot/a.nef"]), 0, true),
                (Vec::new(), 0)
            );
        }

        #[test]
        fn the_disk_change_text_names_a_removed_current_image_else_counts_new_and_removed() {
            let current = PathBuf::from("D:/x/shoot/c.jpg");
            let current_gone = Relisted {
                added: 2,
                removed: 1,
                current_removed: Some(current.clone()),
                new: vec![PathBuf::from("D:/x/shoot/n1.jpg")],
                gone: vec![current.clone()],
            };
            assert_eq!(
                disk_change_text(&current_gone),
                Some(removed_by_another_program_text(&current))
            );
            let others = Relisted {
                added: 3,
                removed: 2,
                current_removed: None,
                ..Relisted::default()
            };
            assert_eq!(disk_change_text(&others), folder_changed_text(3, 2));
            assert!(disk_change_text(&others).is_some());
            assert_eq!(disk_change_text(&Relisted::default()), None);
        }

        #[test]
        fn a_failed_disk_listing_keeps_the_tab_and_says_the_folder_is_gone() {
            let dir = folder("disk-gone", &["a.jpg", "b.jpg"]);
            let mut tab = opened(&dir, 1, NAME, &|_| None);
            let before = tab.clone();
            remove_folder(&dir);

            let relisted = list_into_tab(
                &mut tab,
                listing(&dir),
                &nothing_pending,
                NAME,
                true,
                &|_| None,
                &|_| None,
            );

            assert_eq!(relisted, Err(folder_gone_text(&dir)));
            assert_eq!(tab, before);
        }

        #[test]
        fn a_disk_listing_reports_the_new_and_the_gone_files_and_nothing_when_unchanged() {
            let dir = folder("disk-changed", &["a.jpg", "c.jpg", "e.jpg"]);
            let mut tab = opened(&dir, 0, NAME, &|_| None);
            std::fs::write(dir.join("d.jpg"), b"x").unwrap();
            std::fs::remove_file(dir.join("c.jpg")).unwrap();

            let relisted = list_into_tab(
                &mut tab,
                listing(&dir),
                &nothing_pending,
                NAME,
                true,
                &|_| None,
                &|_| None,
            )
            .unwrap();

            assert_eq!(relisted.added, 1);
            assert_eq!(relisted.removed, 1);
            assert_eq!(relisted.current_removed, None);
            assert_eq!(relisted.new, [dir.join("d.jpg")]);
            assert_eq!(relisted.gone, [dir.join("c.jpg")]);
            assert_eq!(names(&tab), ["a.jpg", "d.jpg", "e.jpg"]);

            // the same files again: nothing changes
            let before = tab.clone();
            let again = list_into_tab(
                &mut tab,
                listing(&dir),
                &nothing_pending,
                NAME,
                true,
                &|_| None,
                &|_| None,
            )
            .unwrap();
            assert!(!again.changed());
            assert_eq!(again, Relisted::default());
            assert_eq!(tab, before);
            remove_folder(&dir);
        }

        #[test]
        fn a_disk_listing_counts_a_file_being_written_as_listed() {
            let dir = folder("disk-pending", &["a.jpg", "b.jpg", "c.jpg"]);
            let mut tab = opened(&dir, 0, NAME, &|_| None);
            // The safe write has renamed the original away for a moment.
            std::fs::remove_file(dir.join("b.jpg")).unwrap();
            let written = dir.join("b.jpg");
            let pending = |path: &Path| path == written;

            let relisted = list_into_tab(
                &mut tab,
                listing(&dir),
                &pending,
                NAME,
                true,
                &|_| None,
                &|_| None,
            )
            .unwrap();

            assert!(!relisted.changed());
            assert_eq!(names(&tab), ["a.jpg", "b.jpg", "c.jpg"]);
            remove_folder(&dir);
        }
    }
}
