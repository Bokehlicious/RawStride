//! RawStride (ADR 0012; the egui program of ADR 0009–0011): the parts of the program that are plain
//! Rust and tested without a window (GR11): command-line options, the folder listing and the key
//! map; the texts the user sees are made in the text modules (`loupe_text.rs`, `shell_text.rs`,
//! `import_text.rs`, `rating_text.rs`, `editor.rs`, …; T116). `main.rs` wires them to eframe,
//! `rawstride-viewcore` and `rawstride-render`.

mod browse;
mod capture_shift;
mod capture_time_text;

mod position_text;

mod capture_window;
mod catalog_follow;
mod catalog_index;
mod catalog_locate;
mod catalog_query;
mod catalog_scan;
mod catalog_shell;
mod catalog_tab;
mod catalog_text;
mod catalog_thumbs;
mod catalog_volume_move;
mod catalog_volumes;
pub mod clipping;
mod collection_numbers;
pub mod collection_window;
mod compare;
pub mod computer_zone;
mod deletes;
mod deletes_text;
mod editor;
mod editor_files;
mod editor_layout;
mod editor_profile;
mod external;
mod external_text;
mod field_values;
mod filter;
pub mod filter_text;
pub mod filter_values;
pub mod filter_window;
pub mod focus;
mod folder_change;
mod folder_change_text;
mod folder_choice;
mod folder_choice_text;
mod folder_delete_text;
mod folder_drag;
mod folder_drag_text;
mod grid;
mod histogram;
mod http;
pub mod icons;
mod import;
mod import_dialog;
mod import_tabs;
mod import_text;
mod import_worker;
mod info_panel;
mod keymap;
pub mod library;
pub mod library_catalog;
pub mod library_text;
mod location_text;
mod loupe_text;
mod map_clusters;
pub mod map_draw;
mod map_state;
mod map_text;
mod map_tiles;
pub mod match_gpx;
pub mod match_gpx_files;
pub mod match_gpx_map;
pub mod match_gpx_sidecars;
mod match_gpx_text;
pub mod meta_filter;
mod monitor_profile;
mod moves;
mod moves_text;
mod orientations;
mod preview;
mod preview_text;
mod rating_text;
mod ratings;
mod save_note_text;
mod selection;
mod settings;
mod shell;
mod shell_text;
mod smart_collections;
mod sort;
mod style_lab;
mod tab_files;
mod tabs;
mod tasks;
mod tasks_text;
mod template_form;
mod template_io;
mod thumb_buttons;
mod thumbs;
pub mod update_check;
mod watcher;

use std::path::{Path, PathBuf};

use rawstride_viewcore::Status;

