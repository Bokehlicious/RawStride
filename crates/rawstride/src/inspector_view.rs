//! The inspector's drawing (ADR 0017 §2.1): the file name and the sections Info, Edits, Metadata,
//! All Camera Data, Histogram and Location for the current image. The preview's column draws some
//! of the same sections.

use std::path::Path;

use eframe::egui;
use rawstride::filter_values::ImagePosition;
use rawstride::map_draw::{StreetMap, location_map_height, location_map_point};
use rawstride::{
    CatalogDetails, ColumnState, Command, HISTOGRAM_BINS, HistogramPanel, HistogramText, Language,
    PanelText, ProfileMatch, ShellSettings, ShellText, Tab, Tabs, Theme, UNSUPPORTED_TEXT,
    command_text, histogram_text, info_panel, label_column_width, location_coordinates,
    location_line, location_section_text, location_source_text, missing_image_text,
    no_position_text, offline_folder_text, offline_image_text, palette, panel_text,
    position_unreadable_text, property_label, shell_text, volume_not_connected_text,
};
use rawstride_metadata::{PositionOrigin, position_origin, supports_rating};

use crate::camera_data::{CameraAnswer, CameraDataView, copy_text, shown_groups};
use crate::camera_data_text::{CameraDataText, camera_data_text};
use crate::inspector::{ExifInspector, ExifShown, exif_rows, exif_state_text};
use crate::inspector_text::{InspectorText, exif_label, file_time_text, inspector_text};
use crate::metadata::{InspectorState, MetadataCache};
use crate::{
    BandSection, PANEL_ROW_SPACING, RemoveButton, SetOnMapButton, column_note, draw_library_band,
    image_name, with_field_border,
};

/// The inspector's contents (ADR 0017 §2.1, T110): the file name of the current image (wrapped,
/// never cut), then Info, Edits (ADR 0029 §2.3.1, T416) while a profile is active, Metadata,
/// All Camera Data (ADR 0023 A2, T371), Histogram (§2.6, U7-Q7, T142) and Location (ADR 0028
/// L4, T583), open or collapsed as `shell` says. An image on a disk not connected shows only
/// Edits and Location (L4-Q9). Every text comes from `inspector_text.rs`, `info_panel.rs`
/// (`panel_text`, `info_panel`), `camera_data_text.rs`, `preview_text.rs` (`histogram_text`),
/// `location_text.rs`, `map_text.rs` or `UNSUPPORTED_TEXT`, or is data. Returns which section
/// headers were clicked.
#[allow(clippy::too_many_arguments)] // shared data and the inspector's interaction state
pub(crate) fn draw_inspector(
    ui: &mut egui::Ui,
    image: Option<&Path>,
    tab: Option<&Tab>,
    cwd: Option<&Path>,
    shell: &ShellSettings,
    exif: &ExifInspector,
    metadata: &MetadataCache,
    edits: Option<&[ProfileMatch]>,
    histogram: &HistogramPanel,
    camera_view: &mut CameraDataView,
    street: &mut StreetMap<'_>,
    remove: RemoveButton,
    set_on_map_enabled: bool,
    search_took_key: &mut bool,
    has_focus: &mut bool,
    commands: &mut Vec<Command>,
) -> [bool; 6] {
    let Some(path) = image else {
        column_note(ui, &inspector_text(&InspectorText::NoImage));
        return [false; 6];
    };
    let offline = draw_image_column_heading(ui, tab, path, cwd);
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
        (
            BandSection::InspectorLocation,
            shell.inspector_location,
            location_section_text(),
        ),
    ]
    .map(|(section, state, title)| {
        let is_edits = matches!(section, BandSection::InspectorEdits);
        let shown_offline = is_edits || matches!(section, BandSection::InspectorLocation);
        if (is_edits && edits.is_none()) || (offline && !shown_offline) {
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
                BandSection::InspectorLocation => {
                    draw_location_section(
                        ui,
                        image_location(metadata, tab, path),
                        shell.theme,
                        street,
                        remove,
                        SetOnMapButton {
                            supports_metadata: supports_rating(path),
                            offline,
                            enabled: set_on_map_enabled,
                        },
                        commands,
                    );
                }
                _ => {}
            }
            ui.add_space(PANEL_ROW_SPACING);
        }
        band.toggled
    })
}

