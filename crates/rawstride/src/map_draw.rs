//! Painting and pointer controls for the Map view (ADR 0028 L3).

use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, pos2, vec2};
use rawstride_map::{ClusterIndex, Layer, MapData, MapView, Scene, built_in, scene};

use crate::Theme;
use crate::map_text::{
    show_all_places_hover, show_all_places_text, zoom_in_hover, zoom_in_text, zoom_out_hover,
    zoom_out_text,
};
use crate::shell_text::map_cluster_count_text;

#[derive(Debug)]
pub struct MapColours {
    pub sea: Color32,
    pub land: Color32,
    pub lake: Color32,
    pub coast: Color32,
    pub border: Color32,
    pub label: Color32,
    pub halo: Color32,
    pub ring: Color32,
}

pub const fn map_colours(theme: Theme) -> MapColours {
    match theme {
        Theme::Dark => MapColours {
            sea: Color32::from_rgb(0x1b, 0x23, 0x29),
            land: Color32::from_rgb(0x33, 0x37, 0x2f),
            lake: Color32::from_rgb(0x1b, 0x23, 0x29),
            coast: Color32::from_rgb(0x6b, 0x76, 0x80),
            border: Color32::from_rgb(0x7d, 0x74, 0x60),
            label: Color32::from_gray(0xd2),
            halo: Color32::from_gray(0x1b),
            ring: Color32::from_gray(0xf0),
        },
        Theme::Light => MapColours {
            sea: Color32::from_rgb(0xcd, 0xdd, 0xe5),
            land: Color32::from_rgb(0xf1, 0xef, 0xe8),
            lake: Color32::from_rgb(0xcd, 0xdd, 0xe5),
            coast: Color32::from_rgb(0x8a, 0x9a, 0xa3),
            border: Color32::from_rgb(0xa8, 0x98, 0x7a),
            label: Color32::from_gray(0x30),
            halo: Color32::from_gray(0xf8),
            ring: Color32::from_gray(0x20),
        },
    }
}