pub use browse::{LoupeMove, Relisted, metadata_neighbour, metadata_steps};
pub use capture_shift::{
    CameraKey, CameraShiftGroup, KnownTimeBlock, ReadyShift, SerialPart, ShiftImage, ShiftParts,
    ShiftPlan, ShiftRow, ZoneError, camera_groups, camera_key, known_shift, known_time_reference,
    parse_known_time, parse_shift_field, parse_zone, plan_shift, shift_parts, shift_seconds,
};
pub use capture_time_text::{
    CaptureSummaryText, CaptureWindowText, SHIFT_LIST_LIMIT, already_right_text, camera_group_text,
    capture_changed_text, capture_error_text, capture_notice_line_text, capture_notice_text,
    capture_report_text, capture_summary_text, capture_window_text, capture_written_count_text,
    capturing_text, date_created_rule_text, image_files_changed_text, known_time_block_text,
    known_time_error_text, more_rows_text, no_time_count_text, out_of_range_text,
    reading_capture_times_text, shared_sidecar_text, shift_count_text, shift_field_error_text,
    shift_row_text, shift_text, shown_time_text, shown_time_with_zone_text, unchosen_partners_text,
    unsupported_count_text, zone_error_text,
};
pub use capture_window::{CaptureApply, CaptureInputs, CaptureLeftOut, CaptureWindow};
pub use catalog_follow::{CatalogReadGroups, OwnWrite, plan_own_writes};
pub use catalog_index::{
    CatalogIndex, CatalogReads, IndexNotice, IndexProgress, IndexRoot, WorkerReads,
    index_reads_folder, missing_change, volume_matches,
};
pub use catalog_locate::{LocateCheck, LocateRefusal, LocateTarget, locate_target};
pub use catalog_query::{
    CatalogAnswer, CatalogQueries, CatalogRequest, DetailsResult, QueryAnswer, QueryRequest,
    details_match, run_query, run_query_with,
};
pub use catalog_scan::{ListedImage, Listing, Plan, is_fat, list_root, plan, stamp_file};
pub use catalog_shell::{
    AddOutcome, CatalogDraft, CatalogShell, CatalogState, CatalogWritePoll, DraftRoot,
    catalog_place_conflict, local_date_text,
};
pub use catalog_tab::{
    CATALOG_DETAILS_LIMIT, CatalogDetails, CatalogFiles, CatalogKind, CatalogSearch, OfflineKind,
    catalog_files, catalog_files_at_for_test, catalog_files_for_test, catalog_hidden_exports,
    catalog_hit_keys, folder_labels, month_capture_row, offline_image_path,
    smart_collection_number, smart_group_number, sort_by,
};
pub use catalog_text::{
    CatalogText, catalog_being_updated_text, catalog_command_dropped_text, catalog_conflict_text,
    catalog_counts_text, catalog_disk_gone_text, catalog_disk_text, catalog_error_text,
    catalog_file_text, catalog_folder_not_connected_text, catalog_folder_text,
    catalog_index_notice_text, catalog_inside_text, catalog_listing_failed_text,
    catalog_missing_hits_text, catalog_no_folder_text, catalog_offline_listed_text,
    catalog_opening_text, catalog_place_refusal_text, catalog_profiles_changed_text,
    catalog_progress_text, catalog_reading_marked_text, catalog_reads_failed_text,
    catalog_replace_text, catalog_root_not_found_text, catalog_search_error_text,
    catalog_search_failed_text, catalog_search_hint_text, catalog_search_no_hits_text,
    catalog_search_not_connected_text, catalog_search_off_text, catalog_search_updating_text,
    catalog_searching_text, catalog_start_new_result_text, catalog_state_text, catalog_status_text,
    catalog_tab_title_text, catalog_text, catalog_thumbnails_failed_text, catalog_thumbnails_text,
    catalog_unreadable_folders_text, catalog_unreadable_text, catalog_write_error_text,
    collection_no_match_text, group_left_out_text, group_no_match_text, locate_checking_text,
    locate_done_text, locate_link_text, locate_none_found_text, locate_refusal_text,
    missing_cell_text, missing_image_text, missing_refused_text, missing_skipped_text,
    month_name_text, offline_cell_text, offline_folder_text, offline_image_text,
    offline_no_thumbnail_text, offline_skipped_text, remove_missing_question_text,
    removed_from_catalog_text, volume_checking_text, volume_done_text, volume_move_refusal_text,
    volume_none_found_text, volume_not_connected_text, volume_question_text,
};
pub use catalog_thumbs::{CatalogThumbnailRequest, CatalogThumbnails};
pub use catalog_volume_move::{
    VolumeCheck, VolumeFound, VolumeMoveRefusal, new_volume_name, new_volume_text, old_volume_name,
    volume_move_target,
};
pub use catalog_volumes::{
    CatalogPlace, Nesting, PlaceRefusal, RootState, catalog_place, folder_on_letter, lies_under,
    moved_path, nesting, relative_path, root_state, volume_key,
};
pub use collection_numbers::{CollectionCount, CollectionNumbers, NextCount, NumberedRow};
pub use compare::{Compare, Layout, follow, open_indexes, sides};
pub use deletes::{
    DeleteBatch, DeletePlan, DeleteResult, DeleteStep, image_partners, plan_delete,
    refuse_unrejected_partners, rejected_images, same_path, same_path_key,
};
pub use deletes_text::{
    delete_button_text, delete_cancel_text, delete_confirm_text, delete_failed_text,
    delete_not_in_strip_text, delete_partly_failed_text, delete_partners_text, delete_refused_text,
    delete_rejected_confirm_text, delete_running_text, delete_title_text, delete_too_large_text,
    delete_while_moving_text, deleted_text, deletes_failed_text, no_rejected_in_tab_text,
    no_rejected_text, partner_not_rejected_text, ratings_not_ready_text,
};
pub use editor::{
    BatchEdits, CopiedFields, EditorField, EditorForm, EditorSection, EditorText, OpenConflict,
    PositionLine, RatingButton, WriteReason, apply_confirmation, apply_position_line, editor_text,
    notice_text, write_reason_text,
};
pub use editor_files::{
    EXPORT_AGE_MARGIN, EditMarks, EditorFiles, ExportLink, FolderNames, FoundFile, FoundName,
    Preserved, ProfileMatch, catalog_matches, catalog_thumbnail_export, confirmed_matches,
    edit_marks, export_link, export_older, first_export, hidden_exports, image_matches,
    links_need_update, read_editor_files, read_folder_names, thumbnail_export, watched_suffixes,
};
pub use editor_layout::{EditorItem, EditorLayout};
pub use editor_profile::{
    EditorProfile, NamePattern, PatternError, ProfileTexts, dxo_photolab_profile,
};
pub use external::{
    COMMAND_LINE_LIMIT, MANY_IMAGES, OpenPlan, OpenRequest, OpenStep, StartError,
    command_line_length, explorer_select_argument, images_that_fit, plan_open, show_in_explorer,
    start_program,
};
pub use external_text::{
    explorer_failed_text, explorer_missing_text, image_gone_text, nothing_to_open_text,
    open_button_text, open_cancel_text, open_in_another_text, open_in_text,
    open_many_question_text, opened_text, opened_with_skipped_text, program_missing_text,
    program_number_text, start_failed_text, too_long_text, waiting_for_writes_text,
};
pub use field_values::{
    FIELD_VALUES_FILE, FieldValues, RECENT_LIMIT, ValueChoice, ValueList, field_id,
    field_values_path, load_field_values, save_field_values, value_choices,
};
pub use filter::{
    Filter, LABEL_CHOICES, LabelChoice, LabelFilter, STAR_CONDITIONS, STAR_FILTERS, StarCondition,
    StarFilter, matches, nearest_visible, visible,
};
pub use folder_change::{
    BeforeChange, RunningImport, at_or_under, before_change, catalog_follow_change,
    follow_import_form, followed_path, import_uses_folder,
};
pub use folder_change_text::{
    FolderText, catalog_not_followed_text, catalog_wait_text, folder_text, import_running_text,
    name_error_text,
};
#[cfg(windows)]
pub use folder_change_text::{
    move_invalid_path_text, move_target_invalid_path_text, refusal_text, rename_invalid_path_text,
};
pub use folder_choice::{FolderTarget, folder_targets};
pub use folder_choice_text::{FolderChoiceText, move_folder_text};
#[cfg(windows)]
pub use folder_choice_text::{folder_target_invalid_path_text, folder_target_reason};
pub use folder_delete_text::{
    delete_folder_blocks_text, delete_folder_catalog_failed_text, delete_folder_catalog_wait_text,
    delete_folder_changed_text, delete_folder_closing_text, delete_folder_count_stopped_text,
    delete_folder_counting_text, delete_folder_import_running_text, delete_folder_links_text,
    delete_folder_menu_text, delete_folder_names_text, delete_folder_path_text,
    delete_folder_reading_text, delete_folder_running_text, delete_folder_save_failed_text,
    delete_folder_started_inside_text, delete_folder_title_text, delete_folder_watching_text,
    import_folder_deleting_text, import_into_deleting_text,
};
#[cfg(windows)]
pub use folder_delete_text::{
    delete_folder_question_text, delete_folder_refused_text, delete_folder_result_text,
};
pub use folder_drag::{DragButton, DragFrame, DragRow, FolderDrag, FolderDragEvent};
pub use grid::{
    DEFAULT_THUMBNAIL_SIZE, GridKeyAction, LoupeKeyAction, MAX_THUMBNAIL_SIZE, MIN_THUMBNAIL_SIZE,
    Navigation, THUMBNAIL_SIZE_STEP, anchored_offset, clamp_thumbnail_size, columns,
    grid_key_action, loupe_key_action, navigate, row, step_thumbnail_size, take_wheel_steps,
    top_position, visible_range,
};
pub use histogram::{
    FileRequests, FileStamp, HISTOGRAM_BINS, HistogramBars, HistogramInspector, HistogramPanel,
    HistogramRead, HistogramReader, HistogramReaderStopped, HistogramReads, HistogramScale,
    HistogramSubmit, HistogramView, KEPT_HISTOGRAMS, file_stamp, histogram_bars, histogram_bars_ev,
    histogram_panel, histogram_source, histogram_source_text, histogram_view, read_statistics,
};
pub use http::{HttpAnswer as TileHttpAnswer, HttpError, HttpRequest};
pub use import::{Field, FieldError, ImportForm, ItemAction, Preview, PreviewLine, Validated};
pub use import_dialog::{
    CARD_REFRESH_INTERVAL, CardRefresh, DialogRequest, ImportDialog, ImportDialogState,
};
pub use import_tabs::{ImportPosition, ImportTabs, PlacedInFolder, with_placed};
pub use import_text::{
    DoneLine, ImportText, done_lines, ejecting_progress_text, hidden_done_text,
    hidden_progress_text, import_text, more_lines, preview_line, preview_summary, progress_text,
    template_changed_for_import_text, template_empty_text, template_not_found_text,
    template_read_error_text, template_reader_stopped_text, template_variables_text,
};
pub use import_worker::{ImportDone, ImportEvent, ImportWorker, RequestId, SubmitError};
pub use info_panel::{
    ConflictRow, ConflictValue, InfoPanel, Language, PanelText, ValueRow, info_panel, origin_text,
    other_values, panel_text, property_label, rule_text, value_text,
};
pub use keymap::{
    FixedKey, KEYS_FILE, KeyAction, KeyGroup, KeyMap, KeyRefusal, KeyView, fixed_key, is_fixed,
    is_modifier_key, keys_path, load_key_map, save_key_map,
};
#[cfg(windows)]
pub use library_catalog::folder_spelling;
pub use location_text::{
    camera_shown_again_text, location_coordinates, location_line, location_section_text,
    location_source_text, no_added_position_text, position_unreadable_text,
    remove_position_camera_hover, remove_position_label, remove_position_question,
};
pub use loupe_text::{
    ExposureButton, PROFILE_UNUSABLE_TEXT, READING_RATINGS_TEXT, close_preview_hover,
    close_preview_label, compare_side_text, error_text, error_text_with_key, export_shown_text,
    exposure_button_hover, exposure_button_label, failed_cell_text, indicator_text, marked_text,
    mode_label, mode_label_with_key, no_export_text, no_match_text, no_preview_text,
    offline_loupe_status_text, offline_side_text, position_text, raw_jpeg_disabled_hover,
    reading_metadata_text, sharpen_button_label, source_text, status_line, unreadable_images_text,
    zoom_text,
};
pub use map_clusters::{BuiltClusters, MapClusters};
pub use map_state::{
    FIT_MARGIN, FIT_MAX_ZOOM, KeptView, MapImages, MapPin, PinAfterWrite, TabMap, cluster_files,
    fitted_view, has_other_position, images_without_position, in_map_area, is_at_place, map_images,
    position_mark, same_place, shown_view, splitting_zoom, strip_list, view_showing,
};
pub use map_text::{
    COPYRIGHT_PAGE_ADDRESS, MapSwitch, copyright_page_hover, has_position_text, map_switch_text,
    map_tiles_failed_text, mark_images_here_text, no_images_in_area_text, no_position_text,
    no_positions_text, only_in_area_text, only_without_text, others_have_position_text,
    position_counts_text, reading_positions_text, replace_button_text, replace_position_question,
    set_position_button_text, set_position_for_marked_text, set_position_question,
    show_all_places_hover, show_all_places_text, write_running_text, zoom_in_hover, zoom_in_text,
    zoom_out_hover, zoom_out_text,
};
pub use map_tiles::{
    Clock, Fetch, MakeFetch, MapTiles, TileAnswer, TileImage, TileStatus, TileUse, map_tile_folder,
};
pub use match_gpx_text::{
    MatchGpxSummaryLine, MatchGpxSummaryText, MatchGpxWindowText, match_gpx_count_lines,
    match_gpx_file_names, match_gpx_file_text, match_gpx_images_text, match_gpx_list_text,
    match_gpx_not_known_text, match_gpx_not_opened_text, match_gpx_not_reached_text,
    match_gpx_reading_text, match_gpx_stopping_status_text, match_gpx_stopping_text,
    match_gpx_summary_line, match_gpx_summary_text, match_gpx_window_text, match_gpx_write_count,
    match_gpx_write_text, match_gpx_writing_text, match_gpx_zone_text,
};
pub use monitor_profile::{
    MonitorProfile, ProfileSource, load_monitor_profile, primary_monitor_profile_path,
};
pub use moves::{
    Batch, BatchResult, FolderStep, FolderStepKind, MoveKind, MovedImage, PICKED_FOLDER,
    REJECTED_FOLDER, UNDO_STEPS, UndoMoves, UndoStep, moved_to_folders, target_folder,
};
pub use moves_text::{
    move_failed_text, move_running_text, moves_failed_text, nothing_to_undo_text, undo_failed_text,
    undone_text,
};
pub use orientations::{
    EmbeddedOrientationReader, OrientationStore, OrientationWriter, ReaderStopped,
    rotation_key_action,
};
pub use preview::{
    FILMSTRIP_CELL_WIDTH, FILMSTRIP_IMAGE_HEIGHT, FILMSTRIP_LABEL_HEIGHT, FILMSTRIP_MARGIN,
    FILMSTRIP_SPACING, PreviewParts, Restore, ThumbGate, WindowBefore, clamp_offset,
    filmstrip_range, filmstrip_width, hit_test, preview_info_shown, preview_parts, scroll_target,
    thumbnail_gate, toggle_preview_column, toggle_preview_hidden,
};
pub use preview_text::{
    AdjustmentMark, ClippingText, ExposureKeys, HistogramText, PreviewText, adjustment_marks,
    clipped_text, clipping_state_text, clipping_text, clipping_text_with_key, crop_failed_text,
    crop_none_text, deep_shadows_text, focus_point_failed_text, focus_point_none_text,
    histogram_text, pick_line, preview_text, preview_text_with_key, sharpening_values_text,
    zoom_value_text,
};
pub use rating_text::{
    ROTATION_UNSUPPORTED_TEXT, UNSUPPORTED_TEXT, label_choice_text, label_filter_text, label_name,
    star_condition_text, star_filter_text, star_glyphs, status_text, worker_stopped_text,
};
pub use ratings::{RatingKey, RatingRefused, RatingStore, RatingWriter, apply, rating_key_action};
pub use save_note_text::{NoteLines, no_position_count_text, not_complete_count_text};
pub use selection::Selection;
pub use settings::{
    ExternalProgram, MAX_EXTERNAL_PROGRAMS, MapSource, SavedLibrary, Settings, ShellSettings,
    WindowRect, add_profile_suffixes, apply_profile_texts, load_settings,
    load_settings_and_library, parse_companion_suffixes, save_settings, save_settings_with_library,
    settings_path, tidied_programs,
};
pub use shell::{
    AUTHORS, COLLAPSED_WIDTH, COMMIT, ColumnState, Command, HIDE_KEY, IMAGE_CONTEXT_MENU, KeyChord,
    KeyPress, KeySlot, MENUS, METADATA_WINDOW_DEFAULT, Menu, MenuEntry, MenuItem, MenuKind,
    NON_TEXT_CONTRAST, OPEN_IN_KEY, Palette, REPOSITORY, SETTINGS_WINDOW_MIN, STATUS_TEXT_SIZE,
    SettingsPage, StartWindow, SubmenuKind, TEMPLATE_COLUMN_MIN_WIDTH, TEMPLATE_WINDOW_MIN,
    TEXT_CONTRAST, THEMES, Theme, UNKNOWN_COMMIT, VERSION, Where, apply_text_sizes,
    band_title_font, clamp_column_width, column_width_range, companion_suffixes_field,
    contrast_ratio, font_definitions, image_area, image_context_entries,
    image_context_entries_for_tab, key_action_width, label_column_width, menu_items, menu_key,
    metadata_window_size, non_text_pairs, palette, rect_on_a_screen, restore_marks_defaults,
    restore_preview_defaults, settings_card, settings_menu_width, settings_window_size,
    start_window, take_key_press, template_window_size, text_pairs, visuals,
};
pub use shell_text::{
    AboutText, KeyPageGroup, SettingsText, ShellText, UpdateText, about_text, command_text,
    edit_marks_hover_text, exiftool_message, export_thumbnail_hover_text,
    external_program_limit_text, fallback_text, folder_changed_text, folder_gone_text,
    key_action_text, key_group_text, key_page_groups, key_refusal_text, key_text,
    keys_save_error_text, map_empty_error_text, mark_colour_name, menu_text, no_images_text,
    open_error_text, path_resolution_error_text, pattern_error_text, prune_error_text,
    recovery_text, removed_by_another_program_text, rotated_export_unchanged_text,
    settings_save_error_text, settings_text, shell_text, sort_button_text, sort_direction_hover,
    sort_direction_text, sort_key_text, sorting_text, status_line_text, submenu_text, theme_text,
    thumb_button_hover_text, too_many_files_text, update_error_text, update_text,
    update_window_title, version_text, window_title,
};
pub use smart_collections::{
    CollectionError, CollectionGroup, CollectionId, GroupId, SmartCollection, SmartCollections,
    smart_collections_path,
};
pub use sort::{
    CaptureRead, CaptureReader, CaptureTime, CaptureTimes, SORT_KEYS, SortKey, SortOrder, SortPlan,
    insert_position, key_known, modified_time, read_order,
};
pub use style_lab::{LabValues, apply_shapes, current, image_area_from, palette_from};
#[cfg(debug_assertions)]
pub use style_lab::{set, values_text};
pub use tab_files::{
    CatalogEntry, CatalogFolder, CatalogIdentity, FileList, TabFiles, TooManyFiles,
};
pub use tabs::{
    FolderTabsDeleted, FolderTabsMoved, LibraryMode, SortFollow, Tab, TabChange, Tabs, ViewMode,
    inside_lexically, same_absolute_folder, same_folder, same_folder_lexically,
};
pub use tasks::{
    ClockTime, ImportRow, ImportStep, MAX_ERRORS, PendingWrite, TaskError, Tasks,
    local_offset_seconds, pending_writes,
};
pub use tasks_text::{
    TasksText, error_entry_text, errors_heading_text, import_done_text, import_route_text,
    importing_text, pending_write_text, tasks_text,
};
pub use template_form::{
    TemplateFieldError, TemplateForm, TemplateItem, TemplateRefused, TemplateRow, TemplateText,
    apply_variables_text, left_column_sections, load_failed_text, not_loaded_lines,
    property_path_name, refused_text, save_failed_text, template_files, template_name,
    template_rows, template_text, templates_folder, window_template, with_xmp_extension,
};
pub use template_io::{SaveError, TemplateEvent, TemplateIo, TemplateIoStopped};
pub use thumb_buttons::{
    BUTTON_INSET, BUTTON_SIZE, ButtonFacts, THUMB_BUTTONS, ThumbButton, button_at, button_rect,
    preview_only_marked,
};
pub use thumbs::{
    AddedFiles, CellState, ExportPicture, StoredName, ThumbGrid, carried_map, changed_pictures,
    color_image, files_gone, request_cell,
};
pub use watcher::{FolderWatcher, WatchEvent};

/// The window title: the product name (ADR 0012). `latency.ps1` finds the window by it (ADR 0009
/// §11, decision 4, amended by ADR 0012).
pub const WINDOW_TITLE: &str = "RawStride";

/// Command-line options (ADR 0009 §11, decisions 2 and 3: no settings file, no dialog).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// A folder, or a file in a folder (that file is shown first).
    pub path: Option<PathBuf>,
    /// Core budget (LibRaw sessions and decoded JPEGs), in MiB.
    pub core_mb: u64,
    /// Texture budget, in MiB.
    pub texture_mb: u64,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            path: None,
            core_mb: 4096,
            texture_mb: 1024,
        }
    }
}

pub const USAGE: &str = "rawstride [--core-mb <MiB>] [--texture-mb <MiB>] [<folder or file>]\n\
     \n\
     --core-mb     memory for RAW sessions and decoded JPEGs and TIFFs (default 4096)\n\
     --texture-mb  memory for finished views as textures (default 1024)";

/// Parses the arguments after the program name.
pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Options, String> {
    let mut o = Options::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut number = |name: &str| -> Result<u64, String> {
            let v = it.next().ok_or_else(|| format!("{name} needs a value"))?;
            match v.parse::<u64>() {
                Ok(n) if (16..=1_048_576).contains(&n) => Ok(n),
                _ => Err(format!(
                    "{name}: not a size in MiB between 16 and 1048576: {v}"
                )),
            }
        };
        match a.as_str() {
            "--core-mb" => o.core_mb = number("--core-mb")?,
            "--texture-mb" => o.texture_mb = number("--texture-mb")?,
            "-h" | "--help" => return Err(USAGE.to_string()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}\n\n{USAGE}")),
            _ if o.path.is_some() => return Err(format!("only one folder or file\n\n{USAGE}")),
            _ => o.path = Some(PathBuf::from(a)),
        }
    }
    Ok(o)
}