pub(crate) fn image_location(
    metadata: &MetadataCache,
    tab: Option<&Tab>,
    path: &Path,
) -> LocationState {
    let catalog = tab
        .filter(|tab| tab.files.is_offline(path))
        .map(|tab| tab.image_position(path));
    location_state(metadata.inspector_state(path), catalog)
}

/// What the Location section shows for the current image (ADR 0028 L4, §2.2, T583), apart from
/// how it is drawn; T584 uses it outside the drawing as well.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LocationState {
    /// A position, in signed decimal degrees and metres; `origin` is `None` for the catalog's
    /// coordinates of an offline image.
    Position {
        latitude: f64,
        longitude: f64,
        altitude: Option<f64>,
        origin: Option<PositionOrigin>,
    },
    /// No position, or a file type without metadata support (L4-Q7).
    NoPosition,
    /// The inspector's read has not answered yet.
    Reading,
    /// The read failed, or a position could not be read.
    Unreadable,
}

/// The Location section's state from the inspector's metadata read (§2.7, L4-Q1) or, for an
/// image on a disk not connected, `catalog`: the catalog's position, `tab.filter_values`'s, which
/// is used instead of the read (L4-Q9).
pub(crate) fn location_state(
    read: InspectorState<'_>,
    catalog: Option<ImagePosition>,
) -> LocationState {
    if let Some(position) = catalog {
        return match position {
            ImagePosition::At {
                latitude,
                longitude,
            } => LocationState::Position {
                latitude,
                longitude,
                altitude: None,
                origin: None,
            },
            ImagePosition::None | ImagePosition::Unknown => LocationState::NoPosition,
            ImagePosition::Unreadable => LocationState::Unreadable,
        };
    }
    let read = match read {
        InspectorState::Unsupported => return LocationState::NoPosition,
        InspectorState::Loading => return LocationState::Reading,
        InspectorState::Error(_) => return LocationState::Unreadable,
        InspectorState::Ready(read) => read,
    };
    let metadata = &read.reconciled.metadata;
    let Some(position) = metadata.position() else {
        return LocationState::NoPosition;
    };
    // The read's validation should never let text through that is not a number.
    let number = |text: &str| {
        text.trim()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
    };
    let altitude = match position.altitude.as_deref() {
        None => Some(None),
        Some(text) => number(text).map(Some),
    };
    match (
        number(&position.latitude),
        number(&position.longitude),
        altitude,
    ) {
        (Some(latitude), Some(longitude), Some(altitude)) => LocationState::Position {
            latitude,
            longitude,
            altitude,
            origin: position_origin(metadata),
        },
        _ => LocationState::Unreadable,
    }
}

/// The Location section above its buttons (ADR 0028 L4, §4.8). While reading, the status
/// reserves space for the map, a single line of coordinates and the source.
pub(crate) fn draw_location_details(
    ui: &mut egui::Ui,
    state: LocationState,
    theme: Theme,
    street: &mut StreetMap<'_>,
) -> bool {
    let mut map_clicked = false;
    match state {
        LocationState::Position {
            latitude,
            longitude,
            altitude,
            origin,
        } => {
            if let Some(point) = location_map_point(latitude, longitude) {
                let width = ui.available_width();
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(width, location_map_height(width)),
                    egui::Sense::click(),
                );
                map_clicked = response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked();
                street.paint_location(ui, rect, point, theme);
            }
            ui.add(egui::Label::new(location_line(latitude, longitude, altitude)).wrap());
            if let Some(origin) = origin {
                column_note(ui, location_source_text(origin));
            }
        }
        LocationState::NoPosition => {
            ui.add(egui::Label::new(no_position_text()).wrap());
        }
        LocationState::Reading => {
            use egui::emath::GuiRounding as _;

            let width = ui.available_width();
            let row = ui
                .text_style_height(&egui::TextStyle::Body)
                .round_to_pixels(ui.pixels_per_point());
            let height = location_map_height(width) + 2.0 * (row + ui.spacing().item_spacing.y);
            ui.allocate_ui(egui::vec2(width, height), |ui| {
                ui.set_min_size(egui::vec2(width, height));
                ui.add(egui::Label::new(panel_text(&PanelText::Loading)).wrap());
            });
        }
        LocationState::Unreadable => {
            ui.add(egui::Label::new(position_unreadable_text()).wrap());
        }
    }
    map_clicked
}