impl MapColours {
    fn layer(&self, layer: Layer) -> Color32 {
        match layer {
            Layer::Land => self.land,
            Layer::Lake => self.lake,
            Layer::Coast | Layer::Shore => self.coast,
            Layer::Border => self.border,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum MapPinStyle {
    Plain,
    Marked,
    Current,
}

impl MapPinStyle {
    fn colours(self) -> (Color32, Color32) {
        match self {
            Self::Plain => (Color32::from_gray(0xf4), Color32::from_gray(0x20)),
            Self::Marked => (Color32::from_rgb(0x1f, 0x5f, 0xd0), Color32::WHITE),
            Self::Current => (
                Color32::from_rgb(0xf0, 0xc0, 0x40),
                Color32::from_gray(0x10),
            ),
        }
    }

    fn radius(self, count: u32) -> f32 {
        let radius = match count {
            1 => 7.0,
            2..10 => 12.0,
            10..100 => 15.0,
            _ => 18.0,
        };
        radius
            + if matches!(self, Self::Current) {
                3.0
            } else {
                0.0
            }
    }
}

const LABEL_SIZE: f32 = 12.0;
const PIN_MARGIN: f64 = 20.0;

#[derive(Debug, PartialEq)]
struct SceneKey {
    view: MapView,
    theme: Theme,
    pixels_per_point: f32,
}

#[derive(Debug)]
pub struct MapBackground {
    data: Option<MapData<'static>>,
    scene: Option<(SceneKey, Scene)>,
}

impl MapBackground {
    pub fn load() -> Self {
        let data = built_in()
            .inspect_err(|error| eprintln!("Map background: {error}"))
            .ok();
        Self { data, scene: None }
    }

    pub fn paint(
        &mut self,
        painter: &Painter,
        full: Rect,
        rect: Rect,
        view: MapView,
        theme: Theme,
    ) {
        let colours = map_colours(theme);
        painter.rect_filled(full, 0.0, colours.sea);
        let Some(data) = &self.data else {
            return;
        };
        let key = SceneKey {
            view,
            theme,
            pixels_per_point: painter.pixels_per_point(),
        };
        if self.scene.as_ref().is_none_or(|(cached, _)| *cached != key) {
            let measure = |text: &str| {
                let size = painter
                    .layout_no_wrap(
                        text.to_owned(),
                        FontId::proportional(LABEL_SIZE),
                        colours.label,
                    )
                    .size();
                [size.x, size.y]
            };
            self.scene = Some((key, scene(data, &view, &measure)));
        }
        let Some((_, scene)) = &self.scene else {
            return;
        };
        let pos = |[x, y]: [f32; 2]| rect.min + vec2(x, y);
        for fill in &scene.fills {
            let mut mesh = Mesh {
                indices: fill.indices.clone(),
                ..Mesh::default()
            };
            let colour = colours.layer(fill.layer);
            mesh.vertices.reserve(fill.vertices.len());
            for &point in &fill.vertices {
                mesh.colored_vertex(pos(point), colour);
            }
            painter.add(Shape::mesh(mesh));
        }
        for line in &scene.lines {
            painter.add(Shape::line(
                line.points.iter().copied().map(pos).collect(),
                Stroke::new(1.0, colours.layer(line.layer)),
            ));
        }
        for label in &scene.labels {
            paint_map_text(
                painter,
                pos(label.text_min),
                Align2::LEFT_TOP,
                &label.name,
                LABEL_SIZE,
                &colours,
            );
        }
    }
}

pub fn paint_map_text(
    painter: &Painter,
    anchor: Pos2,
    align: Align2,
    text: &str,
    size: f32,
    colours: &MapColours,
) {
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(size), colours.label);
    let pos = align.anchor_size(anchor, galley.size()).min;
    for offset in [
        vec2(-1.0, 0.0),
        vec2(1.0, 0.0),
        vec2(0.0, -1.0),
        vec2(0.0, 1.0),
    ] {
        painter.galley_with_override_text_color(pos + offset, galley.clone(), colours.halo);
    }
    painter.galley(pos, galley, colours.label);
}

pub fn paint_pins(
    painter: &Painter,
    rect: Rect,
    view: MapView,
    index: &ClusterIndex,
    ring: Color32,
) {
    let min = view.to_world_point([-PIN_MARGIN, -PIN_MARGIN]);
    let max = view.to_world_point([view.width + PIN_MARGIN, view.height + PIN_MARGIN]);
    for pin in index.query(view.zoom, min, max) {
        let [x, y] = view.to_screen(pin.position);
        let pos = pos2(rect.min.x + x as f32, rect.min.y + y as f32);
        let style = MapPinStyle::Plain;
        let (fill, text) = style.colours();
        painter.circle(pos, style.radius(pin.count), fill, Stroke::new(2.0, ring));
        if pin.count > 1 {
            painter.text(
                pos,
                Align2::CENTER_CENTER,
                map_cluster_count_text(pin.count),
                FontId::proportional(LABEL_SIZE),
                text,
            );
        }
    }
}

/// Updates the drawn view for pointer input, and reports a click on Show All.
pub fn map_controls(ui: &mut Ui, rect: Rect, enabled: bool, view: &mut MapView) -> bool {
    let id = ui.make_persistent_id("map");
    let response = ui.interact(rect, id, egui::Sense::drag());
    if enabled {
        if let Some(pointer) = response.hover_pos() {
            let zoom = f64::from(ui.input(|input| input.smooth_scroll_delta.y)) / 100.0;
            if zoom != 0.0 {
                let at = pointer - rect.min;
                view.zoom_at(view.zoom + zoom, [f64::from(at.x), f64::from(at.y)]);
            }
        }
        if response.dragged_by(egui::PointerButton::Primary) {
            let delta = response.drag_delta();
            view.pan_by(f64::from(delta.x), f64::from(delta.y));
        }
    }
    let mut controls = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("map-controls")
            .max_rect(Rect::from_min_max(rect.min + vec2(8.0, 8.0), rect.max))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    controls.set_clip_rect(ui.clip_rect().intersect(rect));
    controls
        .add_enabled_ui(enabled, |ui| {
            for (text, hover, step) in [
                (zoom_in_text(), zoom_in_hover(), 1.0),
                (zoom_out_text(), zoom_out_hover(), -1.0),
            ] {
                if ui.button(text).on_hover_text(hover).clicked() {
                    view.zoom_at(view.zoom + step, [view.width / 2.0, view.height / 2.0]);
                }
            }
            ui.button(show_all_places_text())
                .on_hover_text(show_all_places_hover())
                .clicked()
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NON_TEXT_CONTRAST, TEXT_CONTRAST, THEMES, contrast_ratio};

    #[test]
    fn map_labels_and_pins_have_contrast_in_both_themes() {
        for theme in THEMES {
            let colours = map_colours(theme);
            for background in [colours.land, colours.sea] {
                assert!(contrast_ratio(colours.label, background) >= TEXT_CONTRAST);
                assert!(contrast_ratio(colours.ring, background) >= NON_TEXT_CONTRAST);
            }
        }
        for style in [
            MapPinStyle::Plain,
            MapPinStyle::Marked,
            MapPinStyle::Current,
        ] {
            let (fill, text) = style.colours();
            assert!(contrast_ratio(fill, text) >= TEXT_CONTRAST);
        }
        for style in [MapPinStyle::Plain, MapPinStyle::Current] {
            assert!(
                contrast_ratio(MapPinStyle::Marked.colours().0, style.colours().0)
                    >= NON_TEXT_CONTRAST
            );
        }
    }
}
