//! The Match GPX Track window (ADR 0028 L7): the GPX files, the images and what they hold. It
//! writes nothing.

use std::path::{Path, PathBuf};

use rawstride::computer_zone::OffsetAt;
use rawstride::match_gpx::{ImageList, MatchGpx};
use rawstride::{
    MatchGpxWindowText as Text, match_gpx_file_names, match_gpx_file_text, match_gpx_images_text,
    match_gpx_list_text, match_gpx_not_written_text, match_gpx_reading_text, match_gpx_window_text,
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
    /// The zone that the files' times are shown in.
    offset_at: OffsetAt,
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
        let focus_cancel = std::mem::take(&mut self.focus_cancel);
        let screen = ctx.content_rect();
        let modal = egui::Modal::new(egui::Id::unique("match-gpx-track")).show(ctx, |ui| {
            // A fixed width: the window does not change with the lines that come and go.
            ui.set_width((screen.width() * 0.9).min(540.0));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.heading(match_gpx_window_text(Text::Title));
            let (add, remove) = egui::ScrollArea::vertical()
                .max_height(screen.height() * 0.75)
                .show(ui, |ui| {
                    let asked = self.draw_files(ui);
                    ui.add_space(PANEL_ROW_SPACING);
                    // A fixed id: the files' rows would change those of the choices, which would
                    // lose the focus.
                    fixed_scope(ui, "match-gpx-track-images", |ui| {
                        self.draw_images(ui, from_dialog)
                    });
                    asked
                })
                .inner;
            ui.add_space(PANEL_ROW_SPACING);
            let cancel = fixed_scope(ui, "match-gpx-track-cancel", |ui| {
                ui.button(match_gpx_window_text(Text::Cancel))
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

    /// Whether Add… was clicked, and the file to take away.
    fn draw_files(&mut self, ui: &mut egui::Ui) -> (bool, Option<PathBuf>) {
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
                    ui.label(match_gpx_file_text(&file.state, &self.offset_at));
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
        let result = self.gpx.result();
        let counts = result.counts;
        if let Some(text) = match_gpx_reading_text(counts) {
            ui.label(text);
        }
        for (&reason, &count) in &counts.not_written {
            if let Some(text) = match_gpx_not_written_text(reason, count) {
                ui.label(text);
            }
        }
        if result.without_tracks {
            ui.label(match_gpx_window_text(Text::NoTrack));
        } else if result.calculating {
            ui.label(match_gpx_window_text(Text::Calculating));
        }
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