/// Whether the loupe lists `path`: the file types of the current app (TIFF since ADR 0015), and
/// never RawStride's own temporary files (ADR 0026 §2 point 6): the safe write's copy and backup,
/// `<name>.pwtmp-<hex>.<ext>` and `<name>.pwbak-<hex>.<ext>` (`rawstride-metadata` `fileops.rs`), end in
/// an image extension, so a name containing `.pwtmp-` or `.pwbak-` (ignoring case) is left out.
/// A `.pwpart` file is left out by its extension.
pub fn is_listed(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let ext = ext.to_ascii_lowercase();
    if !rawstride_raw::SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
        return false;
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    !name.contains(".pwtmp-") && !name.contains(".pwbak-")
}

/// The images of a folder in display order (by name, ignoring case), and the position of
/// `selected` among them. A file path opens its folder with that file selected. A path that
/// does not exist is an error naming that path, not its folder.
///
/// A directory entry that gives an error (a network hiccup while reading the folder) makes the
/// whole listing an error naming the folder read, instead of being skipped: a listing with
/// entries missing would drop their files and marks from the tab (ADR 0026 F3). An entry that is
/// not a file (also one that went away between the listing and the check) or is not listed
/// (`is_listed`) is still left out.
pub fn list_folder(path: &Path) -> Result<(Vec<PathBuf>, usize), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (dir, selected) = if meta.is_dir() {
        (path.to_path_buf(), None)
    } else {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_path_buf();
        (dir, Some(path.to_path_buf()))
    };
    let rd = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in rd {
        let p = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if p.is_file() && is_listed(&p) {
            files.push(p);
        }
    }
    files.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    let pos = selected
        .and_then(|s| files.iter().position(|f| f.file_name() == s.file_name()))
        .unwrap_or(0);
    Ok((files, pos))
}

/// What a key does (ADR 0009 §3.3; the current viewer's keys, plus R).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Next,
    Previous,
    First,
    Last,
    /// Z: fit ↔ 100 %, around the anchor.
    ToggleZoom,
    Fit,
    /// + and −: one step in (1) or out (−1), around the anchor.
    ZoomStep(i32),
    /// A: zoom around the pointer or the image centre.
    ToggleAnchor,
    /// I: open or collapse the inspector (the right column), in the loupe and the contact sheet;
    /// from the hidden side columns (`H`) it brings both back with the inspector open (ADR 0017
    /// §2.4, U2-Q3).
    ToggleInfo,
    /// R: RAW ↔ JPEG (G4).
    ToggleMode,
    /// M: open the metadata window of the current image, in the loupe and the contact sheet
    /// (ADR 0007 I10n, D16).
    OpenMetadata,
}

/// Whether a loupe action is allowed for this key event (ADR 0009 §13).
pub fn step_allowed(action: Action, repeat: bool, status: &Status) -> bool {
    !(repeat
        && matches!(action, Action::Next | Action::Previous)
        && matches!(status, Status::Preparing { .. }))
}

/// The action of a key press in the preview (the loupe's keys, ADR 0017 §2.2, T111). `M` (the
/// metadata window) and `I` (the inspector open ↔ collapsed, ADR 0017 §2.4, U2-Q3) act in the
/// contact sheet as well; in the preview `I` is taken first by [`preview_key_action`] for the
/// preview's own right column. Keys handled elsewhere (Escape, G, Enter, Ctrl+O, Ctrl+A, Ctrl+I,
/// digits, and the preview's `S` and `H`) give `None`.
pub fn key_action(key: egui::Key, ctrl: bool, alt: bool) -> Option<Action> {
    use egui::Key as K;
    if ctrl || alt {
        return None;
    }
    Some(match key {
        K::ArrowRight | K::ArrowDown | K::PageDown => Action::Next,
        K::ArrowLeft | K::ArrowUp | K::PageUp => Action::Previous,
        K::Home => Action::First,
        K::End => Action::Last,
        K::Z => Action::ToggleZoom,
        K::F => Action::Fit,
        K::Plus | K::Equals => Action::ZoomStep(1),
        K::Minus => Action::ZoomStep(-1),
        K::A => Action::ToggleAnchor,
        K::I => Action::ToggleInfo,
        K::R => Action::ToggleMode,
        K::M => Action::OpenMetadata,
        _ => return None,
    })
}

/// What a tab shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAction {
    Next,
    Previous,
    Close,
}

/// Maps tab shortcuts separately from the loupe key map.
pub fn tab_action(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> Option<TabAction> {
    use egui::Key as K;
    if !ctrl || alt {
        return None;
    }
    match (key, shift) {
        (K::Tab, false) => Some(TabAction::Next),
        (K::Tab, true) => Some(TabAction::Previous),
        (K::W, false) => Some(TabAction::Close),
        _ => None,
    }
}

/// The zoom factor of a mouse-wheel movement of `dy` points (as the current viewer: about ×1.16
/// per notch of 100).
pub fn wheel_factor(dy: f32) -> f64 {
    let f = (f64::from(dy) * 0.0015).exp();
    if f.is_finite() && f > 0.0 { f } else { 1.0 }
}

/// A key of the main window's shell (ADR 0017 §2.4, U1, T109).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellAction {
    /// Ctrl+O: the folder dialog ("Öppna mapp").
    OpenFolder,
    /// F11: full screen for the main window.
    ToggleFullscreen,
    /// The hide key ([`HIDE_KEY`], U1-Q2): hides both side columns, or brings them back.
    ToggleColumns,
}

/// The shell action of a key press: Ctrl+O, F11 and the hide key, each with exactly those
/// modifiers. Tab is not used (Ctrl+Tab changes tab, and egui moves the focus with Tab).
pub fn shell_key_action(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> Option<ShellAction> {
    match (key, ctrl, shift, alt) {
        (egui::Key::O, true, false, false) => Some(ShellAction::OpenFolder),
        (egui::Key::F11, false, false, false) => Some(ShellAction::ToggleFullscreen),
        (key, false, false, false) if key == HIDE_KEY => Some(ShellAction::ToggleColumns),
        _ => None,
    }
}

/// A key of the moves to subfolders (ADR 0017 §2.6, U9-Q6, U9-Q8, T174), in the contact sheet and
/// the preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKey {
    /// `P`: the target images moved to `_picked` ("Move to Picked").
    MovePicked,
    /// `Ctrl+Z`: the last batch of moves moved back ("Undo Move").
    UndoMove,
}

