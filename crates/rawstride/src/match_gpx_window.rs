//! The Match GPX Track window (ADR 0028 L7): the GPX files, the images, the choices and how many
//! images get a position, with the tracks and those images on a map. It writes nothing.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rawstride::computer_zone::OffsetAt;
use rawstride::map_draw::{
    StreetMap, map_controls, map_controls_room, open_copyright_page, paint_image_pins, paint_track,
};
use rawstride::match_gpx::{ImageList, LONGEST_GAP_MINUTES, MatchGpx, ZoneChoice, typed_gap};
use rawstride::match_gpx_map::GpxMap;
use rawstride::{
    CaptureWindowText, MatchGpxWindowText as Text, Theme, capture_window_text,
    match_gpx_count_lines, match_gpx_file_names, match_gpx_file_text, match_gpx_images_text,
    match_gpx_list_text, match_gpx_reading_text, match_gpx_window_text, match_gpx_write_text,
    match_gpx_zone_text, parse_zone, zone_error_text,
};
use rawstride_metadata::TimeAndPositionRead;

use crate::{
    PANEL_ROW_SPACING, WINDOW_POLL_INTERVAL, button_row, button_row_height, with_field_border,
};

/// The window's width, and the part of the program window's that it takes at most (L7-Q34).
const WIDTH: f32 = 900.0;
const LARGEST_PART_OF_WIDTH: f32 = 0.9;
/// The part of the program window's height that the window takes at most.
const LARGEST_PART_OF_HEIGHT: f32 = 0.95;
/// The map's part of the program window's height, and its least height (L7-Q33).
const MAP_PART_OF_HEIGHT: f32 = 0.36;
const LEAST_MAP_HEIGHT: f32 = 200.0;

/// What the user asks the program for.
pub(crate) enum Request {
    Close,
    /// Add…: the file dialog is opened when the window has been drawn.
    ChooseFiles,
}

/// What the window's map is drawn with.
pub(crate) struct MapLook<'a> {
    pub street: StreetMap<'a>,
    pub max_zoom: f64,
    pub theme: Theme,
}

pub(crate) struct MatchGpxWindow {
    gpx: MatchGpx,
    map: GpxMap,
    /// The map was there when the window was last drawn.
    map_shown: bool,
    /// The window's size when it was last drawn.
    size: egui::Vec2,
    /// The computer's zone, for the files' times.
    offset_at: OffsetAt,
    /// The text of the zone's field, kept while the field is hidden.
    zone: String,
    /// The images' metadata is still being read.
    reading: bool,
    focus_cancel: bool,
    /// The last frame, by egui's number, whose clicks and Escape were made in the file dialog's
    /// time.
    dialog_input_until: Option<u64>,
    /// The wheel's movement, which egui spreads over several frames, began in the file dialog's
    /// time.
    dialog_wheel: bool,
}

impl MatchGpxWindow {
    pub fn new(gpx: MatchGpx, offset_at: OffsetAt) -> Self {
        Self {
            gpx,
            map: GpxMap::default(),
            map_shown: false,
            size: egui::Vec2::ZERO,
            offset_at,
            zone: String::new(),
            reading: true,
            focus_cancel: true,
            dialog_input_until: None,
            dialog_wheel: false,
        }
    }

    pub fn shows_map(&self) -> bool {
        self.map_shown
    }

    /// What the metadata read has given since the last frame, and whether no more comes.
    pub fn take_in(&mut self, results: Vec<TimeAndPositionRead>, ended: bool) {
        self.gpx.add_read(results);
        if ended && self.reading {
            self.gpx.end_read();
            self.reading = false;
        }
    }