/// Draws the Location section in the inspector and the preview. The map and Show on Map
/// button both open the large map at the image's position. Remove Position follows Copy while a
/// position is shown (ADR 0028 L5, T594), enabled and greyed as `remove` says. Set on Map… comes
/// first while the section shows No position for a file type with metadata support (L5-Q5,
/// T595), greyed as `set_on_map` says, with the hover text of a disk not connected.
pub(crate) fn draw_location_section(
    ui: &mut egui::Ui,
    state: LocationState,
    theme: Theme,
    street: &mut StreetMap<'_>,
    remove: RemoveButton,
    set_on_map: SetOnMapButton,
    commands: &mut Vec<Command>,
) -> bool {
    let map_clicked = draw_location_details(ui, state, theme, street);
    let coordinates = match state {
        LocationState::Position {
            latitude,
            longitude,
            ..
        } => Some((latitude, longitude)),
        _ => None,
    };
    let show_set_on_map =
        matches!(state, LocationState::NoPosition) && set_on_map.supports_metadata;
    let (set, show, copy, removed) = ui
        .horizontal_wrapped(|ui| {
            let set = show_set_on_map && {
                let button = ui.add_enabled(
                    set_on_map.enabled && !set_on_map.offline,
                    egui::Button::new(command_text(Command::SetOnMap)),
                );
                if set_on_map.offline {
                    button.on_disabled_hover_text(volume_not_connected_text())
                } else {
                    button.on_hover_text(shell_text(ShellText::SetOnMapHover))
                }
                .clicked()
            };
            let show = ui
                .add_enabled(
                    coordinates.is_some(),
                    egui::Button::new(command_text(Command::ShowOnMap)),
                )
                .on_hover_text(shell_text(ShellText::ShowOnMapHover))
                .clicked();
            let copy = ui
                .add_enabled(
                    coordinates.is_some(),
                    egui::Button::new(shell_text(ShellText::CopyPosition)),
                )
                .on_hover_text(shell_text(ShellText::CopyPositionHover))
                .clicked();
            let removed = coordinates.is_some() && {
                let button = ui.add_enabled(
                    remove.enabled,
                    egui::Button::new(command_text(Command::RemovePosition)),
                );
                match remove.hover {
                    Some(hover) => button.on_disabled_hover_text(hover),
                    None => button,
                }
                .clicked()
            };
            (set, show, copy, removed)
        })
        .inner;
    if copy && let Some((latitude, longitude)) = coordinates {
        ui.ctx()
            .copy_text(location_coordinates(latitude, longitude));
    }
    if set {
        commands.push(Command::SetOnMap);
    }
    if show || map_clicked {
        commands.push(Command::ShowOnMap);
    }
    if removed {
        commands.push(Command::RemovePosition);
    }
    set || show || map_clicked || copy || removed
}

fn catalog_folder<'a>(tab: &Tab, image: &'a Path) -> Option<std::borrow::Cow<'a, str>> {
    if tab.files.is_offline(image) {
        let file = tab.files.catalog_identity_of(image)?;
        let disk = tab
            .catalog
            .as_ref()?
            .disk_names
            .get(file.volume_key)
            .map_or(file.volume_key, String::as_str);
        return Some(offline_folder_text(disk, file.folder).into());
    }
    image.parent().map(Path::to_string_lossy)
}

pub(crate) fn catalog_image_missing(tab: Option<&Tab>, cwd: Option<&Path>, path: &Path) -> bool {
    let Some(tab) = tab else { return false };
    let Some(search) = &tab.catalog else {
        return false;
    };
    if tab.files.is_offline(path) {
        return false;
    }
    if search.missing.is_empty() || tab.files.contains(path) {
        return search.missing.contains(path);
    }
    let mut matches = Tabs::matching_file(cwd, path);
    search.missing.iter().any(|file| matches(file))
}

