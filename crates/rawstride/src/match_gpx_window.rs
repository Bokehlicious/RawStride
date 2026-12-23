//! The Match GPX Track window (ADR 0028 L7): the GPX files, the images, the choices and how many
//! images get a position. It writes nothing.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rawstride::computer_zone::OffsetAt;
use rawstride::match_gpx::{ImageList, LONGEST_GAP_MINUTES, MatchGpx, ZoneChoice, typed_gap};
use rawstride::{
    CaptureWindowText, MatchGpxWindowText as Text, capture_window_text, match_gpx_count_lines,
    match_gpx_file_names, match_gpx_file_text, match_gpx_images_text, match_gpx_list_text,
    match_gpx_reading_text, match_gpx_window_text, match_gpx_write_text, match_gpx_zone_text,
    parse_zone, zone_error_text,
};
use rawstride_metadata::TimeAndPositionRead;

use crate::{PANEL_ROW_SPACING, WINDOW_POLL_INTERVAL, button_row, with_field_border};

/// What the user asks the program for.
pub(crate) enum Request {
    Close,
    /// Add…: the file dialog is opened when the window has been drawn.
    ChooseFiles,
}

pub(crate) struct MatchGpxWindow {
    gpx: MatchGpx,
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
}

impl MatchGpxWindow {
    pub fn new(gpx: MatchGpx, offset_at: OffsetAt) -> Self {
        Self {
            gpx,
            offset_at,
            zone: String::new(),
            reading: true,
            focus_cancel: true,
            dialog_input_until: None,
        }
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
    pub fn draw(&mut self, ctx: &egui::Context) -> Option<Request> {
        if self.reading {
            // The worker's answers wake nobody.
            ctx.request_repaint_after(WINDOW_POLL_INTERVAL);
        }
        let from_dialog = self.has_dialog_input(ctx);
        // The answers taken in can show the zone's field, and with it bring its text into use.
        let files_zone = self.update_zone();
        let focus_cancel = std::mem::take(&mut self.focus_cancel);
        let screen = ctx.content_rect();
        let modal = egui::Modal::new(egui::Id::unique("match-gpx-track")).show(ctx, |ui| {
            // A fixed width: the window does not change with the lines that come and go.
            ui.set_width((screen.width() * 0.9).min(540.0));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.heading(match_gpx_window_text(Text::Title));
            let ((add, remove), write) = egui::ScrollArea::vertical()
                .max_height(screen.height() * 0.75)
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
                    ui.add_space(PANEL_ROW_SPACING);
                    (asked, self.draw_counts(ui))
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

    /// The lines of the counts. Gives the text of the button that writes, from the same result.
    fn draw_counts(&mut self, ui: &mut egui::Ui) -> String {
        let result = self.gpx.result();
        for line in match_gpx_count_lines(result.counts, result.without_tracks, result.calculating)
        {
            ui.label(line);
        }
        match_gpx_write_text(result.counts)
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