    /// The files chosen in the file dialog, by their absolute paths.
    pub fn add_files(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            self.gpx.add_file(path);
        }
    }

    /// The file dialog has just been closed. It held the interface's thread but not the program's
    /// window, so clicks and keys from that time come all at once in the next frame.
    pub fn dialog_closed(&mut self, ctx: &egui::Context) {
        self.dialog_input_until = Some(ctx.cumulative_frame_nr() + 1);
        ctx.request_repaint();
    }

    /// Whether this frame's clicks and keys are from the file dialog's time. A click that began
    /// then lasts until its button is released.
    fn has_dialog_input(&mut self, ctx: &egui::Context) -> bool {
        let frame = ctx.cumulative_frame_nr();
        let from_dialog = self.dialog_input_until.is_some_and(|until| frame <= until);
        if from_dialog && ctx.input(|input| input.pointer.any_down()) {
            self.dialog_input_until = Some(frame + 1);
        }
        from_dialog
    }

    /// Escape closes an open list before the window.
    pub fn draw(&mut self, ctx: &egui::Context, mut look: MapLook) -> Option<Request> {
        if self.reading {
            // The worker's answers wake nobody.
            ctx.request_repaint_after(WINDOW_POLL_INTERVAL);
        }
        let from_dialog = self.has_dialog_input(ctx);
        self.dialog_wheel &= ctx.input(|input| input.is_scrolling());
        self.dialog_wheel |= from_dialog && ctx.input(|input| input.is_scrolling());
        // The answers taken in can show the zone's field, and with it bring its text into use.
        let files_zone = self.update_zone();
        let focus_cancel = std::mem::take(&mut self.focus_cancel);
        let screen = ctx.content_rect();
        let modal = egui::Modal::new(egui::Id::unique("match-gpx-track")).show(ctx, |ui| {
            // A fixed width: the window does not change with the lines that come and go.
            let frame = egui::Frame::popup(ui.style()).total_margin().sum();
            ui.set_width((screen.width() * LARGEST_PART_OF_WIDTH).min(WIDTH) - frame.x);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.heading(match_gpx_window_text(Text::Title));
            // The buttons below are always seen. Without the least height the area would only grow
            // a little in each frame.
            let above = ui.cursor().top() - ui.min_rect().top();
            let below = ui.spacing().item_spacing.y + PANEL_ROW_SPACING + button_row_height(ui);
            let room = screen.height() * LARGEST_PART_OF_HEIGHT - frame.y - above - below;
            let ((add, remove), write) = egui::ScrollArea::vertical()
                .max_height(room.max(0.0))
                .min_scrolled_height(room.max(0.0))
                .show(ui, |ui| {
                    let asked = self.draw_files(ui, files_zone);
                    ui.add_space(PANEL_ROW_SPACING);
                    // A fixed id: the files' rows would change those of the choices, which would
                    // lose the focus.
                    fixed_scope(ui, "match-gpx-track-images", |ui| {
                        self.draw_images(ui, from_dialog)
                    });
                    self.draw_choices(ui, from_dialog);
                    if self.update_zone() != files_zone {
                        // The files' times are drawn already.
                        ctx.request_repaint();
                    }
                    // The map, the counts and the button are all from this one result: another
                    // call could take in a file's answer between them.
                    let result = self.gpx.result();
                    let has_track = self.map.take_in(&result);
                    let lines = match_gpx_count_lines(
                        result.counts,
                        result.without_tracks,
                        result.calculating,
                    );
                    let write = match_gpx_write_text(result.counts);
                    let height = (screen.height() * MAP_PART_OF_HEIGHT).max(LEAST_MAP_HEIGHT);
                    self.draw_map(ui, has_track, height, from_dialog, &mut look);
                    ui.add_space(PANEL_ROW_SPACING);
                    for line in lines {
                        ui.label(line);
                    }
                    (asked, write)
                })
                .inner;
            ui.add_space(PANEL_ROW_SPACING);
            let cancel = fixed_scope(ui, "match-gpx-track-cancel", |ui| {
                button_row(ui, true, |ui| {
                    ui.add_enabled(false, egui::Button::new(write));
                    ui.button(match_gpx_window_text(Text::Cancel))
                })
            });
            if focus_cancel {
                cancel.request_focus();
            }
            (cancel.clicked(), add, remove)
        });
        let size = modal.response.rect.size();
        if self.size != size {
            // It is drawn in its right place first in the next frame.
            self.size = size;
            ctx.request_repaint();
        }
        // Asked in every frame: it also takes the Escape away.
        let close = modal.should_close();
        let (cancel, add, remove) = modal.inner;
        if from_dialog {
            return None;
        }
        if let Some(path) = remove {
            self.gpx.remove_file(&path);
            ctx.request_repaint();
        }
        if cancel || close {
            Some(Request::Close)
        } else {
            add.then_some(Request::ChooseFiles)
        }
    }

    /// Brings the zone in use up to date with its field and with the images that need one.
    fn update_zone(&mut self) -> ZoneChoice {
        let without_zone = self.gpx.result().counts.without_zone;
        let mut choices = self.gpx.choices();
        choices.zone = ZoneChoice::from_field(&self.zone, without_zone);
        self.gpx.set_choices(choices);
        choices.zone
    }

    /// Whether Add… was clicked, and the file to take away. The times are shown in `zone`.
    fn draw_files(&mut self, ui: &mut egui::Ui, zone: ZoneChoice) -> (bool, Option<PathBuf>) {
        let add = fixed_scope(ui, "match-gpx-track-files", |ui| {
            button_row(ui, true, |ui| {
                ui.label(match_gpx_window_text(Text::Files));
                ui.button(match_gpx_window_text(Text::Add)).clicked()
            })
        });
        let mut remove = None;
        let files = self.gpx.files();
        let paths: Vec<&Path> = files.iter().map(|file| file.path.as_path()).collect();
        for (file, name) in files.iter().zip(match_gpx_file_names(&paths)) {
            // The number and not the path: a debug build of egui keeps what an id is made from.
            fixed_scope(ui, ("match-gpx-track-file", file.id()), |ui| {
                button_row(ui, true, |ui| {
                    ui.label(name);
                    if ui.button(match_gpx_window_text(Text::Remove)).clicked() {
                        remove = Some(file.path.clone());
                    }
                    let offset_at = |moment| zone.offset_at(moment, &self.offset_at);
                    ui.label(match_gpx_file_text(&file.state, offset_at));
                });
            });
        }
        (add, remove)
    }

    /// A click `from_dialog` leaves the choice of images as it is.
    fn draw_images(&mut self, ui: &mut egui::Ui, from_dialog: bool) {
        let marked = self.gpx.list_len(ImageList::Marked);
        let shown = self.gpx.list_len(ImageList::Shown);
        if marked == 0 {
            ui.label(match_gpx_images_text(shown));
        } else {
            let mut choices = self.gpx.choices();
            let mut clicked = None;
            ui.horizontal_wrapped(|ui| {
                for (list, count) in [(ImageList::Marked, marked), (ImageList::Shown, shown)] {
                    let radio = with_field_border(ui, |ui| {
                        ui.radio(choices.list == list, match_gpx_list_text(list, count))
                    });
                    if radio.clicked() {
                        clicked = Some(list);
                    }
                }
            });
            if let Some(list) = clicked.filter(|_| !from_dialog) {
                choices.list = list;
                self.gpx.set_choices(choices);
            }
        }
        if let Some(text) = match_gpx_reading_text(self.gpx.result().counts) {
            ui.label(text);
        }
    }

    /// The zone, the longest gap and the two boxes. They are drawn from copies: input `from_dialog`
    /// leaves the choices as they are.
    fn draw_choices(&mut self, ui: &mut egui::Ui, from_dialog: bool) {
        let without_zone = self.gpx.result().counts.without_zone;
        let mut zone = self.zone.clone();
        let mut choices = self.gpx.choices();
        if without_zone > 0 {
            fixed_scope(ui, "match-gpx-track-zone", |ui| {
                button_row(ui, true, |ui| {
                    let label = ui.label(match_gpx_zone_text(without_zone));
                    with_field_border(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut zone)
                                .desired_width(170.0)
                                .hint_text(capture_window_text(CaptureWindowText::ZoneHint)),
                        )
                    })
                    .labelled_by(label.id);
                    if let Err(error) = parse_zone(&zone) {
                        ui.label(zone_error_text(&error));
                    }
                });
            });
        }
        let mut minutes = choices.longest_gap.as_secs() / 60;
        fixed_scope(ui, "match-gpx-track-gap", |ui| {
            button_row(ui, true, |ui| {
                let label = ui.label(match_gpx_window_text(Text::LongestGap));
                with_field_border(ui, |ui| {
                    ui.add(
                        egui::DragValue::new(&mut minutes)
                            .range(LONGEST_GAP_MINUTES)
                            .custom_parser(typed_gap)
                            .suffix(match_gpx_window_text(Text::LongestGapSuffix)),
                    )
                })
                .labelled_by(label.id);
            });
        });
        choices.longest_gap = Duration::from_secs(minutes * 60);
        for (id, ticked, text) in [
            (
                "match-gpx-track-keep",
                &mut choices.keep_positions,
                Text::KeepPositions,
            ),
            (
                "match-gpx-track-altitude",
                &mut choices.write_altitude,
                Text::IncludeAltitude,
            ),
        ] {
            fixed_scope(ui, id, |ui| {
                with_field_border(ui, |ui| ui.checkbox(ticked, match_gpx_window_text(text)));
            });
        }
        if !from_dialog {
            self.zone = zone;
            self.gpx.set_choices(choices);
        } else if zone != self.zone || choices != self.gpx.choices() {
            // This frame shows what was not kept.
            ui.ctx().request_repaint();
        }
    }

    /// The map with the tracks and the images, `shown` only while there is a track. Input
    /// `from_dialog` leaves it as it is.
    fn draw_map(
        &mut self,
        ui: &mut egui::Ui,
        shown: bool,
        height: f32,
        from_dialog: bool,
        look: &mut MapLook,
    ) {
        if self.map_shown != shown {
            // The street map's tiles are asked for from the next frame on.
            self.map_shown = shown;
            ui.ctx().request_repaint();
        }
        if !shown {
            return;
        }
        ui.add_space(PANEL_ROW_SPACING);
        fixed_scope(ui, "match-gpx-track-map", |ui| {
            let (id, rect) = ui.allocate_space(egui::vec2(ui.available_width(), height));
            let (width, height) = (f64::from(rect.width()), f64::from(rect.height()));
            self.map.set_left_room(map_controls_room(ui).into());
            let Some(view) = self.map.view(width, height, look.max_zoom) else {
                return;
            };
            let mut changed = view;
            // Not `Sense::drag()`, which takes the focus.
            let response = ui.interact(rect, id, egui::Sense::DRAG);
            if ui.rect_contains_pointer(rect)
                && let Some(pointer) = ui.ctx().pointer_hover_pos()
            {
                // Taken from the list around the map in any case.
                let wheel = ui.input_mut(|input| std::mem::take(&mut input.smooth_scroll_delta).y);
                if wheel != 0.0 && !self.dialog_wheel {
                    let at = pointer - rect.min;
                    let zoom = changed.zoom + f64::from(wheel) / 100.0;
                    changed.zoom_at(zoom, [f64::from(at.x), f64::from(at.y)]);
                }
            }
            if response.dragged_by(egui::PointerButton::Primary) && !from_dialog {
                let by = response.drag_delta();
                changed.pan_by(f64::from(by.x), f64::from(by.y));
            }

            let drawn = changed;
            let painter = ui.painter_at(rect);
            let tiles = look.street.paint_window(&painter, rect, drawn, look.theme);
            let longest_gap = self.gpx.choices().longest_gap;
            paint_track(&painter, rect, &self.map.pieces(longest_gap, &drawn));
            // They take no input: it goes to the map under them.
            paint_image_pins(&painter, rect, &self.map.pins(&drawn), look.theme);
            let (show_all, _) = map_controls(ui, rect, true, &mut changed);
            let link = look.street.window_notes(ui, rect, &tiles, look.theme);
            if from_dialog {
                return;
            }
            if link {
                open_copyright_page(look.street.open_web_page);
            }
            if show_all {
                self.map.show_all();
            } else if changed != view {
                self.map.keep(&changed);
            }
            if show_all || changed != drawn {
                // The buttons change the next frame's view.
                ui.ctx().request_repaint();
            }
        });
    }

    #[cfg(test)]
    pub fn map(&self) -> &GpxMap {
        &self.map
    }

    #[cfg(test)]
    pub fn size(&self) -> egui::Vec2 {
        self.size
    }

    /// The positions of the images to be written, and which of them are to be checked.
    #[cfg(test)]
    pub fn places(&mut self) -> Vec<(rawstride_map::LatLon, bool)> {
        let images = self.gpx.result().to_write();
        images.map(|i| (i.position, i.in_clock_change)).collect()
    }

    /// The altitudes of the images to be written, which the window does not show.
    #[cfg(test)]
    pub fn altitudes(&mut self) -> Vec<Option<f64>> {
        let result = self.gpx.result();
        result.to_write().map(|image| image.altitude).collect()
    }
}

/// Draws with ids that do not depend on what is drawn before: lines come and go in this window, and
/// a button or a choice whose id changes loses the focus.
fn fixed_scope<R>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let fixed = egui::UiBuilder::new().scope_id(egui::Id::unique(id));
    ui.scope_builder(fixed, add).inner
}