/// Draws the heading shared by the inspector and preview column. An offline image has
/// only the values already in the catalog.
pub(crate) fn draw_image_column_heading(
    ui: &mut egui::Ui,
    tab: Option<&Tab>,
    path: &Path,
    cwd: Option<&Path>,
) -> bool {
    let folder = tab
        .filter(|tab| tab.catalog.is_some())
        .and_then(|tab| catalog_folder(tab, path));
    let missing = catalog_image_missing(tab, cwd, path);
    draw_inspector_heading(ui, path, folder.as_deref(), missing);
    let Some((search, kind)) = tab.and_then(|tab| {
        let search = tab.catalog.as_ref()?;
        Some((search, search.offline_kind(&tab.files, path)?))
    }) else {
        return false;
    };
    column_note(ui, offline_image_text(kind));
    if let Some(file) = search.details.get(path) {
        draw_offline_catalog_rows(ui, file);
    }
    true
}

fn draw_offline_catalog_rows(ui: &mut egui::Ui, file: &CatalogDetails) {
    let rating = file.rating.stars.map(|stars| stars.to_string());
    let rating_label = property_label("xmp:Rating", Language::En);
    let label_label = property_label("xmp:Label", Language::En);
    let taken = exif_rows(
        &rawstride_raw::ImageInfo::default(),
        file.xmp_capture_time.as_deref(),
    );
    let rows = rating
        .as_deref()
        .map(|value| (rating_label.as_str(), value, None))
        .into_iter()
        .chain(
            file.rating
                .label
                .as_deref()
                .filter(|value| !value.is_empty())
                .map(|value| (label_label.as_str(), value, None)),
        )
        .chain(taken.iter().map(|row| {
            (
                exif_label(row.label),
                row.value.as_str(),
                row.tooltip.as_deref(),
            )
        }))
        .collect::<Vec<_>>();
    if !rows.is_empty() {
        draw_label_value_rows(ui, &rows);
    }
}

fn draw_inspector_heading(ui: &mut egui::Ui, path: &Path, folder: Option<&str>, missing: bool) {
    let file_name = image_name(path);
    let missing_text = missing.then(|| missing_image_text(&file_name));
    ui.add(egui::Label::new(egui::RichText::new(file_name).strong()).wrap());
    if let Some(text) = missing_text {
        ui.add(
            egui::Label::new(egui::RichText::new(text).color(ui.visuals().error_fg_color)).wrap(),
        );
    }
    ui.add_space(PANEL_ROW_SPACING);
    if let Some(folder) = folder {
        let label = inspector_text(&InspectorText::Folder);
        draw_label_value_rows(ui, &[(label.as_str(), folder, None)]);
    }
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
pub(crate) fn draw_camera_data(
    ui: &mut egui::Ui,
    answer: Option<&CameraAnswer>,
    view: &mut CameraDataView,
    search_id: &str,
    search_took_key: &mut bool,
) -> bool {
    let content = ui.scope(|ui| match answer {
        None => {
            let text = camera_data_text(&CameraDataText::Reading);
            if let Some(height) = view.last_height {
                let size = egui::vec2(ui.available_width(), height);
                ui.allocate_ui(size, |ui| {
                    ui.set_min_size(size);
                    column_note(ui, &text);
                });
            } else {
                column_note(ui, &text);
            }
            false
        }
        Some(CameraAnswer::Failed(reason)) => {
            let text = CameraDataText::ReadError(reason.clone());
            ui.add(egui::Label::new(camera_data_text(&text)).wrap());
            false
        }
        Some(CameraAnswer::Read(data)) => {
            draw_camera_data_rows(ui, data, view, search_id, search_took_key)
        }
    });
    if answer.is_some() {
        view.last_height = Some(content.response.rect.height());
    }
    content.inner
}

fn draw_camera_data_rows(
    ui: &mut egui::Ui,
    data: &rawstride_metadata::CameraData,
    view: &mut CameraDataView,
    search_id: &str,
    search_took_key: &mut bool,
) -> bool {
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
pub(crate) fn draw_histogram(ui: &mut egui::Ui, panel: &HistogramPanel) {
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
pub(crate) fn draw_label_value_rows<'a>(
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
pub(crate) fn draw_exif_rows(ui: &mut egui::Ui, shown: &ExifShown<'_>) {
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
