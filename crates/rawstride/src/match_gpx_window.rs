//! The Match GPX Track window (ADR 0028 L7): the images and what they hold. It writes nothing.

use rawstride::match_gpx::{ImageList, MatchGpx};
use rawstride::{
    MatchGpxWindowText as Text, match_gpx_images_text, match_gpx_list_text,
    match_gpx_not_written_text, match_gpx_reading_text, match_gpx_window_text,
};
use rawstride_metadata::TimeAndPositionRead;

use crate::{PANEL_ROW_SPACING, WINDOW_POLL_INTERVAL, with_field_border};

pub(crate) struct MatchGpxWindow {
    gpx: MatchGpx,
    /// The images' metadata is still being read.
    reading: bool,
    focus_cancel: bool,
}

impl MatchGpxWindow {
    pub fn new(gpx: MatchGpx) -> Self {
        Self {
            gpx,
            reading: true,
            focus_cancel: true,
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

    /// Whether the window is to be closed. Escape closes an open list before the window.
    pub fn draw(&mut self, ctx: &egui::Context) -> bool {
        if self.reading {
            // The worker's answers wake nobody.
            ctx.request_repaint_after(WINDOW_POLL_INTERVAL);
        }
        let focus_cancel = std::mem::take(&mut self.focus_cancel);
        let screen = ctx.content_rect();
        let modal = egui::Modal::new(egui::Id::unique("match-gpx-track")).show(ctx, |ui| {
            // A fixed width: the window does not change with the lines that come and go.
            ui.set_width((screen.width() * 0.9).min(540.0));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.heading(match_gpx_window_text(Text::Title));
            egui::ScrollArea::vertical()
                .max_height(screen.height() * 0.75)
                .show(ui, |ui| self.draw_images(ui));
            ui.add_space(PANEL_ROW_SPACING);
            // A fixed id: the lines above would change an automatic one, and the button would
            // lose the focus.
            let cancel = ui
                .scope_builder(
                    egui::UiBuilder::new().scope_id(egui::Id::unique("match-gpx-track-cancel")),
                    |ui| ui.button(match_gpx_window_text(Text::Cancel)),
                )
                .inner;
            if focus_cancel {
                cancel.request_focus();
            }
            cancel.clicked()
        });
        modal.inner || modal.should_close()
    }

    fn draw_images(&mut self, ui: &mut egui::Ui) {
        let marked = self.gpx.list_len(ImageList::Marked);
        let shown = self.gpx.list_len(ImageList::Shown);
        if marked == 0 {
            ui.label(match_gpx_images_text(shown));
        } else {
            let mut choices = self.gpx.choices();
            ui.horizontal_wrapped(|ui| {
                for (list, count) in [(ImageList::Marked, marked), (ImageList::Shown, shown)] {
                    with_field_border(ui, |ui| {
                        ui.radio_value(&mut choices.list, list, match_gpx_list_text(list, count))
                    });
                }
            });
            self.gpx.set_choices(choices);
        }
        let counts = self.gpx.result().counts;
        if let Some(text) = match_gpx_reading_text(counts) {
            ui.label(text);
        }
        for (&reason, &count) in &counts.not_written {
            if let Some(text) = match_gpx_not_written_text(reason, count) {
                ui.label(text);
            }
        }
    }
}