/// The move key of a key press: P with no modifier and Ctrl+Z, each with exactly those
/// modifiers. Neither is a key of another key map (`key_action` refuses Ctrl, `grid_key_action`
/// takes only Ctrl+A with Ctrl).
pub fn move_key_action(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> Option<MoveKey> {
    match (key, ctrl, shift, alt) {
        (egui::Key::P, false, false, false) => Some(MoveKey::MovePicked),
        (egui::Key::Z, true, false, false) => Some(MoveKey::UndoMove),
        _ => None,
    }
}

/// Whether a key press is the Delete key of "Delete to Recycle Bin" (ADR 0018 §2.1, B4, T189):
/// Delete with no modifier, in the contact sheet and the preview. Delete is a key of no other key
/// map.
pub fn delete_key_action(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> bool {
    key == egui::Key::Delete && !ctrl && !shift && !alt
}

/// Whether a key press is F5 with no modifier. F5 with the pointer over the left column (the
/// library and the Tasks area) is the library's "Refresh" (U4-Q1), which the shell asks first;
/// every other F5 is "Reload Folder" (ADR 0026 §3.1, F-Q1, T241).
pub fn reload_key_action(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> bool {
    key == egui::Key::F5 && !ctrl && !shift && !alt
}

/// Whether a key press is Ctrl+E of "Open in {name}" ([`OPEN_IN_KEY`]; ADR 0019 §2.2, T202): E
/// with Ctrl and no other modifier, in the contact sheet and the preview. E without Ctrl stays
/// the focus marking; Ctrl+E is a key of no other key map.
pub fn open_in_key_action(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> bool {
    key == OPEN_IN_KEY.key
        && ctrl == OPEN_IN_KEY.ctrl
        && shift == OPEN_IN_KEY.shift
        && alt == OPEN_IN_KEY.alt
}

/// A key of the preview's own (ADR 0017 §2.2, §2.4, U3-Q1–Q3, T111), asked before every other key
/// map while the preview is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKey {
    /// `S`: "only the marked" on ↔ off in the filmstrip and the steps.
    OnlyMarked,
    /// `H`: hides the right column and the filmstrip together, or brings them back.
    HideParts,
    /// `I`: the preview's right column open ↔ collapsed.
    ToggleColumn,
    /// `J`: the overlay that marks the clipped highlights on the image, on ↔ off (ADR 0017 §2.6,
    /// U7b-Q5, T148).
    ClipHighlights,
    /// `Shift+J`: the overlay that marks the deepest shadows on the image, on ↔ off (U7b-Q5).
    ClipShadows,
    /// `E`: the focus marking (the edges of high local contrast marked on the image), on ↔ off
    /// (ADR 0017 §2.6, U9-Q1, T168).
    FocusMarking,
    /// `Shift+E`: the camera's focus point drawn on the image, on ↔ off (ADR 0027 §3.9, W9-Q8, T367).
    FocusPoint,
    ShowCrop,
    /// `D`: fine details (below 50 %, the RAW view made from the full-resolution rendering), on
    /// ↔ off (ADR 0027 §3.1, W2-Q4, T314).
    FineDetails,
    /// `U`: sharpening (an unsharp mask on the view, for the session only), on ↔ off (ADR 0027
    /// §3.3, W3-Q5, T318).
    Sharpening,
    /// `O`: the shadows on ↔ off (ADR 0027 §3.4, W5-Q8, T335).
    Shadows,
    /// `Ctrl+↑`: one manual exposure step brighter (W5-Q8, T335).
    ExposureBrighter,
    /// `Ctrl+↓`: one manual exposure step darker (W5-Q8, T335).
    ExposureDarker,
    /// `Shift+Backspace`: the manual exposure steps back to 0 (W5-Q8, T335).
    ResetExposure,
    /// `B`: auto exposure on ↔ off (W5-Q8, T335).
    AutoExposure,
    /// `Shift+B`: the camera's brightness on ↔ off (W5-Q8, T335).
    CameraBrightness,
    /// The next channel in the preview (N, ADR 0027 W4-Q5).
    NextChannel,
    /// The previous channel in the preview (Shift+N, ADR 0027 W4-Q5).
    PreviousChannel,
    /// `W`: auto white balance on ↔ As Shot (ADR 0027 W6-Q6).
    AutoWhiteBalance,
    /// Shift+W starts or cancels the gray pick.
    PickGray,
    /// `Backspace`: every adjustment of the preview turned off (ADR 0027 A-Q3, W3-Q8, T318).
    ResetAdjustments,
    /// `C`: the compare open ↔ closed (ADR 0017 §2.2, U6-Q4, U6-Q11, T153).
    Compare,
    /// `K`: the current image becomes the held image of the compare (U6-Q6).
    HoldImage,
    /// `Shift+K`: the held and the current image of the compare change places (U6-Q6).
    SwapImages,
    /// `V`: the compare's images above and below each other ↔ side by side (U6-Q7).
    AboveBelow,
    /// `L`: the held image's zoom and position locked to the current image's ↔ free (U6-Q8,
    /// T154).
    LockZoom,
    /// `Shift+R`: the preview shows the image's export instead of the original, on ↔ off
    /// (ADR 0029 §2.3.2, P-Q30, T419).
    ShowExport,
    /// Ctrl+O, Ctrl+I, Ctrl+W, Ctrl+Tab, Ctrl+Shift+Tab and F11: nothing until the preview is
    /// closed (U3-Q1). The key is taken so no other key map acts on it.
    Nothing,
}

/// The preview's key of a key press, each with exactly those modifiers; `None` for the keys the
/// preview shares with the loupe and the rest of the program (steps, zoom, R, M, ratings, Escape,
/// G, Enter). Shift+R is Show Export.
pub fn preview_key_action(
    key: egui::Key,
    ctrl: bool,
    shift: bool,
    alt: bool,
) -> Option<PreviewKey> {
    use egui::Key as K;
    match (key, ctrl, shift, alt) {
        (K::S, false, false, false) => Some(PreviewKey::OnlyMarked),
        (key, false, false, false) if key == HIDE_KEY => Some(PreviewKey::HideParts),
        (K::I, false, false, false) => Some(PreviewKey::ToggleColumn),
        // J and Shift+J, E and Shift+E, and R and Shift+R are told apart here:
        // the loupe's `key_action` does not look at Shift.
        (K::J, false, false, false) => Some(PreviewKey::ClipHighlights),
        (K::J, false, true, false) => Some(PreviewKey::ClipShadows),
        (K::E, false, false, false) => Some(PreviewKey::FocusMarking),
        (K::E, false, true, false) => Some(PreviewKey::FocusPoint),
        (K::C, false, true, false) => Some(PreviewKey::ShowCrop),
        (K::D, false, false, false) => Some(PreviewKey::FineDetails),
        (K::U, false, false, false) => Some(PreviewKey::Sharpening),
        (K::O, false, false, false) => Some(PreviewKey::Shadows),
        (K::ArrowUp, true, false, false) => Some(PreviewKey::ExposureBrighter),
        (K::ArrowDown, true, false, false) => Some(PreviewKey::ExposureDarker),
        (K::Backspace, false, true, false) => Some(PreviewKey::ResetExposure),
        (K::B, false, false, false) => Some(PreviewKey::AutoExposure),
        (K::B, false, true, false) => Some(PreviewKey::CameraBrightness),
        (K::N, false, false, false) => Some(PreviewKey::NextChannel),
        (K::N, false, true, false) => Some(PreviewKey::PreviousChannel),
        (K::W, false, false, false) => Some(PreviewKey::AutoWhiteBalance),
        (K::W, false, true, false) => Some(PreviewKey::PickGray),
        (K::Backspace, false, false, false) => Some(PreviewKey::ResetAdjustments),
        // The compare's keys (T153); K and Shift+K are told apart as J and Shift+J.
        (K::C, false, false, false) => Some(PreviewKey::Compare),
        (K::K, false, false, false) => Some(PreviewKey::HoldImage),
        (K::K, false, true, false) => Some(PreviewKey::SwapImages),
        (K::V, false, false, false) => Some(PreviewKey::AboveBelow),
        (K::L, false, false, false) => Some(PreviewKey::LockZoom),
        (K::R, false, true, false) => Some(PreviewKey::ShowExport),
        (K::O | K::I | K::W, true, false, false)
        | (K::Tab, true, _, false)
        | (K::F11, false, false, false) => Some(PreviewKey::Nothing),
        _ => None,
    }
}

/// Whether the key combination opens the import dialog (Ctrl+I, no shift or alt).
pub fn opens_import(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> bool {
    key == egui::Key::I && ctrl && !shift && !alt
}

/// A key of the metadata window's own (ADR 0017 §2.3.1, U12-Q1, T112). The keys are taken before
/// the window's form is drawn, so they work while a field has the keyboard and never reach it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorKeyAction {
    /// Ctrl+PageUp: "Föregående".
    Previous,
    /// Ctrl+PageDown: "Nästa".
    Next,
    /// Ctrl+Enter: "Spara och nästa".
    SaveAndNext,
    /// Ctrl+Shift+C: "Copy All Fields" (U12b-Q4, T125).
    CopyAllFields,
    /// Ctrl+Shift+V: "Paste All Fields" (U12b-Q4, T125).
    PasteAllFields,
}

/// The metadata window's key of a key press: Ctrl+PageUp, Ctrl+PageDown and Ctrl+Enter with
/// exactly Ctrl, Ctrl+Shift+C and Ctrl+Shift+V with exactly Ctrl and Shift; `None` with Alt and
/// for every other key, so plain arrows, Page Up/Down, Home, End and Enter, and Ctrl+C and Ctrl+V
/// (the text fields' copy and paste), stay with the fields.
pub fn editor_key_action(
    key: egui::Key,
    ctrl: bool,
    shift: bool,
    alt: bool,
) -> Option<EditorKeyAction> {
    match (key, ctrl, shift, alt) {
        (egui::Key::PageUp, true, false, false) => Some(EditorKeyAction::Previous),
        (egui::Key::PageDown, true, false, false) => Some(EditorKeyAction::Next),
        (egui::Key::Enter, true, false, false) => Some(EditorKeyAction::SaveAndNext),
        (egui::Key::C, true, true, false) => Some(EditorKeyAction::CopyAllFields),
        (egui::Key::V, true, true, false) => Some(EditorKeyAction::PasteAllFields),
        _ => None,
    }
}

/// A rating key of the metadata window (ADR 0017 U10c-Q2, T124): Alt+0–5 stars and Ctrl+0–5
/// labels, as in the contact sheet, for the window's image. `None` with Shift or Ctrl+Alt, and
/// for plain digits, 6–9 and `X`, which stay with the text fields. Taken before the form is drawn,
/// as `editor_key_action`'s keys.
pub fn editor_rating_key(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> Option<RatingKey> {
    if shift || ctrl == alt {
        return None;
    }
    rating_key_action(key, ctrl, false, alt)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogKey {
    Close,
    Start,
}

/// The action of a key press while the import dialog is open.
pub fn dialog_key_action(key: egui::Key, ctrl: bool, alt: bool) -> Option<DialogKey> {
    if ctrl || alt {
        return None;
    }
    match key {
        egui::Key::Escape => Some(DialogKey::Close),
        egui::Key::Enter => Some(DialogKey::Start),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rawstride_viewcore::DecodeError;
    use std::time::Instant;

    fn args(v: &[&str]) -> Result<Options, String> {
        parse_args(v.iter().map(|s| s.to_string()))
    }

    #[test]
    fn step_actions_wait_only_for_preparing_frames_on_repeats() {
        let statuses = [
            Status::Ready,
            Status::Preparing {
                since: Instant::now(),
                indicator: false,
            },
            Status::Error(DecodeError::new("damaged")),
            Status::Empty,
        ];
        for action in [Action::Next, Action::Previous] {
            for status in &statuses {
                assert!(step_allowed(action, false, status));
                assert_eq!(
                    step_allowed(action, true, status),
                    !matches!(status, Status::Preparing { .. })
                );
            }
        }
    }

    #[test]
    fn repeated_non_step_actions_are_always_allowed() {
        for action in [
            Action::First,
            Action::Last,
            Action::ToggleZoom,
            Action::ZoomStep(1),
        ] {
            let preparing = Status::Preparing {
                since: Instant::now(),
                indicator: false,
            };
            assert!(step_allowed(action, true, &preparing));
        }
    }

    #[test]
    fn options_have_defaults_and_validate_sizes() {
        assert_eq!(args(&[]), Ok(Options::default()));
        let o = args(&["--core-mb", "3072", "D:/RAW", "--texture-mb", "512"]);
        assert_eq!(
            o,
            Ok(Options {
                path: Some(PathBuf::from("D:/RAW")),
                core_mb: 3072,
                texture_mb: 512
            })
        );
        assert!(args(&["--core-mb"]).is_err());
        assert!(args(&["--core-mb", "lots"]).is_err());
        assert!(args(&["--texture-mb", "0"]).is_err());
        assert!(args(&["--nonsense"]).is_err());
        assert!(args(&["a", "b"]).is_err());
        assert_eq!(args(&["--help"]), Err(USAGE.to_string()));
    }

    #[test]
    fn the_folder_lists_supported_files_by_name() {
        let dir = std::env::temp_dir().join(format!("rawstride-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(dir.join("sub.arw"));
        for n in [
            "b.ARW",
            "a.jpg",
            "C.dng",
            "d.tif",
            "e.xmp",
            "f.rw2",
            "notes.txt",
        ] {
            let _ = std::fs::write(dir.join(n), b"x");
        }
        let (files, pos) = list_folder(&dir).unwrap_or_default();
        let names: Vec<String> = files
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        assert_eq!(names, vec!["a.jpg", "b.ARW", "C.dng", "d.tif", "f.rw2"]);
        assert_eq!(pos, 0);
        // a file opens its folder with that file selected
        let (_, pos) = list_folder(&dir.join("C.dng")).unwrap_or_default();
        assert_eq!(pos, 2);
        // a missing path is an error naming the path itself, not its folder
        let missing = dir.join("missing-folder").join("x.arw");
        let error = list_folder(&missing).err().unwrap_or_default();
        assert!(error.starts_with(&missing.display().to_string()), "{error}");
        let missing = dir.join("missing.arw");
        let error = list_folder(&missing).err().unwrap_or_default();
        assert!(error.starts_with(&missing.display().to_string()), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ADR 0026 §2 point 6 (T249): the folder's listing leaves out RawStride's own temporary
    /// files. (An entry error from `read_dir`, which makes the listing fail, cannot be made on
    /// purpose in a temporary folder.)
    #[test]
    fn the_folder_listing_leaves_out_rawstride_temporary_files() {
        let dir = std::env::temp_dir().join(format!("rawstride-tmp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        for n in ["a.jpg", "a.pwtmp-1a2b.jpg", "b.ARW", "b.PWBAK-0123.ARW"] {
            let _ = std::fs::write(dir.join(n), b"x");
        }
        let (files, _) = list_folder(&dir).unwrap_or_default();
        let names: Vec<String> = files
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        assert_eq!(names, vec!["a.jpg", "b.ARW"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keys_follow_the_current_viewer_and_reserved_keys_do_nothing() {
        use egui::Key as K;
        assert_eq!(key_action(K::ArrowRight, false, false), Some(Action::Next));
        assert_eq!(key_action(K::PageUp, false, false), Some(Action::Previous));
        assert_eq!(key_action(K::End, false, false), Some(Action::Last));
        assert_eq!(key_action(K::Z, false, false), Some(Action::ToggleZoom));
        assert_eq!(key_action(K::Plus, false, false), Some(Action::ZoomStep(1)));
        assert_eq!(
            key_action(K::Minus, false, false),
            Some(Action::ZoomStep(-1))
        );
        assert_eq!(key_action(K::R, false, false), Some(Action::ToggleMode));
        for k in [K::Escape, K::G, K::Enter, K::Num1, K::Space] {
            assert_eq!(key_action(k, false, false), None, "{k:?}");
        }
        // Ctrl+O and Ctrl+A are reserved; A alone toggles the anchor
        assert_eq!(key_action(K::O, true, false), None);
        assert_eq!(key_action(K::A, true, false), None);
        assert_eq!(key_action(K::A, false, false), Some(Action::ToggleAnchor));
    }

    #[test]
    fn m_opens_the_metadata_window_without_ctrl_or_alt() {
        use egui::Key as K;
        assert_eq!(key_action(K::M, false, false), Some(Action::OpenMetadata));
        assert_eq!(key_action(K::M, true, false), None);
        assert_eq!(key_action(K::M, false, true), None);
        // M is not a key of the contact sheet or of the loupe's way back to it.
        assert_eq!(grid_key_action(K::M, false, false, false), None);
        assert_eq!(loupe_key_action(K::M, false, false), None);
    }

    #[test]
    fn i_toggles_the_inspector_without_ctrl_or_alt_and_ctrl_i_stays_import() {
        use egui::Key as K;
        assert_eq!(key_action(K::I, false, false), Some(Action::ToggleInfo));
        assert_eq!(key_action(K::I, true, false), None);
        assert_eq!(key_action(K::I, false, true), None);
        assert!(opens_import(K::I, true, false, false));
        assert!(!opens_import(K::I, false, false, false));
        // I is not a key of the contact sheet or of the loupe's way back to it.
        assert_eq!(grid_key_action(K::I, false, false, false), None);
        assert_eq!(loupe_key_action(K::I, false, false), None);
        // From the contact sheet and the loupe alike, I gives Visa ▸ Inspektör.
        let i = KeyChord {
            key: K::I,
            ctrl: false,
            shift: false,
            alt: false,
        };
        assert_eq!(command_of_key(i, ViewMode::Grid), Some(Command::ToggleInfo));
        assert_eq!(
            command_of_key(i, ViewMode::Loupe),
            Some(Command::ToggleInfo)
        );
        let ctrl_i = KeyChord { ctrl: true, ..i };
        assert_eq!(
            command_of_key(ctrl_i, ViewMode::Grid),
            Some(Command::Import)
        );
        assert_eq!(
            command_of_key(ctrl_i, ViewMode::Loupe),
            Some(Command::Import)
        );
    }

    #[test]
    fn e_does_nothing() {
        use egui::Key as K;
        // E opened the editor before D16; the metadata window is opened with M only.
        assert_eq!(key_action(K::E, false, false), None);
        assert_eq!(key_action(K::E, true, false), None);
        assert_eq!(key_action(K::E, false, true), None);
        // E is not a key of the contact sheet or of the loupe's way back to it.
        assert_eq!(grid_key_action(K::E, false, false, false), None);
        assert_eq!(loupe_key_action(K::E, false, false), None);
    }

    #[test]
    fn tab_keys_are_separate_from_viewer_keys() {
        use egui::Key as K;
        assert_eq!(
            tab_action(K::Tab, true, false, false),
            Some(TabAction::Next)
        );
        assert_eq!(
            tab_action(K::Tab, true, true, false),
            Some(TabAction::Previous)
        );
        assert_eq!(tab_action(K::W, true, false, false), Some(TabAction::Close));
        assert_eq!(tab_action(K::Tab, false, false, false), None);
        assert_eq!(tab_action(K::W, true, true, false), None);
        assert_eq!(tab_action(K::W, true, false, true), None);
        assert_eq!(key_action(K::Tab, true, false), None);
        assert_eq!(key_action(K::W, true, false), None);
    }

    #[test]
    fn the_wheel_zooms_like_the_current_viewer() {
        assert!((wheel_factor(100.0) - (0.15f64).exp()).abs() < 1e-9);
        assert!(wheel_factor(-100.0) < 1.0);
        assert_eq!(wheel_factor(f32::NAN), 1.0);
    }

    /// The case "loupe within filter", taken from the retired Tauri app's tests, on
    /// `Tab::loupe_move`: with the `browse.rs` setup (1: 3 stars, 2: 5 stars Red, 3: rejected,
    /// 4: Red only), filter Red, Home, Enter, step right → IMG_002, then IMG_004.
    #[test]
    fn the_loupe_steps_within_the_filter() {
        use rawstride_metadata::Rating;
        use std::collections::HashMap;

        let name = |index: usize| PathBuf::from(format!("IMG_{index:03}.ARW"));
        let rating = |stars: Option<i8>, label: Option<&str>| Rating {
            stars,
            label: label.map(str::to_owned),
        };
        let ratings = HashMap::from([
            (name(1), rating(Some(3), None)),
            (name(2), rating(Some(5), Some("Red"))),
            (name(3), rating(Some(-1), None)),
            (name(4), rating(None, Some("Red"))),
        ]);
        let rating_of = |path: &Path| ratings.get(path).cloned();
        let mut tabs = Tabs::default();
        tabs.open_in_active(PathBuf::from("D:/x"), (0..12).map(name).collect(), 7)
            .unwrap();
        tabs.set_filter(Filter {
            stars: StarFilter::All,
            condition: StarCondition::AtLeast,
            label: LabelFilter::only(LabelChoice::Label("Red")),
        });
        let Some(tab) = tabs.active_mut() else {
            panic!("there is always an active tab");
        };
        tab.refilter(true, &rating_of, None);
        assert_eq!(tab.visible, [2, 4]);
        // Home in the grid, then Enter opens the loupe on the current image.
        tab.grid_move(Navigation::Home, false, 4, 3, true, &rating_of);
        tab.mode = ViewMode::Loupe;
        let shown = |tab: &Tab| tab.files.path(tab.current);
        assert_eq!(shown(tab), Some(name(2)));
        assert_eq!(tab.position(), Some(0));
        // A step right skips IMG_003 (hidden) and shows IMG_004.
        tab.loupe_move(LoupeMove::Next, true, &rating_of);
        assert_eq!(shown(tab), Some(name(4)));
        assert_eq!(tab.position(), Some(1));
        assert_eq!(
            tab.visible,
            [2, 4],
            "a step does not change the visible list"
        );
        // Stepping stays within the filter at both ends.
        tab.loupe_move(LoupeMove::Next, true, &rating_of);
        assert_eq!(shown(tab), Some(name(4)));
        tab.loupe_move(LoupeMove::Previous, true, &rating_of);
        assert_eq!(shown(tab), Some(name(2)));
        tab.loupe_move(LoupeMove::Last, true, &rating_of);
        assert_eq!(shown(tab), Some(name(4)));
        tab.loupe_move(LoupeMove::First, true, &rating_of);
        assert_eq!(shown(tab), Some(name(2)));
    }

    #[test]
    fn tiff_files_are_listed() {
        for n in ["a.tif", "b.TIFF", "c.tiff"] {
            assert!(is_listed(Path::new(n)), "{n}");
        }
    }

    /// ADR 0026 §2 point 6 (T240): the safe write's copy and backup are never listed.
    #[test]
    fn rawstride_temporary_files_are_not_listed() {
        for n in ["bild.pwtmp-1a2b.jpg", "bild.PWBAK-0123.ARW", "bild.pwpart"] {
            assert!(!is_listed(Path::new(n)), "{n}");
        }
        for n in ["bild.jpg", "pwtmp.jpg"] {
            assert!(is_listed(Path::new(n)), "{n}");
        }
    }

    #[test]
    fn raf_files_are_listed() {
        for n in ["a.RAF", "a.raf"] {
            assert!(is_listed(Path::new(n)), "{n}");
        }
    }

    #[test]
    fn cr3_files_are_listed() {
        for n in ["a.CR3", "a.cr3"] {
            assert!(is_listed(Path::new(n)), "{n}");
        }
    }

    #[test]
    fn opens_import_only_on_ctrl_i() {
        use egui::Key as K;
        assert!(opens_import(K::I, true, false, false));
        assert!(!opens_import(K::I, false, false, false));
        assert!(!opens_import(K::I, true, true, false));
        assert!(!opens_import(K::I, true, false, true));
        assert!(!opens_import(K::I, false, false, true));
        assert!(!opens_import(K::O, true, false, false));
    }

    #[test]
    fn the_metadata_windows_keys_are_ctrl_page_up_page_down_and_enter() {
        use egui::Key as K;
        assert_eq!(
            editor_key_action(K::PageDown, true, false, false),
            Some(EditorKeyAction::Next)
        );
        assert_eq!(
            editor_key_action(K::PageUp, true, false, false),
            Some(EditorKeyAction::Previous)
        );
        assert_eq!(
            editor_key_action(K::Enter, true, false, false),
            Some(EditorKeyAction::SaveAndNext)
        );
        for key in [K::PageDown, K::PageUp, K::Enter] {
            // Without Ctrl (plain Page Up/Down and Enter stay with the fields), or with Shift or
            // Alt: nothing.
            assert_eq!(editor_key_action(key, false, false, false), None, "{key:?}");
            assert_eq!(editor_key_action(key, true, true, false), None, "{key:?}");
            assert_eq!(editor_key_action(key, true, false, true), None, "{key:?}");
            assert_eq!(editor_key_action(key, false, true, false), None, "{key:?}");
            assert_eq!(editor_key_action(key, false, false, true), None, "{key:?}");
        }
        // Other keys with Ctrl, and the plain keys the fields use.
        for key in [K::ArrowLeft, K::ArrowRight, K::Home, K::End, K::Tab, K::M] {
            assert_eq!(editor_key_action(key, true, false, false), None, "{key:?}");
            assert_eq!(editor_key_action(key, false, false, false), None, "{key:?}");
        }
    }

    #[test]
    fn the_metadata_windows_copy_and_paste_keys_are_ctrl_shift_c_and_v() {
        use egui::Key as K;
        assert_eq!(
            editor_key_action(K::C, true, true, false),
            Some(EditorKeyAction::CopyAllFields)
        );
        assert_eq!(
            editor_key_action(K::V, true, true, false),
            Some(EditorKeyAction::PasteAllFields)
        );
        for key in [K::C, K::V] {
            for (ctrl, shift, alt) in [
                // Ctrl+C and Ctrl+V stay with the text fields.
                (true, false, false),
                (false, false, false),
                (false, true, false),
                (false, false, true),
                (true, false, true),
                (true, true, true),
                (false, true, true),
            ] {
                assert_eq!(
                    editor_key_action(key, ctrl, shift, alt),
                    None,
                    "{key:?} {ctrl} {shift} {alt}"
                );
            }
        }
        // T112's keys are unchanged.
        assert_eq!(
            editor_key_action(K::PageUp, true, false, false),
            Some(EditorKeyAction::Previous)
        );
        assert_eq!(
            editor_key_action(K::PageDown, true, false, false),
            Some(EditorKeyAction::Next)
        );
        assert_eq!(
            editor_key_action(K::Enter, true, false, false),
            Some(EditorKeyAction::SaveAndNext)
        );
        assert_eq!(editor_key_action(K::Enter, true, true, false), None);
    }

    #[test]
    fn the_metadata_windows_rating_keys_are_alt_and_ctrl_zero_to_five() {
        use egui::Key as K;
        let digits = [K::Num0, K::Num1, K::Num2, K::Num3, K::Num4, K::Num5];
        let stars = [0, 1, 2, 3, 4, 5].map(RatingKey::Stars);
        let labels = [
            RatingKey::ClearLabel,
            RatingKey::Label("Red"),
            RatingKey::Label("Yellow"),
            RatingKey::Label("Green"),
            RatingKey::Label("Blue"),
            RatingKey::Label("Purple"),
        ];
        for ((key, star), label) in digits.into_iter().zip(stars).zip(labels) {
            assert_eq!(editor_rating_key(key, false, false, true), Some(star));
            assert_eq!(editor_rating_key(key, true, false, false), Some(label));
            // Shift, Ctrl+Alt (AltGr) or a plain digit: nothing; the digit stays with the field.
            assert_eq!(editor_rating_key(key, false, true, true), None, "{key:?}");
            assert_eq!(editor_rating_key(key, true, true, false), None, "{key:?}");
            assert_eq!(editor_rating_key(key, false, true, false), None, "{key:?}");
            assert_eq!(editor_rating_key(key, true, false, true), None, "{key:?}");
            assert_eq!(editor_rating_key(key, false, false, false), None, "{key:?}");
        }
        // 6–9 and X with any modifiers, and the window's own keys: nothing.
        for key in [K::Num6, K::Num7, K::Num8, K::Num9, K::X] {
            for (ctrl, shift, alt) in [
                (false, false, false),
                (true, false, false),
                (false, false, true),
                (false, true, false),
                (true, false, true),
            ] {
                assert_eq!(
                    editor_rating_key(key, ctrl, shift, alt),
                    None,
                    "{key:?} {ctrl} {shift} {alt}"
                );
            }
        }
        for key in [K::PageUp, K::PageDown, K::Enter, K::A] {
            assert_eq!(editor_rating_key(key, true, false, false), None, "{key:?}");
            assert_eq!(editor_rating_key(key, false, false, true), None, "{key:?}");
        }
    }

    #[test]
    fn dialog_keys_match_spec() {
        use egui::Key as K;
        assert_eq!(
            dialog_key_action(K::Escape, false, false),
            Some(DialogKey::Close)
        );
        assert_eq!(
            dialog_key_action(K::Enter, false, false),
            Some(DialogKey::Start)
        );
        assert_eq!(dialog_key_action(K::Escape, true, false), None);
        assert_eq!(dialog_key_action(K::Enter, true, false), None);
        assert_eq!(dialog_key_action(K::Escape, false, true), None);
        assert_eq!(dialog_key_action(K::Enter, false, true), None);
        assert_eq!(dialog_key_action(K::A, false, false), None);
    }

    #[test]
    fn shell_keys_are_ctrl_o_f11_and_h() {
        use egui::Key as K;
        assert_eq!(
            shell_key_action(K::O, true, false, false),
            Some(ShellAction::OpenFolder)
        );
        assert_eq!(
            shell_key_action(K::F11, false, false, false),
            Some(ShellAction::ToggleFullscreen)
        );
        assert_eq!(
            shell_key_action(K::H, false, false, false),
            Some(ShellAction::ToggleColumns)
        );
        for (ctrl, shift, alt) in [
            (false, false, false),
            (true, true, false),
            (true, false, true),
            (false, true, false),
        ] {
            assert_eq!(shell_key_action(K::O, ctrl, shift, alt), None);
        }
        for (ctrl, shift, alt) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            assert_eq!(shell_key_action(K::F11, ctrl, shift, alt), None);
            assert_eq!(shell_key_action(K::H, ctrl, shift, alt), None);
        }
        // Tab is not the hide key, with or without Ctrl; Ctrl+Tab still changes tab.
        for (ctrl, shift) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_eq!(shell_key_action(K::Tab, ctrl, shift, false), None);
        }
        assert_eq!(
            tab_action(K::Tab, true, false, false),
            Some(TabAction::Next)
        );
        // The shell keys do nothing in the loupe's key map.
        assert_eq!(key_action(K::H, false, false), None);
        assert_eq!(key_action(K::F11, false, false), None);
        assert_eq!(key_action(K::O, true, false), None);
    }

    /// The command a key gives in `view`, through the key functions in the order `main.rs` asks
    /// them (shell keys, the move keys P and Ctrl+Z (T174), the Delete key (T189), F5 of "Reload
    /// Folder" (T241; the pointer over the left column, where F5 is the library's, is not
    /// modelled), Ctrl+E (as
    /// `OpenIn(0)`, T202), import, tabs, ratings, the rotation keys (T237), `M`, `I`, then
    /// the view's own keys). The preview's
    /// clipping keys (J and Shift+J, T148) and the compare's keys (C, K, Shift+K and V, T153; L,
    /// T154) are asked before the loupe's keys, which take no Shift chord.
    fn command_of_key(chord: KeyChord, view: ViewMode) -> Option<Command> {
        if [KeyAction::SearchCatalog, KeyAction::Map]
            .iter()
            .any(|action| action.default_keys().contains(&Some(chord)))
        {
            let view = match view {
                ViewMode::Grid => KeyView::Sheet,
                ViewMode::Loupe => KeyView::Preview,
            };
            return KeyMap::default()
                .action_of(chord, view)
                .and_then(KeyAction::command);
        }
        let KeyChord {
            key,
            ctrl,
            shift,
            alt,
        } = chord;
        if let Some(action) = shell_key_action(key, ctrl, shift, alt) {
            return Some(match action {
                ShellAction::OpenFolder => Command::OpenFolder,
                ShellAction::ToggleFullscreen => Command::Fullscreen,
                ShellAction::ToggleColumns => Command::ToggleColumns,
            });
        }
        if let Some(action) = move_key_action(key, ctrl, shift, alt) {
            return Some(match action {
                MoveKey::MovePicked => Command::MovePicked,
                MoveKey::UndoMove => Command::UndoMove,
            });
        }
        if delete_key_action(key, ctrl, shift, alt) {
            return Some(Command::DeleteToRecycleBin);
        }
        if reload_key_action(key, ctrl, shift, alt) {
            return Some(Command::ReloadFolder);
        }
        if open_in_key_action(key, ctrl, shift, alt) {
            return Some(Command::OpenIn(0));
        }
        if opens_import(key, ctrl, shift, alt) {
            return Some(Command::Import);
        }
        if let Some(action) = tab_action(key, ctrl, shift, alt) {
            return Some(match action {
                TabAction::Next => Command::NextTab,
                TabAction::Previous => Command::PreviousTab,
                TabAction::Close => Command::CloseTab,
            });
        }
        if let Some(rating) = rating_key_action(key, ctrl, shift, alt) {
            return Some(match rating {
                RatingKey::Stars(stars) => Command::Stars(stars),
                RatingKey::Label(label) => Command::Label(label),
                RatingKey::ClearLabel => Command::ClearLabel,
                RatingKey::Reject => Command::Reject,
            });
        }
        if let Some(clockwise) = rotation_key_action(key, ctrl, shift, alt) {
            return Some(if clockwise {
                Command::RotateRight
            } else {
                Command::RotateLeft
            });
        }
        if key_action(key, ctrl, alt) == Some(Action::OpenMetadata) {
            return Some(Command::Metadata);
        }
        if key_action(key, ctrl, alt) == Some(Action::ToggleInfo) {
            return Some(Command::ToggleInfo);
        }
        match view {
            ViewMode::Grid => match grid_key_action(key, ctrl, shift, alt)? {
                GridKeyAction::OpenLoupe => Some(Command::ToggleView),
                GridKeyAction::SelectAll => Some(Command::SelectAll),
                GridKeyAction::ClearSelection => Some(Command::ClearSelection),
                GridKeyAction::Navigate(_) | GridKeyAction::Extend(_) => None,
            },
            ViewMode::Loupe => {
                match preview_key_action(key, ctrl, shift, alt) {
                    Some(PreviewKey::ClipHighlights) => return Some(Command::ClipHighlights),
                    Some(PreviewKey::ClipShadows) => return Some(Command::ClipShadows),
                    Some(PreviewKey::FocusMarking) => return Some(Command::FocusMarking),
                    Some(PreviewKey::FocusPoint) => return Some(Command::FocusPoint),
                    Some(PreviewKey::ShowCrop) => return Some(Command::ShowCrop),
                    Some(PreviewKey::FineDetails) => return Some(Command::FineDetails),
                    Some(PreviewKey::Sharpening) => return Some(Command::Sharpening),
                    Some(PreviewKey::Shadows) => return Some(Command::Shadows),
                    Some(PreviewKey::ExposureBrighter) => return Some(Command::ExposureBrighter),
                    Some(PreviewKey::ExposureDarker) => return Some(Command::ExposureDarker),
                    Some(PreviewKey::ResetExposure) => return Some(Command::ResetExposure),
                    Some(PreviewKey::AutoExposure) => return Some(Command::AutoExposure),
                    Some(PreviewKey::CameraBrightness) => return Some(Command::CameraBrightness),
                    Some(PreviewKey::NextChannel) => return Some(Command::NextChannel),
                    Some(PreviewKey::PreviousChannel) => return Some(Command::PreviousChannel),
                    Some(PreviewKey::AutoWhiteBalance) => return Some(Command::AutoWhiteBalance),
                    Some(PreviewKey::PickGray) => return Some(Command::PickGray),
                    Some(PreviewKey::ResetAdjustments) => {
                        return Some(Command::ResetAdjustments);
                    }
                    Some(PreviewKey::Compare) => return Some(Command::Compare),
                    Some(PreviewKey::HoldImage) => return Some(Command::HoldImage),
                    Some(PreviewKey::SwapImages) => return Some(Command::SwapImages),
                    Some(PreviewKey::AboveBelow) => return Some(Command::AboveBelow),
                    Some(PreviewKey::LockZoom) => return Some(Command::LockZoom),
                    Some(PreviewKey::ShowExport) => return Some(Command::ShowExport),
                    _ => {}
                }
                if shift {
                    return None;
                }
                if loupe_key_action(key, ctrl, alt).is_some() {
                    return Some(Command::ToggleView);
                }
                match key_action(key, ctrl, alt)? {
                    Action::Fit => Some(Command::Fit),
                    Action::ToggleZoom => Some(Command::ToggleZoom),
                    Action::ZoomStep(1) => Some(Command::ZoomIn),
                    Action::ZoomStep(-1) => Some(Command::ZoomOut),
                    Action::ToggleAnchor => Some(Command::ToggleAnchor),
                    Action::ToggleMode => Some(Command::ToggleMode),
                    _ => None,
                }
            }
        }
    }

    #[test]
    fn every_menu_key_gives_its_items_command() {
        let mut checked = 0;
        for item in shell::menu_items() {
            let Some(chord) = item.key else {
                continue;
            };
            // Alt+F4 is Windows' own key for closing the window, not RawStride's.
            if item.command == Command::Quit {
                continue;
            }
            if item.command == Command::SearchCatalog {
                assert_eq!(
                    chord,
                    KeyChord {
                        key: egui::Key::K,
                        ctrl: true,
                        shift: true,
                        alt: false
                    }
                );
                assert_eq!(command_of_key(chord, ViewMode::Loupe), None);
            }
            let views: &[ViewMode] = match item.command.acts_in() {
                Where::Both => &[ViewMode::Grid, ViewMode::Loupe],
                Where::Grid => &[ViewMode::Grid],
                Where::Loupe => &[ViewMode::Loupe],
            };
            for &view in views {
                assert_eq!(
                    command_of_key(chord, view),
                    Some(item.command),
                    "{} shows {} in {view:?}",
                    command_text(item.command),
                    key_text(chord)
                );
                checked += 1;
            }
        }
        assert!(checked > 30, "only {checked} keys checked");
    }

    /// P and Ctrl+Z are the move keys (ADR 0017 U9-Q6, U9-Q8, T174): each gives its own command in
    /// the contact sheet and the preview, only with exactly those modifiers, and neither is a key
    /// of another key map.
    #[test]
    fn p_and_ctrl_z_are_the_move_keys_in_both_views() {
        use egui::Key as K;
        assert_eq!(
            move_key_action(K::P, false, false, false),
            Some(MoveKey::MovePicked)
        );
        assert_eq!(
            move_key_action(K::Z, true, false, false),
            Some(MoveKey::UndoMove)
        );
        let modifiers = [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (false, false, true),
            (true, true, false),
            (true, false, true),
            (false, true, true),
            (true, true, true),
        ];
        for (ctrl, shift, alt) in modifiers {
            if (ctrl, shift, alt) != (false, false, false) {
                assert_eq!(
                    move_key_action(K::P, ctrl, shift, alt),
                    None,
                    "P with ctrl {ctrl} shift {shift} alt {alt}"
                );
            }
            if (ctrl, shift, alt) != (true, false, false) {
                assert_eq!(
                    move_key_action(K::Z, ctrl, shift, alt),
                    None,
                    "Z with ctrl {ctrl} shift {shift} alt {alt}"
                );
            }
        }
        // No other key map has P (with any modifiers) or Ctrl+Z.
        for (ctrl, shift, alt) in modifiers {
            assert_eq!(key_action(K::P, ctrl, alt), None);
            assert_eq!(loupe_key_action(K::P, ctrl, alt), None);
            assert_eq!(grid_key_action(K::P, ctrl, shift, alt), None);
            assert_eq!(rating_key_action(K::P, ctrl, shift, alt), None);
            assert_eq!(shell_key_action(K::P, ctrl, shift, alt), None);
            assert_eq!(preview_key_action(K::P, ctrl, shift, alt), None);
            assert_eq!(tab_action(K::P, ctrl, shift, alt), None);
            assert!(!opens_import(K::P, ctrl, shift, alt));
        }
        assert_eq!(key_action(K::Z, true, false), None);
        assert_eq!(loupe_key_action(K::Z, true, false), None);
        assert_eq!(grid_key_action(K::Z, true, false, false), None);
        assert_eq!(rating_key_action(K::Z, true, false, false), None);
        assert_eq!(shell_key_action(K::Z, true, false, false), None);
        assert_eq!(preview_key_action(K::Z, true, false, false), None);
        assert_eq!(tab_action(K::Z, true, false, false), None);
        assert!(!opens_import(K::Z, true, false, false));
        // Plain Z stays the preview's zoom key.
        assert_eq!(move_key_action(K::Z, false, false, false), None);
        // Through the key functions in the order `main.rs` asks them, in both views.
        let p = KeyChord {
            key: K::P,
            ctrl: false,
            shift: false,
            alt: false,
        };
        let ctrl_z = KeyChord {
            key: K::Z,
            ctrl: true,
            shift: false,
            alt: false,
        };
        for view in [ViewMode::Grid, ViewMode::Loupe] {
            assert_eq!(
                command_of_key(p, view),
                Some(Command::MovePicked),
                "{view:?}"
            );
            assert_eq!(
                command_of_key(ctrl_z, view),
                Some(Command::UndoMove),
                "{view:?}"
            );
        }
        assert_eq!(
            command_of_key(
                KeyChord {
                    ctrl: false,
                    ..ctrl_z
                },
                ViewMode::Loupe
            ),
            Some(Command::ToggleZoom)
        );
    }

    /// F5 with no modifier is the key of "Reload Folder"; Ctrl+F5, Shift+F5, Alt+F5 and F4 are
    /// not (ADR 0026 §3.1, F-Q1, T241).
    #[test]
    fn f5_with_no_modifier_is_the_key_of_reload_folder() {
        use egui::Key as K;
        assert!(reload_key_action(K::F5, false, false, false));
        assert!(!reload_key_action(K::F5, true, false, false));
        assert!(!reload_key_action(K::F5, false, true, false));
        assert!(!reload_key_action(K::F5, false, false, true));
        assert!(!reload_key_action(K::F4, false, false, false));
    }

    /// Delete is the key of "Delete to Recycle Bin" (ADR 0018 B4, T189): only with no modifier,
    /// in both views, and a key of no other key map.
    #[test]
    fn delete_is_the_key_of_delete_to_recycle_bin_in_both_views() {
        use egui::Key as K;
        assert!(delete_key_action(K::Delete, false, false, false));
        let modifiers = [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (false, false, true),
            (true, true, false),
            (true, false, true),
            (false, true, true),
            (true, true, true),
        ];
        for (ctrl, shift, alt) in modifiers {
            if (ctrl, shift, alt) != (false, false, false) {
                assert!(
                    !delete_key_action(K::Delete, ctrl, shift, alt),
                    "Delete with ctrl {ctrl} shift {shift} alt {alt}"
                );
            }
            // No other key map has Delete, with any modifiers.
            assert_eq!(key_action(K::Delete, ctrl, alt), None);
            assert_eq!(loupe_key_action(K::Delete, ctrl, alt), None);
            assert_eq!(grid_key_action(K::Delete, ctrl, shift, alt), None);
            assert_eq!(rating_key_action(K::Delete, ctrl, shift, alt), None);
            assert_eq!(shell_key_action(K::Delete, ctrl, shift, alt), None);
            assert_eq!(move_key_action(K::Delete, ctrl, shift, alt), None);
            assert_eq!(preview_key_action(K::Delete, ctrl, shift, alt), None);
            assert_eq!(tab_action(K::Delete, ctrl, shift, alt), None);
            assert_eq!(editor_key_action(K::Delete, ctrl, shift, alt), None);
            assert_eq!(dialog_key_action(K::Delete, ctrl, alt), None);
            assert!(!opens_import(K::Delete, ctrl, shift, alt));
        }
        // Another key is not Delete.
        assert!(!delete_key_action(K::Backspace, false, false, false));
        let delete = KeyChord {
            key: K::Delete,
            ctrl: false,
            shift: false,
            alt: false,
        };
        for view in [ViewMode::Grid, ViewMode::Loupe] {
            assert_eq!(
                command_of_key(delete, view),
                Some(Command::DeleteToRecycleBin),
                "{view:?}"
            );
            assert_eq!(
                command_of_key(
                    KeyChord {
                        shift: true,
                        ..delete
                    },
                    view
                ),
                None,
                "Shift+Delete in {view:?}"
            );
        }
    }

    /// Ctrl+E is the key of "Open in {name}" (ADR 0019 §2.2, T202): only with Ctrl and no other
    /// modifier, in both views, and a key of no other key map; E alone stays the focus marking.
    #[test]
    fn ctrl_e_is_the_key_of_open_in_in_both_views() {
        use egui::Key as K;
        assert!(open_in_key_action(K::E, true, false, false));
        assert!(!open_in_key_action(K::E, false, false, false));
        assert!(!open_in_key_action(K::E, true, true, false));
        assert!(!open_in_key_action(K::E, true, false, true));
        assert!(!open_in_key_action(K::E, false, true, false));
        assert!(!open_in_key_action(K::E, false, false, true));
        assert!(!open_in_key_action(K::D, true, false, false));
        // No other key map has Ctrl+E.
        assert_eq!(key_action(K::E, true, false), None);
        assert_eq!(loupe_key_action(K::E, true, false), None);
        assert_eq!(grid_key_action(K::E, true, false, false), None);
        assert_eq!(preview_key_action(K::E, true, false, false), None);
        assert_eq!(shell_key_action(K::E, true, false, false), None);
        assert_eq!(move_key_action(K::E, true, false, false), None);
        assert_eq!(rating_key_action(K::E, true, false, false), None);
        assert_eq!(tab_action(K::E, true, false, false), None);
        assert!(!opens_import(K::E, true, false, false));
        assert!(!delete_key_action(K::E, true, false, false));
        // E alone is still the preview's focus marking.
        assert_eq!(
            preview_key_action(K::E, false, false, false),
            Some(PreviewKey::FocusMarking)
        );
        for view in [ViewMode::Grid, ViewMode::Loupe] {
            assert_eq!(
                command_of_key(OPEN_IN_KEY, view),
                Some(Command::OpenIn(0)),
                "{view:?}"
            );
        }
        // Ctrl+E is not in the static table, so no item of it shows the key.
        assert!(
            shell::menu_items()
                .iter()
                .all(|item| item.key != Some(OPEN_IN_KEY))
        );
    }

    /// J and Shift+J are the preview's clipping keys (ADR 0017 U7b-Q5, T148): each gives its own
    /// command and never the other's, only in the preview and only with exactly those modifiers.
    #[test]
    fn j_and_shift_j_are_the_clipping_keys_of_the_preview() {
        use egui::Key as K;
        assert_eq!(
            preview_key_action(K::J, false, false, false),
            Some(PreviewKey::ClipHighlights)
        );
        assert_eq!(
            preview_key_action(K::J, false, true, false),
            Some(PreviewKey::ClipShadows)
        );
        // With Ctrl or Alt, J is not a key of the preview.
        for (ctrl, shift, alt) in [
            (true, false, false),
            (false, false, true),
            (true, true, false),
            (false, true, true),
            (true, false, true),
            (true, true, true),
        ] {
            assert_eq!(
                preview_key_action(K::J, ctrl, shift, alt),
                None,
                "ctrl {ctrl} shift {shift} alt {alt}"
            );
        }
        // J is no key of the loupe, the contact sheet, the ratings, the shell or the tabs.
        for shift in [false, true] {
            assert_eq!(key_action(K::J, false, false), None);
            assert_eq!(loupe_key_action(K::J, false, false), None);
            assert_eq!(grid_key_action(K::J, false, shift, false), None);
            assert_eq!(rating_key_action(K::J, false, shift, false), None);
            assert_eq!(shell_key_action(K::J, false, shift, false), None);
            assert_eq!(tab_action(K::J, false, shift, false), None);
        }
        // Through the key functions in the order `main.rs` asks them.
        let j = KeyChord {
            key: K::J,
            ctrl: false,
            shift: false,
            alt: false,
        };
        let shift_j = KeyChord { shift: true, ..j };
        assert_eq!(
            command_of_key(j, ViewMode::Loupe),
            Some(Command::ClipHighlights)
        );
        assert_eq!(
            command_of_key(shift_j, ViewMode::Loupe),
            Some(Command::ClipShadows)
        );
        assert_ne!(
            command_of_key(j, ViewMode::Loupe),
            Some(Command::ClipShadows)
        );
        assert_ne!(
            command_of_key(shift_j, ViewMode::Loupe),
            Some(Command::ClipHighlights)
        );
        // The marks are drawn only in the preview (U7b-Q6): nothing in the contact sheet.
        assert_eq!(command_of_key(j, ViewMode::Grid), None);
        assert_eq!(command_of_key(shift_j, ViewMode::Grid), None);
        // The loupe's other keys still give nothing with Shift.
        for key in [K::Z, K::F, K::A] {
            let chord = KeyChord { key, ..shift_j };
            assert_eq!(command_of_key(chord, ViewMode::Loupe), None, "{key:?}");
        }
        // Both are items of the menu, so the every-menu-key test covers them.
        let items = shell::menu_items();
        for (command, chord) in [
            (Command::ClipHighlights, j),
            (Command::ClipShadows, shift_j),
        ] {
            assert!(
                items
                    .iter()
                    .any(|item| item.command == command && item.key == Some(chord)),
                "{command:?}"
            );
        }
    }

    #[test]
    fn shift_r_shows_the_export_in_the_preview_only() {
        use egui::Key as K;

        let r = KeyChord {
            key: K::R,
            ctrl: false,
            shift: false,
            alt: false,
        };
        let shift_r = KeyChord { shift: true, ..r };
        assert_eq!(
            preview_key_action(K::R, false, true, false),
            Some(PreviewKey::ShowExport)
        );
        assert_eq!(
            command_of_key(shift_r, ViewMode::Loupe),
            Some(Command::ShowExport)
        );
        assert_eq!(command_of_key(shift_r, ViewMode::Grid), None);
        assert_eq!(preview_key_action(K::R, false, false, false), None);
        assert_eq!(
            command_of_key(r, ViewMode::Loupe),
            Some(Command::ToggleMode)
        );
        assert_eq!(preview_key_action(K::R, true, true, false), None);
        assert_eq!(preview_key_action(K::R, false, true, true), None);
    }

    /// C, K, Shift+K and V are the compare's keys in the preview (ADR 0017 U6-Q4, U6-Q6, U6-Q7,
    /// U6-Q11, T153): each gives its own key, only in the preview and only with exactly those
    /// modifiers; K never fires on Shift+K.
    #[test]
    fn c_k_shift_k_and_v_are_the_compare_keys_of_the_preview() {
        use egui::Key as K;
        let keys = [
            (K::C, false, PreviewKey::Compare, Command::Compare),
            (K::K, false, PreviewKey::HoldImage, Command::HoldImage),
            (K::K, true, PreviewKey::SwapImages, Command::SwapImages),
            (K::V, false, PreviewKey::AboveBelow, Command::AboveBelow),
        ];
        for (key, shift, preview_key, command) in keys {
            assert_eq!(
                preview_key_action(key, false, shift, false),
                Some(preview_key),
                "{key:?} shift {shift}"
            );
            // Through the key functions in the order `main.rs` asks them; nothing in the
            // contact sheet.
            let chord = KeyChord {
                key,
                ctrl: false,
                shift,
                alt: false,
            };
            assert_eq!(command_of_key(chord, ViewMode::Loupe), Some(command));
            assert_eq!(command_of_key(chord, ViewMode::Grid), None, "{key:?}");
            // An item of the menu, so the every-menu-key test covers it.
            assert!(
                shell::menu_items()
                    .iter()
                    .any(|item| item.command == command && item.key == Some(chord)),
                "{command:?}"
            );
        }
        // K does not fire on Shift+K, nor Shift+K on K.
        assert_ne!(
            preview_key_action(K::K, false, true, false),
            Some(PreviewKey::HoldImage)
        );
        assert_ne!(
            preview_key_action(K::K, false, false, false),
            Some(PreviewKey::SwapImages)
        );
        // With Ctrl or Alt none of them is a key of the preview.
        for key in [K::C, K::K, K::V] {
            for (ctrl, shift, alt) in [
                (true, false, false),
                (false, false, true),
                (true, true, false),
                (false, true, true),
                (true, false, true),
                (true, true, true),
            ] {
                assert_eq!(
                    preview_key_action(key, ctrl, shift, alt),
                    None,
                    "{key:?} ctrl {ctrl} shift {shift} alt {alt}"
                );
            }
        }
        assert_eq!(
            preview_key_action(K::C, false, true, false),
            Some(PreviewKey::ShowCrop)
        );
        assert_eq!(preview_key_action(K::V, false, true, false), None);
        // They are no keys of the loupe, the contact sheet, the ratings, the shell or the tabs.
        for key in [K::C, K::K, K::V] {
            assert_eq!(key_action(key, false, false), None, "{key:?}");
            assert_eq!(loupe_key_action(key, false, false), None, "{key:?}");
            for shift in [false, true] {
                assert_eq!(grid_key_action(key, false, shift, false), None);
                assert_eq!(rating_key_action(key, false, shift, false), None);
                assert_eq!(shell_key_action(key, false, shift, false), None);
                assert_eq!(tab_action(key, false, shift, false), None);
            }
        }
        // The existing preview keys are unchanged.
        for (key, shift, preview_key) in [
            (K::S, false, PreviewKey::OnlyMarked),
            (K::H, false, PreviewKey::HideParts),
            (K::I, false, PreviewKey::ToggleColumn),
            (K::J, false, PreviewKey::ClipHighlights),
            (K::J, true, PreviewKey::ClipShadows),
            (K::F11, false, PreviewKey::Nothing),
        ] {
            assert_eq!(
                preview_key_action(key, false, shift, false),
                Some(preview_key),
                "{key:?} shift {shift}"
            );
        }
        for (key, shift) in [(K::O, false), (K::I, false), (K::W, false), (K::Tab, true)] {
            assert_eq!(
                preview_key_action(key, true, shift, false),
                Some(PreviewKey::Nothing),
                "Ctrl+{key:?}"
            );
        }
        // Escape, G and Enter stay with the way back (Escape closes an open compare first, in
        // `main.rs`), and the steps, zoom keys, R and M with the loupe.
        for key in [K::Escape, K::G, K::Enter, K::ArrowRight, K::Z, K::R, K::M] {
            assert_eq!(
                preview_key_action(key, false, false, false),
                None,
                "{key:?}"
            );
        }
    }

    /// L locks the compare's zoom and position in the preview (ADR 0017 U6-Q8, T154): its own
    /// key only with no modifier, the command Lock Zoom and Position, nothing in the contact sheet.
    #[test]
    fn l_is_the_lock_key_of_the_preview() {
        use egui::Key as K;
        assert_eq!(
            preview_key_action(K::L, false, false, false),
            Some(PreviewKey::LockZoom)
        );
        let chord = KeyChord {
            key: K::L,
            ctrl: false,
            shift: false,
            alt: false,
        };
        assert_eq!(
            command_of_key(chord, ViewMode::Loupe),
            Some(Command::LockZoom)
        );
        assert_eq!(command_of_key(chord, ViewMode::Grid), None);
        // An item of the menu, so the every-menu-key test covers it.
        assert!(
            shell::menu_items()
                .iter()
                .any(|item| item.command == Command::LockZoom && item.key == Some(chord))
        );
        // With any modifier, L is no key of the preview.
        for (ctrl, shift, alt) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
            (true, true, false),
            (false, true, true),
            (true, false, true),
            (true, true, true),
        ] {
            assert_eq!(
                preview_key_action(K::L, ctrl, shift, alt),
                None,
                "ctrl {ctrl} shift {shift} alt {alt}"
            );
        }
        // L is no key of the loupe, the contact sheet, the ratings, the shell or the tabs.
        assert_eq!(key_action(K::L, false, false), None);
        assert_eq!(loupe_key_action(K::L, false, false), None);
        for shift in [false, true] {
            assert_eq!(grid_key_action(K::L, false, shift, false), None);
            assert_eq!(rating_key_action(K::L, false, shift, false), None);
            assert_eq!(shell_key_action(K::L, false, shift, false), None);
            assert_eq!(tab_action(K::L, false, shift, false), None);
        }
    }

    /// E is the preview's focus marking key (ADR 0017 §2.6, U9-Q1, T168): only with no modifier,
    /// the command Show Focus Marking, nothing in the contact sheet, and no key of another key map.
    #[test]
    fn e_is_the_focus_marking_key_of_the_preview() {
        use egui::Key as K;
        assert_eq!(
            preview_key_action(K::E, false, false, false),
            Some(PreviewKey::FocusMarking)
        );
        let chord = KeyChord {
            key: K::E,
            ctrl: false,
            shift: false,
            alt: false,
        };
        assert_eq!(
            command_of_key(chord, ViewMode::Loupe),
            Some(Command::FocusMarking)
        );
        // Nothing in the contact sheet.
        assert_eq!(command_of_key(chord, ViewMode::Grid), None);
        // An item of the menu, so the every-menu-key test covers it.
        assert!(
            shell::menu_items()
                .iter()
                .any(|item| item.command == Command::FocusMarking && item.key == Some(chord))
        );
        // Shift+E is Show Focus Point. The other modifier combinations have no preview action.
        for (ctrl, shift, alt) in [
            (true, false, false),
            (false, false, true),
            (true, true, false),
            (false, true, true),
            (true, false, true),
            (true, true, true),
        ] {
            assert_eq!(
                preview_key_action(K::E, ctrl, shift, alt),
                None,
                "ctrl {ctrl} shift {shift} alt {alt}"
            );
        }
        // E is no key of the loupe, the contact sheet, the ratings, the shell or the tabs.
        for ctrl in [false, true] {
            assert_eq!(key_action(K::E, ctrl, false), None);
            assert_eq!(loupe_key_action(K::E, ctrl, false), None);
            for shift in [false, true] {
                assert_eq!(grid_key_action(K::E, ctrl, shift, false), None);
                assert_eq!(rating_key_action(K::E, ctrl, shift, false), None);
                assert_eq!(shell_key_action(K::E, ctrl, shift, false), None);
                assert_eq!(tab_action(K::E, ctrl, shift, false), None);
            }
        }
    }

    #[test]
    fn shift_e_is_the_focus_point_key_of_the_preview() {
        let chord = KeyChord {
            key: egui::Key::E,
            ctrl: false,
            shift: true,
            alt: false,
        };
        assert_eq!(
            preview_key_action(chord.key, chord.ctrl, chord.shift, chord.alt),
            Some(PreviewKey::FocusPoint)
        );
        assert_eq!(
            command_of_key(chord, ViewMode::Loupe),
            Some(Command::FocusPoint)
        );
        assert_eq!(command_of_key(chord, ViewMode::Grid), None);
        for modified in [
            KeyChord {
                ctrl: true,
                ..chord
            },
            KeyChord { alt: true, ..chord },
        ] {
            assert_eq!(command_of_key(modified, ViewMode::Loupe), None);
        }
        assert!(
            shell::menu_items()
                .iter()
                .any(|item| item.command == Command::FocusPoint && item.key == Some(chord))
        );
    }

    #[test]
    fn shift_c_is_the_crop_key_of_the_preview() {
        let chord = KeyChord {
            key: egui::Key::C,
            ctrl: false,
            shift: true,
            alt: false,
        };
        assert_eq!(
            preview_key_action(chord.key, false, true, false),
            Some(PreviewKey::ShowCrop)
        );
        assert_eq!(
            command_of_key(chord, ViewMode::Loupe),
            Some(Command::ShowCrop)
        );
        assert_eq!(command_of_key(chord, ViewMode::Grid), None);
        assert_eq!(
            preview_key_action(chord.key, false, false, false),
            Some(PreviewKey::Compare)
        );
    }

    /// D is the preview's fine details key (ADR 0027 W2-Q4, T314): only with no modifier, the
    /// command Show Fine Details, nothing in the contact sheet.
    #[test]
    fn d_is_the_fine_details_key_of_the_preview() {
        use egui::Key as K;
        assert_eq!(
            preview_key_action(K::D, false, false, false),
            Some(PreviewKey::FineDetails)
        );
        let chord = KeyChord {
            key: K::D,
            ctrl: false,
            shift: false,
            alt: false,
        };
        assert_eq!(
            command_of_key(chord, ViewMode::Loupe),
            Some(Command::FineDetails)
        );
        assert_eq!(command_of_key(chord, ViewMode::Grid), None);
        assert!(
            shell::menu_items()
                .iter()
                .any(|item| item.command == Command::FineDetails && item.key == Some(chord))
        );
        // Ctrl+D, Shift+D and Alt+D are neither the preview's key nor the command.
        for (ctrl, shift, alt) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            assert_eq!(
                preview_key_action(K::D, ctrl, shift, alt),
                None,
                "ctrl {ctrl} shift {shift} alt {alt}"
            );
            let chord = KeyChord {
                key: K::D,
                ctrl,
                shift,
                alt,
            };
            assert_ne!(
                command_of_key(chord, ViewMode::Loupe),
                Some(Command::FineDetails),
                "ctrl {ctrl} shift {shift} alt {alt}"
            );
        }
    }

    /// U is the preview's sharpening key and Backspace its reset of the adjustments (ADR 0027
    /// W3-Q5, W3-Q8, T318): only with no modifier, the commands Show Sharpening and Reset
    /// Adjustments, nothing in the contact sheet.
    #[test]
    fn u_is_sharpening_and_backspace_the_reset_of_the_preview() {
        use egui::Key as K;
        for (key, preview_key, command) in [
            (K::U, PreviewKey::Sharpening, Command::Sharpening),
            (
                K::Backspace,
                PreviewKey::ResetAdjustments,
                Command::ResetAdjustments,
            ),
        ] {
            assert_eq!(
                preview_key_action(key, false, false, false),
                Some(preview_key)
            );
            let chord = KeyChord {
                key,
                ctrl: false,
                shift: false,
                alt: false,
            };
            assert_eq!(command_of_key(chord, ViewMode::Loupe), Some(command));
            assert_eq!(command_of_key(chord, ViewMode::Grid), None);
            assert!(
                shell::menu_items()
                    .iter()
                    .any(|item| item.command == command && item.key == Some(chord))
            );
        }
        // Ctrl+U, Shift+U, Alt+U and Ctrl+Backspace are neither the preview's keys nor the
        // commands.
        for (key, ctrl, shift, alt) in [
            (K::U, true, false, false),
            (K::U, false, true, false),
            (K::U, false, false, true),
            (K::Backspace, true, false, false),
        ] {
            assert_eq!(
                preview_key_action(key, ctrl, shift, alt),
                None,
                "{key:?} ctrl {ctrl} shift {shift} alt {alt}"
            );
            let chord = KeyChord {
                key,
                ctrl,
                shift,
                alt,
            };
            for view in [ViewMode::Loupe, ViewMode::Grid] {
                let command = command_of_key(chord, view);
                assert_ne!(command, Some(Command::Sharpening), "{chord:?}");
                assert_ne!(command, Some(Command::ResetAdjustments), "{chord:?}");
            }
        }
    }

    #[test]
    fn exposure_shadows_and_channel_require_the_exact_preview_chords() {
        use egui::Key as K;
        for (key, ctrl, shift, alt, preview, command) in [
            (
                K::O,
                false,
                false,
                false,
                Some(PreviewKey::Shadows),
                Some(Command::Shadows),
            ),
            (
                K::ArrowUp,
                true,
                false,
                false,
                Some(PreviewKey::ExposureBrighter),
                Some(Command::ExposureBrighter),
            ),
            (
                K::ArrowDown,
                true,
                false,
                false,
                Some(PreviewKey::ExposureDarker),
                Some(Command::ExposureDarker),
            ),
            (
                K::Backspace,
                false,
                true,
                false,
                Some(PreviewKey::ResetExposure),
                Some(Command::ResetExposure),
            ),
            (
                K::B,
                false,
                false,
                false,
                Some(PreviewKey::AutoExposure),
                Some(Command::AutoExposure),
            ),
            (
                K::B,
                false,
                true,
                false,
                Some(PreviewKey::CameraBrightness),
                Some(Command::CameraBrightness),
            ),
            (
                K::N,
                false,
                false,
                false,
                Some(PreviewKey::NextChannel),
                Some(Command::NextChannel),
            ),
            (
                K::N,
                false,
                true,
                false,
                Some(PreviewKey::PreviousChannel),
                Some(Command::PreviousChannel),
            ),
            (K::N, true, false, false, None, None),
            (K::N, false, false, true, None, None),
            (K::N, true, true, false, None, None),
            (K::ArrowUp, true, false, true, None, None),
            (K::ArrowUp, true, true, false, None, None),
            (K::B, false, false, true, None, None),
            (K::B, true, false, false, None, None),
        ] {
            let chord = KeyChord {
                key,
                ctrl,
                shift,
                alt,
            };
            assert_eq!(
                preview_key_action(key, ctrl, shift, alt),
                preview,
                "{chord:?}"
            );
            assert_eq!(command_of_key(chord, ViewMode::Loupe), command, "{chord:?}");
            assert_eq!(command_of_key(chord, ViewMode::Grid), None, "{chord:?}");
        }
    }

    #[test]
    fn white_balance_uses_plain_w_in_the_preview_and_keeps_ctrl_w() {
        use egui::Key::W;
        let chord = KeyChord {
            key: W,
            ctrl: false,
            shift: false,
            alt: false,
        };
        assert_eq!(
            preview_key_action(W, false, false, false),
            Some(PreviewKey::AutoWhiteBalance)
        );
        assert_eq!(
            command_of_key(chord, ViewMode::Loupe),
            Some(Command::AutoWhiteBalance)
        );
        assert_eq!(command_of_key(chord, ViewMode::Grid), None);
        assert_eq!(
            preview_key_action(W, true, false, false),
            Some(PreviewKey::Nothing)
        );
        assert_eq!(
            command_of_key(
                KeyChord {
                    ctrl: true,
                    ..chord
                },
                ViewMode::Grid
            ),
            Some(Command::CloseTab)
        );
    }

    #[test]
    fn shift_w_starts_pick_gray_only_in_the_preview() {
        let chord = KeyChord {
            key: egui::Key::W,
            ctrl: false,
            shift: true,
            alt: false,
        };
        assert_eq!(
            preview_key_action(chord.key, chord.ctrl, chord.shift, chord.alt),
            Some(PreviewKey::PickGray)
        );
        assert_eq!(
            command_of_key(chord, ViewMode::Loupe),
            Some(Command::PickGray)
        );
        assert_eq!(command_of_key(chord, ViewMode::Grid), None);
    }

    #[test]
    fn the_preview_keys_are_s_h_and_i_and_the_shell_keys_do_nothing() {
        use egui::Key as K;
        assert_eq!(
            preview_key_action(K::S, false, false, false),
            Some(PreviewKey::OnlyMarked)
        );
        assert_eq!(
            preview_key_action(K::H, false, false, false),
            Some(PreviewKey::HideParts)
        );
        assert_eq!(
            preview_key_action(K::I, false, false, false),
            Some(PreviewKey::ToggleColumn)
        );
        // Ctrl+O, Ctrl+I, Ctrl+W, Ctrl+Tab, Ctrl+Shift+Tab and F11 give nothing in the preview.
        for (key, ctrl, shift) in [
            (K::O, true, false),
            (K::I, true, false),
            (K::W, true, false),
            (K::Tab, true, false),
            (K::Tab, true, true),
            (K::F11, false, false),
        ] {
            assert_eq!(
                preview_key_action(key, ctrl, shift, false),
                Some(PreviewKey::Nothing),
                "{key:?} ctrl {ctrl} shift {shift}"
            );
        }
        // S, H and I with a modifier are not the preview's (Ctrl+I is taken as nothing above).
        for (ctrl, shift, alt) in [
            (false, true, false),
            (false, false, true),
            (true, true, false),
        ] {
            assert_eq!(preview_key_action(K::S, ctrl, shift, alt), None);
            assert_eq!(preview_key_action(K::H, ctrl, shift, alt), None);
        }
        // The loupe's keys, the ratings, M, R and the way back stay with their own key maps.
        for key in [
            K::ArrowRight,
            K::ArrowLeft,
            K::PageDown,
            K::Home,
            K::End,
            K::Z,
            K::F,
            K::Plus,
            K::Minus,
            K::A,
            K::R,
            K::M,
            K::Num3,
            K::X,
            K::Escape,
            K::G,
            K::Enter,
        ] {
            assert_eq!(
                preview_key_action(key, false, false, false),
                None,
                "{key:?}"
            );
        }
        // S is no other key of the loupe or of the ratings.
        assert_eq!(key_action(K::S, false, false), None);
        assert_eq!(rating_key_action(K::S, false, false, false), None);
    }
}
