//! Painting and pointer controls for the Map view (ADR 0028 L3).

use std::collections::HashSet;
use std::path::Path;

use egui::{
    Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Response, Shape, Stroke, Ui, pos2, vec2,
};
use rawstride_map::{
    ClusterItem, LatLon, Layer, MAX_LATITUDE, MapData, MapView, SOURCE_A_MAX_ZOOM, Scene,
    WorldPoint, built_in, scene, to_world,
};

use crate::map_text::{
    has_position_text, no_position_text, show_all_places_hover, show_all_places_text,
    zoom_in_hover, zoom_in_text, zoom_out_hover, zoom_out_text,
};
use crate::shell_text::map_cluster_count_text;
use crate::thumb_buttons::{ThumbButton, button_rect};
use crate::{BuiltClusters, Tab, Theme, image_area};

/// Paint a position mark inset from the image square's lower right corner.
pub fn paint_position_mark(
    painter: &Painter,
    image: Rect,
    response: &Response,
    has_position: bool,
) {
    let centre = button_rect(image, ThumbButton::Preview).right_bottom() - vec2(6.0, 6.0);
    painter.circle_filled(centre, 6.0, image_area::THUMB_BUTTON_DISC);
    if has_position {
        painter.circle_filled(centre, 4.0, Color32::from_rgb(0x4c, 0xb0, 0x70));
    } else {
        painter.circle_stroke(centre, 4.0, Stroke::new(1.5, image_area::TEXT));
    }
    if response
        .hover_pos()
        .is_some_and(|point| point.distance(centre) <= 6.0)
    {
        response.clone().on_hover_text(if has_position {
            has_position_text()
        } else {
            no_position_text()
        });
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapPinStyle {
    Plain,
    Marked,
    Current,
}

#[derive(Debug)]
pub struct PinSelection<'a> {
    current: Option<&'a Path>,
    marked: HashSet<&'a Path>,
}

impl<'a> PinSelection<'a> {
    pub fn from_tab(tab: &'a Tab) -> Self {
        let current = tab.position().and_then(|_| tab.files.get(tab.current));
        let marked = tab
            .visible
            .iter()
            .filter(|&&index| tab.selection.is_marked(index))
            .filter_map(|&index| tab.files.get(index).map(|path| path.as_path()))
            .collect();
        Self {
            current: current.map(|path| path.as_path()),
            marked,
        }
    }

    fn style(&self, built: &BuiltClusters, pin: ClusterItem) -> (MapPinStyle, bool) {
        let mut current = false;
        let mut marked = false;
        for path in built
            .index
            .members(pin.key)
            .into_iter()
            .filter_map(|index| built.pins.get(index as usize).map(|pin| pin.path.as_path()))
        {
            current |= self.current == Some(path);
            marked |= self.marked.contains(path);
        }
        let style = if current {
            MapPinStyle::Current
        } else if marked {
            MapPinStyle::Marked
        } else {
            MapPinStyle::Plain
        };
        (style, marked)
    }
}

fn outer_ring(style: MapPinStyle, marked: bool, theme: Theme) -> Option<Stroke> {
    (style == MapPinStyle::Current && marked).then(|| {
        let colour = match theme {
            Theme::Dark => image_area::MARKED,
            Theme::Light => MapPinStyle::Marked.colours().0,
        };
        Stroke::new(2.0, colour)
    })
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

fn drawn_pins(
    rect: Rect,
    view: MapView,
    built: &BuiltClusters,
) -> impl DoubleEndedIterator<Item = (ClusterItem, Pos2)> {
    let min = view.to_world_point([-PIN_MARGIN, -PIN_MARGIN]);
    let max = view.to_world_point([view.width + PIN_MARGIN, view.height + PIN_MARGIN]);
    built
        .index
        .query(view.zoom, min, max)
        .into_iter()
        .map(move |pin| {
            let [x, y] = view.to_screen(pin.position);
            (pin, pos2(rect.min.x + x as f32, rect.min.y + y as f32))
        })
}

pub fn hit_pin(
    rect: Rect,
    view: MapView,
    built: &BuiltClusters,
    selection: &PinSelection<'_>,
    pointer: Pos2,
) -> Option<ClusterItem> {
    drawn_pins(rect, view, built).rev().find_map(|(pin, pos)| {
        let distance = pos.distance(pointer);
        if distance > MapPinStyle::Current.radius(pin.count) + 2.0 {
            return None;
        }
        let (style, _) = selection.style(built, pin);
        (distance <= style.radius(pin.count) + 2.0).then_some(pin)
    })
}

pub fn paint_pins(
    painter: &Painter,
    rect: Rect,
    view: MapView,
    built: &BuiltClusters,
    selection: &PinSelection<'_>,
    theme: Theme,
) {
    let ring = map_colours(theme).ring;
    for (pin, pos) in drawn_pins(rect, view, built) {
        let (style, marked) = selection.style(built, pin);
        let (fill, text) = style.colours();
        let radius = style.radius(pin.count);
        if let Some(outer) = outer_ring(style, marked, theme) {
            painter.circle_stroke(pos, radius + 2.0, outer);
        }
        painter.circle(pos, radius, fill, Stroke::new(2.0, ring));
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

/// The zoom of the inspector's small map (ADR 0028 L4-Q2).
pub const LOCATION_ZOOM: f64 = 10.0;

/// Where the inspector's small map puts a position; `None` for one the map cannot place, beyond
/// about 85° latitude (T583).
pub fn location_map_point(latitude: f64, longitude: f64) -> Option<WorldPoint> {
    // `to_world` would place such a latitude on the map's edge; a value that is no number is
    // refused there.
    if latitude.abs() > MAX_LATITUDE {
        return None;
    }
    to_world(LatLon {
        lat: latitude,
        lon: longitude,
    })
}

/// The small map's height: two thirds of its width (T583).
pub fn location_map_height(width: f32) -> f32 {
    width * 2.0 / 3.0
}

/// Paints the inspector's small map in `rect` (ADR 0028 L4-Q2, T583): the Map view's background
/// at zoom 10 centred on `point`, and one pin drawn as the Map view's current image. The pin is
/// drawn where the view puts the point, so it stays right when the view is clamped at the
/// world's edges. Without the background's data the map is the sea with the pin.
pub fn paint_location_map(
    painter: &Painter,
    rect: Rect,
    background: &mut MapBackground,
    point: WorldPoint,
    theme: Theme,
) {
    let colours = map_colours(theme);
    let Some(mut view) = MapView::new(
        f64::from(rect.width()),
        f64::from(rect.height()),
        SOURCE_A_MAX_ZOOM.max(LOCATION_ZOOM),
    ) else {
        painter.rect_filled(rect, 0.0, colours.sea);
        return;
    };
    view.centre = point;
    view.zoom_at(LOCATION_ZOOM, [view.width / 2.0, view.height / 2.0]);
    background.paint(painter, rect, rect, view, theme);
    let [x, y] = view.to_screen(point);
    let style = MapPinStyle::Current;
    painter.circle(
        pos2(rect.min.x + x as f32, rect.min.y + y as f32),
        style.radius(1),
        style.colours().0,
        Stroke::new(2.0, colours.ring),
    );
}

/// Updates the view for a wheel or drag and returns the map surface's click response.
pub fn map_pointer(ui: &mut Ui, rect: Rect, enabled: bool, view: &mut MapView) -> Response {
    let id = ui.make_persistent_id("map");
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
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
    response
}

/// Draws the controls above the map and reports a click on Show All.
pub fn map_controls(ui: &mut Ui, rect: Rect, enabled: bool, view: &mut MapView) -> bool {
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
    use crate::{MapPin, NON_TEXT_CONTRAST, TEXT_CONTRAST, THEMES, contrast_ratio};
    use rawstride_map::{ClusterIndex, WorldPoint};

    fn clusters(positions: &[WorldPoint]) -> BuiltClusters {
        BuiltClusters {
            index: ClusterIndex::build(positions, &|| false).unwrap(),
            pins: positions
                .iter()
                .enumerate()
                .map(|(index, &point)| MapPin {
                    point,
                    path: format!("{index}.jpg").into(),
                })
                .collect(),
        }
    }

    #[test]
    fn hit_testing_uses_the_topmost_circle_and_the_current_radius() {
        let view = MapView::new(256.0, 256.0, 12.0).unwrap();
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(256.0, 256.0));
        let left = WorldPoint { x: 0.4, y: 0.5 };
        let right = WorldPoint {
            x: left.x + 41.0 / 256.0,
            y: left.y,
        };
        let mut points = vec![left; 100];
        points.extend([right; 100]);
        let built = clusters(&points);
        let selection = PinSelection {
            current: Some(Path::new("0.jpg")),
            marked: HashSet::new(),
        };
        let pins: Vec<_> = drawn_pins(rect, view, &built).collect();
        let [(first, left), (last, right)] = pins.as_slice() else {
            panic!("expected two drawn clusters");
        };
        let hit = |pos| hit_pin(rect, view, &built, &selection, pos).map(|pin| pin.key);
        assert_eq!(hit(*left + vec2(22.0, 0.0)), Some(last.key));
        assert_eq!(hit(*right + vec2(19.9, 0.0)), Some(last.key));
        assert_eq!(hit(*right + vec2(20.1, 0.0)), None);
        assert_eq!(hit(*left + vec2(-22.9, 0.0)), Some(first.key));
        assert_eq!(hit(*left + vec2(-23.1, 0.0)), None);
    }

    #[test]
    fn current_overrides_marked_fill_and_only_a_marked_current_pin_has_the_outer_ring() {
        let built = clusters(&[
            WorldPoint { x: 0.1, y: 0.5 },
            WorldPoint { x: 0.1, y: 0.5 },
            WorldPoint { x: 0.5, y: 0.5 },
            WorldPoint { x: 0.9, y: 0.5 },
        ]);
        let view = MapView::new(256.0, 256.0, 12.0).unwrap();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(256.0, 256.0));
        let selection = PinSelection {
            current: Some(Path::new("0.jpg")),
            marked: [Path::new("1.jpg"), Path::new("2.jpg")].into(),
        };
        let styles: Vec<_> = drawn_pins(rect, view, &built)
            .map(|(pin, _)| selection.style(&built, pin))
            .collect();
        assert_eq!(
            styles,
            [
                (MapPinStyle::Current, true),
                (MapPinStyle::Marked, true),
                (MapPinStyle::Plain, false),
            ]
        );
        for theme in THEMES {
            let ring = outer_ring(styles[0].0, styles[0].1, theme).unwrap();
            assert_eq!(ring.width, 2.0);
            assert_eq!(
                ring.color,
                match theme {
                    Theme::Dark => image_area::MARKED,
                    Theme::Light => MapPinStyle::Marked.colours().0,
                }
            );
            let colours = map_colours(theme);
            for background in [colours.land, colours.sea] {
                assert!(contrast_ratio(ring.color, background) >= NON_TEXT_CONTRAST);
            }
            for (style, marked) in [(MapPinStyle::Current, false), styles[1], styles[2]] {
                assert!(outer_ring(style, marked, theme).is_none());
            }
        }
    }

    /// The circles of one painted small map, for a position in a 240 × 160 rectangle.
    fn location_map_circles(
        latitude: f64,
        longitude: f64,
        theme: Theme,
    ) -> (Rect, Vec<egui::epaint::CircleShape>, Vec<Color32>) {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(pos2(30.0, 50.0), vec2(240.0, location_map_height(240.0)));
        let point = location_map_point(latitude, longitude).unwrap();
        let mut background = MapBackground {
            data: None,
            scene: None,
        };
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint_location_map(&ui.painter_at(rect), rect, &mut background, point, theme);
        });
        output.textures_delta.clear();
        let mut circles = Vec::new();
        let mut fills = Vec::new();
        for clipped in output.shapes {
            match clipped.shape {
                Shape::Circle(circle) => circles.push(circle),
                Shape::Rect(filled) if filled.rect == rect => fills.push(filled.fill),
                _ => {}
            }
        }
        (rect, circles, fills)
    }

    #[test]
    fn the_small_maps_pin_is_in_its_middle_in_the_current_colours_with_the_ring() {
        assert_eq!(location_map_height(240.0), 160.0);
        for theme in THEMES {
            let (rect, circles, fills) = location_map_circles(59.3293, 18.0686, theme);
            // Without the background's data the map is the sea with the pin.
            assert_eq!(fills, [map_colours(theme).sea]);
            let [pin] = circles.as_slice() else {
                panic!("expected one pin, got {circles:?}");
            };
            assert!(pin.center.distance(rect.center()) < 0.01, "{pin:?}");
            assert_eq!(pin.radius, MapPinStyle::Current.radius(1));
            assert_eq!(pin.fill, MapPinStyle::Current.colours().0);
            assert_eq!(pin.stroke, Stroke::new(2.0, map_colours(theme).ring));
        }
    }

    #[test]
    fn the_small_maps_pin_follows_a_view_clamped_at_the_worlds_edge() {
        for theme in THEMES {
            let (rect, circles, _) = location_map_circles(0.0, 179.9999, theme);
            let [pin] = circles.as_slice() else {
                panic!("expected one pin, got {circles:?}");
            };
            assert!(pin.center.x > rect.center().x + 50.0, "{pin:?}");
            assert!(rect.contains(pin.center), "{pin:?}");
            assert!((pin.center.y - rect.center().y).abs() < 0.01, "{pin:?}");
        }
    }

    #[test]
    fn the_small_map_places_no_position_beyond_its_latitudes() {
        assert!(location_map_point(85.0, 10.0).is_some());
        assert!(location_map_point(-85.0, 10.0).is_some());
        assert!(location_map_point(0.0, 0.0).is_some());
        assert!(location_map_point(85.2, 10.0).is_none());
        assert!(location_map_point(-89.0, 10.0).is_none());
        assert!(location_map_point(f64::NAN, 10.0).is_none());
        assert!(location_map_point(10.0, 181.0).is_none());
    }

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
