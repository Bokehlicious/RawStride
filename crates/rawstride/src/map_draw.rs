//! Painting and pointer controls for the Map view (ADR 0028 L3), and the street map's tiles
//! drawn over the built-in map (L9, §2.7).

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Response, Shape, Stroke, Ui, pos2, vec2,
};
use rawstride_map::{
    ClusterIndex, ClusterItem, LatLon, Layer, MAX_LATITUDE, MapData, MapView, SOURCE_A_MAX_ZOOM,
    Scene, TileId, TileSource, TileTheme, WorldPoint, built_in, scene, tile_zoom, tiles_in_view,
    to_world,
};

use crate::map_text::{
    COPYRIGHT_PAGE_ADDRESS, copyright_page_hover, has_position_text, map_tiles_failed_text,
    no_position_text, show_all_places_hover, show_all_places_text, zoom_in_hover, zoom_in_text,
    zoom_out_hover, zoom_out_text,
};
use crate::map_tiles::{MapTiles, TileAnswer, TileImage, TileStatus, TileUse};
use crate::match_gpx_map::{ImagePin, TRACK_WIDTH, TrackPiece};
use crate::shell::SMALL_TEXT_SIZE;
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
        // The map is light in both themes (ADR 0028 L9-Q13): the dark theme's `sea`, `land`,
        // `lake`, `coast`, `border` and `halo` are the light theme's with each RGB channel
        // multiplied by 0.88 and rounded, so that it does not glare; `label` and `ring` are the
        // light theme's.
        Theme::Dark => MapColours {
            sea: Color32::from_rgb(0xb4, 0xc2, 0xca),
            land: Color32::from_rgb(0xd4, 0xd2, 0xcc),
            lake: Color32::from_rgb(0xb4, 0xc2, 0xca),
            coast: Color32::from_rgb(0x79, 0x88, 0x8f),
            border: Color32::from_rgb(0x94, 0x86, 0x6b),
            label: Color32::from_gray(0x30),
            halo: Color32::from_gray(0xda),
            ring: Color32::from_gray(0x20),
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

type Style = (MapPinStyle, bool);
type StyleBucket = Vec<(rawstride_map::ClusterKey, Style)>;

// ClusterKey is opaque and implements Eq but not Hash. Bucket by the drawn
// position and count, and always check the actual key (also across zooms).
#[derive(Debug, Default)]
pub(crate) struct PinStyles(RefCell<Styles>);

#[derive(Debug, Default)]
struct Styles {
    selection: Option<(usize, u64)>,
    items: HashMap<(u64, u64, u32), StyleBucket>,
}

#[derive(Debug)]
pub struct PinSelection<'a> {
    current: usize,
    marked: &'a crate::Selection,
}

impl<'a> PinSelection<'a> {
    pub fn from_tab(tab: &'a Tab) -> Self {
        Self {
            current: tab.current,
            marked: &tab.selection,
        }
    }

    fn style(&self, built: &BuiltClusters, pin: ClusterItem) -> Style {
        let Ok(mut styles) = built.styles.0.try_borrow_mut() else {
            return self.member_style(built, pin);
        };
        let selection = Some((self.current, self.marked.change_value()));
        if styles.selection != selection {
            styles.items.clear();
            styles.selection = selection;
        }
        let bucket = styles
            .items
            .entry((
                pin.position.x.to_bits(),
                pin.position.y.to_bits(),
                pin.count,
            ))
            .or_default();
        if let Some((_, style)) = bucket.iter().find(|(key, _)| *key == pin.key) {
            return *style;
        }
        let style = self.member_style(built, pin);
        bucket.push((pin.key, style));
        style
    }

    fn member_style(&self, built: &BuiltClusters, pin: ClusterItem) -> Style {
        let mut current = false;
        let mut marked = false;
        for file in built
            .index
            .members(pin.key)
            .into_iter()
            .filter_map(|index| built.pins.get(index as usize).map(|pin| pin.file))
        {
            current |= self.current == file;
            marked |= self.marked.is_marked(file);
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

fn outer_ring(style: MapPinStyle, marked: bool) -> Option<Stroke> {
    (style == MapPinStyle::Current && marked)
        .then(|| Stroke::new(2.0, MapPinStyle::Marked.colours().0))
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

/// Paints `text` with its halo and returns the text's rectangle.
pub fn paint_map_text(
    painter: &Painter,
    anchor: Pos2,
    align: Align2,
    text: &str,
    size: f32,
    colours: &MapColours,
) -> Rect {
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(size), colours.label);
    paint_map_galley(painter, anchor, align, galley, colours)
}

/// As [`paint_map_text`], with `text` wrapped within `wrap_width` (rule 13: a long text is never
/// cut off).
pub fn paint_map_text_wrapped(
    painter: &Painter,
    anchor: Pos2,
    align: Align2,
    text: &str,
    size: f32,
    wrap_width: f32,
    colours: &MapColours,
) -> Rect {
    let galley = painter.layout(
        text.to_owned(),
        FontId::proportional(size),
        colours.label,
        wrap_width.max(0.0),
    );
    paint_map_galley(painter, anchor, align, galley, colours)
}

/// Paints `galley` with the map's text halo and returns its rectangle.
fn paint_map_galley(
    painter: &Painter,
    anchor: Pos2,
    align: Align2,
    galley: std::sync::Arc<egui::Galley>,
    colours: &MapColours,
) -> Rect {
    let rect = align.anchor_size(anchor, galley.size());
    let pos = rect.min;
    for offset in [
        vec2(-1.0, 0.0),
        vec2(1.0, 0.0),
        vec2(0.0, -1.0),
        vec2(0.0, 1.0),
    ] {
        painter.galley_with_override_text_color(pos + offset, galley.clone(), colours.halo);
    }
    painter.galley(pos, galley, colours.label);
    rect
}

/// The window theme's tile colouring (§2.7).
pub const fn tile_theme(theme: Theme) -> TileTheme {
    match theme {
        Theme::Dark => TileTheme::Dark,
        Theme::Light => TileTheme::Light,
    }
}

/// The new tile textures made in one frame, so the window's thread stays light when many tiles
/// come at once (§2.7).
pub const NEW_TILE_TEXTURES_PER_FRAME: usize = 8;
/// How far inside the map's corners the attribution and the fault line are drawn.
const CORNER_INSET: f32 = 4.0;
/// The width and height of a tile image in pixels.
const TILE_SIDE: usize = 256;
/// The maps that ask for tiles, in the order of [`TileTextures`]' lists.
const TILE_USES: [TileUse; 3] = [TileUse::MatchGpx, TileUse::Location, TileUse::MapView];

fn use_slot(use_: TileUse) -> usize {
    match use_ {
        TileUse::MatchGpx => 0,
        TileUse::Location => 1,
        TileUse::MapView => 2,
    }
}

/// The street map's tile textures and what the maps asked the tile worker for (ADR 0028 L9,
/// L9-Q6, §2.7). Textures are made from the worker's already coloured images, at most
/// [`NEW_TILE_TEXTURES_PER_FRAME`] a frame, and only for tiles of the lists sent; a texture of a
/// tile in no list is released at the end of the frame. A new theme's image replaces a
/// tile's texture when it arrives, so the old one is drawn until then.
pub struct TileTextures {
    textures: HashMap<TileId, egui::TextureHandle>,
    /// Images answered and not yet made into textures, oldest first.
    arrived: VecDeque<(TileId, TileImage)>,
    /// The last list sent for each use, in the order of [`TILE_USES`].
    sent: [Vec<TileId>; 3],
    /// Whether each use's map was drawn in this frame.
    drawn: [bool; 3],
    /// The Location's list not yet sent and since when it has stayed the same.
    location_wait: Option<(Vec<TileId>, Instant)>,
    /// The theme the worker colours in; `None` before a worker started.
    theme: Option<TileTheme>,
    /// How long the Location's list must stay the same before it is sent.
    location_delay: Duration,
}

impl fmt::Debug for TileTextures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TileTextures")
            .field("textures", &self.textures.len())
            .finish_non_exhaustive()
    }
}

impl TileTextures {
    /// No textures and nothing asked for; the Location's list is sent after it has stayed the
    /// same for `location_delay` (the inspector's delay).
    pub fn new(location_delay: Duration) -> Self {
        Self {
            textures: HashMap::new(),
            arrived: VecDeque::new(),
            sent: Default::default(),
            drawn: Default::default(),
            location_wait: None,
            theme: None,
            location_delay,
        }
    }

    /// The number of textures.
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }

    /// The texture of `tile`, if it has one.
    pub fn texture_id(&self, tile: TileId) -> Option<egui::TextureId> {
        self.textures.get(&tile).map(egui::TextureHandle::id)
    }

    /// Releases every texture and forgets the lists sent and the theme, for a worker that is
    /// dropped.
    pub fn clear(&mut self) {
        *self = Self::new(self.location_delay);
    }

    /// Notes the worker's theme; returns whether it changed, so the worker is told.
    pub fn follow_theme(&mut self, theme: TileTheme) -> bool {
        let changed = self.theme.is_some_and(|old| old != theme);
        self.theme = Some(theme);
        changed
    }

    /// Takes the worker's answers: an image waits to be made into a texture; a tile answered
    /// `Missing` or `Failed` has no texture and is drawn with the built-in map.
    pub fn receive(&mut self, answers: Vec<(TileId, TileAnswer)>) {
        for (tile, answer) in answers {
            match answer {
                TileAnswer::Image(image) => self.arrived.push_back((tile, image)),
                TileAnswer::Missing | TileAnswer::Failed => {
                    self.textures.remove(&tile);
                    self.arrived.retain(|(waiting, _)| *waiting != tile);
                }
            }
        }
    }

    fn listed(&self, tile: TileId) -> bool {
        self.sent.iter().any(|list| list.contains(&tile))
    }

    /// Makes at most [`NEW_TILE_TEXTURES_PER_FRAME`] textures, with linear filtering; returns
    /// whether more images wait for the next frame.
    pub fn make(&mut self, ctx: &egui::Context) -> bool {
        let mut made = 0;
        while made < NEW_TILE_TEXTURES_PER_FRAME {
            let Some((tile, image)) = self.arrived.pop_front() else {
                break;
            };
            if !self.listed(tile) || image.rgba.len() != TILE_SIDE * TILE_SIDE * 4 {
                continue;
            }
            let pixels =
                egui::ColorImage::from_rgba_unmultiplied([TILE_SIDE, TILE_SIDE], &image.rgba);
            let texture = ctx.load_texture(
                format!("map-tile-{}-{}-{}", tile.z, tile.x, tile.y),
                pixels,
                egui::TextureOptions::LINEAR,
            );
            self.textures.insert(tile, texture);
            made += 1;
        }
        !self.arrived.is_empty()
    }

    /// A map drawn in this frame asks for `tiles` (L9-Q6). The list is sent only when it differs
    /// from the last one sent for `use_`; the Location's only after it has stayed the same for
    /// the inspector's delay, so stepping through images asks for nothing until the user stops.
    /// Returns how long the Location's list still waits, so a repaint can be asked for.
    pub fn ask(
        &mut self,
        worker: Option<&mut MapTiles>,
        use_: TileUse,
        tiles: &[TileId],
        now: Instant,
    ) -> Option<Duration> {
        let slot = use_slot(use_);
        if let Some(drawn) = self.drawn.get_mut(slot) {
            *drawn = true;
        }
        let worker = worker?;
        let sent = self.sent.get(slot)?;
        if sent.as_slice() == tiles {
            if use_ == TileUse::Location {
                self.location_wait = None;
            }
            return None;
        }
        if use_ == TileUse::Location {
            match &self.location_wait {
                Some((waiting, since)) if waiting.as_slice() == tiles => {
                    let waited = now.saturating_duration_since(*since);
                    if waited < self.location_delay {
                        return Some(self.location_delay - waited);
                    }
                }
                _ => {
                    self.location_wait = Some((tiles.to_vec(), now));
                    return Some(self.location_delay);
                }
            }
            self.location_wait = None;
        }
        worker.want(use_, tiles);
        if let Some(sent) = self.sent.get_mut(slot) {
            *sent = tiles.to_vec();
        }
        None
    }

    /// Whether `tiles` is the list last sent for `use_`; until then the map draws the built-in
    /// map alone.
    pub fn is_sent(&self, use_: TileUse, tiles: &[TileId]) -> bool {
        self.sent
            .get(use_slot(use_))
            .is_some_and(|sent| sent.as_slice() == tiles)
    }

    /// Whether a tile of `tiles` has no texture.
    pub fn lacks_any(&self, tiles: &[(TileId, [f64; 4])]) -> bool {
        tiles
            .iter()
            .any(|(tile, _)| !self.textures.contains_key(tile))
    }

    /// The end of a frame: a use whose map was not drawn gets an empty list (once), and every
    /// texture of a tile in no list is released.
    pub fn end_frame(&mut self, mut worker: Option<&mut MapTiles>) {
        for use_ in TILE_USES {
            let slot = use_slot(use_);
            if self.drawn.get(slot).copied().unwrap_or(false) {
                continue;
            }
            if use_ == TileUse::Location {
                self.location_wait = None;
            }
            if let Some(sent) = self.sent.get_mut(slot)
                && !sent.is_empty()
            {
                sent.clear();
                if let Some(worker) = worker.as_deref_mut() {
                    worker.want(use_, &[]);
                }
            }
        }
        self.drawn = Default::default();
        let sent = &self.sent;
        let listed = |tile: &TileId| sent.iter().any(|list| list.contains(tile));
        self.textures.retain(|tile, _| listed(tile));
        self.arrived.retain(|(tile, _)| listed(tile));
    }
}

/// Paints every tile of `tiles` that has a texture, each in the screen rectangle
/// `tiles_in_view` gives it, relative to `rect`.
pub fn paint_tiles(
    painter: &Painter,
    rect: Rect,
    tiles: &[(TileId, [f64; 4])],
    textures: &TileTextures,
) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    for &(tile, [left, top, right, bottom]) in tiles {
        let Some(texture) = textures.texture_id(tile) else {
            continue;
        };
        let place = Rect::from_min_max(
            rect.min + vec2(left as f32, top as f32),
            rect.min + vec2(right as f32, bottom as f32),
        );
        let mut mesh = Mesh::with_texture(texture);
        mesh.add_rect_with_uv(place, uv, Color32::WHITE);
        painter.add(Shape::mesh(mesh));
    }
}

/// The tiles a view lists, nearest the centre first (L9-Q6).
pub fn view_tiles(view: &MapView) -> Vec<(TileId, [f64; 4])> {
    tiles_in_view(view, tile_zoom(view))
}

/// The ids of `tiles`.
pub fn tile_ids(tiles: &[(TileId, [f64; 4])]) -> Vec<TileId> {
    tiles.iter().map(|&(tile, _)| tile).collect()
}

/// Paints the street map's attribution in `rect`'s bottom right corner (L9-Q9). While the tile
/// address is OpenStreetMap's and `enabled`, it is a link with a hand pointer, registered after
/// the map's own response so a click on it is not the map's. Returns whether it was clicked, and
/// the link's rectangle while it is a link (T596: one of the Map view's own widgets over it).
pub fn map_attribution(
    ui: &mut Ui,
    rect: Rect,
    source: &TileSource,
    theme: Theme,
    enabled: bool,
    id_salt: &str,
) -> (bool, Option<Rect>) {
    let text = paint_map_text(
        &ui.painter_at(rect),
        rect.right_bottom() - vec2(CORNER_INSET, CORNER_INSET),
        Align2::RIGHT_BOTTOM,
        source.attribution(),
        SMALL_TEXT_SIZE,
        &map_colours(theme),
    );
    if !enabled || source.template() != TileSource::openstreetmap().template() {
        return (false, None);
    }
    let clicked = ui
        .interact(text, ui.make_persistent_id(id_salt), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(copyright_page_hover())
        .clicked();
    (clicked, Some(text))
}

/// Opens OpenStreetMap's copyright page through `open_web_page`; a failure is written to the log.
pub fn open_copyright_page(open_web_page: fn(&str) -> Result<(), String>) {
    if let Err(error) = open_web_page(COPYRIGHT_PAGE_ADDRESS) {
        eprintln!("Map: the copyright page could not be opened: {error}");
    }
}

/// The Map view's line in its bottom left corner while map tiles cannot be fetched (L9-Q8).
pub fn paint_tiles_failed(painter: &Painter, rect: Rect, theme: Theme) {
    paint_map_text(
        painter,
        rect.left_bottom() + vec2(CORNER_INSET, -CORNER_INSET),
        Align2::LEFT_BOTTOM,
        map_tiles_failed_text(),
        SMALL_TEXT_SIZE,
        &map_colours(theme),
    );
}

/// What the small map and the Match GPX Track window's map need to draw the street map (ADR 0028
/// L9, L9-Q5): the background, the tile worker, the textures, the tile source, whether the street
/// map is on, and how a web page is opened.
#[derive(Debug)]
pub struct StreetMap<'a> {
    pub background: &'a mut Option<MapBackground>,
    pub tiles: Option<&'a mut MapTiles>,
    pub textures: &'a mut TileTextures,
    pub source: TileSource,
    pub on: bool,
    pub open_web_page: fn(&str) -> Result<(), String>,
}

impl StreetMap<'_> {
    /// Paints the map of the Match GPX Track window in `rect`: the built-in map, with the street
    /// map's tiles that have a texture on it. Returns the tiles of `view`, for `window_notes`.
    pub fn paint_window(
        &mut self,
        painter: &Painter,
        rect: Rect,
        view: MapView,
        theme: Theme,
    ) -> Vec<(TileId, [f64; 4])> {
        let background = self.background.get_or_insert_with(MapBackground::load);
        background.paint(painter, rect, rect, view, theme);
        if !self.on {
            return Vec::new();
        }
        let tiles = view_tiles(&view);
        self.textures.ask(
            self.tiles.as_deref_mut(),
            TileUse::MatchGpx,
            &tile_ids(&tiles),
            Instant::now(),
        );
        paint_tiles(painter, rect, &tiles, self.textures);
        tiles
    }

    /// The street map's attribution, and the line while `tiles` cannot be fetched and one is
    /// missing, as in the Map view. Returns whether the attribution's link was clicked.
    pub fn window_notes(
        &self,
        ui: &mut Ui,
        rect: Rect,
        tiles: &[(TileId, [f64; 4])],
        theme: Theme,
    ) -> bool {
        if !self.on {
            return false;
        }
        let failing = self.tiles.as_ref().is_some_and(|worker| {
            matches!(worker.status(), TileStatus::Failing | TileStatus::Blocked)
        });
        if failing && self.textures.lacks_any(tiles) {
            paint_tiles_failed(&ui.painter_at(rect), rect, theme);
        }
        map_attribution(ui, rect, &self.source, theme, true, "window-attribution").0
    }

    /// Paints the small map in `rect`: the built-in map, with the street map on its tiles once
    /// their list is sent (after the inspector's delay) and the attribution, then the pin.
    pub fn paint_location(&mut self, ui: &mut Ui, rect: Rect, point: WorldPoint, theme: Theme) {
        let zoom = if self.on {
            LOCATION_STREET_ZOOM
        } else {
            LOCATION_ZOOM
        };
        let mut tiles = Vec::new();
        if self.on
            && let Some(view) = location_view(rect, point, zoom)
        {
            tiles = view_tiles(&view);
            let ids = tile_ids(&tiles);
            let wait = self.textures.ask(
                self.tiles.as_deref_mut(),
                TileUse::Location,
                &ids,
                Instant::now(),
            );
            if let Some(wait) = wait {
                ui.ctx().request_repaint_after(wait);
            }
            if !self.textures.is_sent(TileUse::Location, &ids) {
                tiles.clear();
            }
        }
        let background = self.background.get_or_insert_with(MapBackground::load);
        paint_location_map(
            &ui.painter_at(rect),
            rect,
            background,
            point,
            theme,
            zoom,
            &tiles,
            self.textures,
        );
        if self.on {
            let enabled = ui.is_enabled();
            if map_attribution(
                ui,
                rect,
                &self.source,
                theme,
                enabled,
                "location-attribution",
            )
            .0
            {
                open_copyright_page(self.open_web_page);
            }
        }
    }
}

/// The line of a GPX track, the same for every track, map and theme (ADR 0028 L7-Q32).
pub const TRACK_COLOUR: Color32 = Color32::from_rgb(0xb8, 0x00, 0x14);
/// A piece of a track without length on the screen.
const TRACK_DOT_RADIUS: f32 = 4.0;

/// Paints the tracks' `pieces` on the map in `rect`.
pub fn paint_track(painter: &Painter, rect: Rect, pieces: &[TrackPiece]) {
    let place = |&[x, y]: &[f64; 2]| rect.min + vec2(x as f32, y as f32);
    for piece in pieces {
        match piece {
            TrackPiece::Line(points) => painter.add(Shape::line(
                points.iter().map(place).collect(),
                Stroke::new(TRACK_WIDTH as f32, TRACK_COLOUR),
            )),
            TrackPiece::Dot(at) => painter.circle_filled(place(at), TRACK_DOT_RADIUS, TRACK_COLOUR),
        };
    }
}

/// Paints the `pins` of the images that get a position on the map in `rect`, in their order. The
/// yellow of the Map view's current image marks those to be checked (ADR 0028 L7-Q31).
pub fn paint_image_pins(painter: &Painter, rect: Rect, pins: &[ImagePin], theme: Theme) {
    let ring = map_colours(theme).ring;
    for &ImagePin {
        at: [x, y],
        count,
        to_check,
    } in pins
    {
        let style = if to_check {
            MapPinStyle::Current
        } else {
            MapPinStyle::Plain
        };
        paint_pin(
            painter,
            rect.min + vec2(x as f32, y as f32),
            count,
            style,
            ring,
        );
    }
}

/// The pins of `index` that are seen in `view`, also in part.
pub(crate) fn pins_in_view(view: &MapView, index: &ClusterIndex) -> Vec<ClusterItem> {
    let min = view.to_world_point([-PIN_MARGIN, -PIN_MARGIN]);
    let max = view.to_world_point([view.width + PIN_MARGIN, view.height + PIN_MARGIN]);
    index.query(view.zoom, min, max)
}

fn drawn_pins(
    rect: Rect,
    view: MapView,
    built: &BuiltClusters,
) -> impl DoubleEndedIterator<Item = (ClusterItem, Pos2)> {
    pins_in_view(&view, &built.index)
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
    selection: &PinSelection,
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
    selection: &PinSelection,
    theme: Theme,
) {
    let ring = map_colours(theme).ring;
    for (pin, pos) in drawn_pins(rect, view, built) {
        let (style, marked) = selection.style(built, pin);
        if let Some(outer) = outer_ring(style, marked) {
            painter.circle_stroke(pos, style.radius(pin.count) + 2.0, outer);
        }
        paint_pin(painter, pos, pin.count, style, ring);
    }
}

/// A pin for `count` images, with their number when there are several.
fn paint_pin(painter: &Painter, pos: Pos2, count: u32, style: MapPinStyle, ring: Color32) {
    let (fill, text) = style.colours();
    painter.circle(pos, style.radius(count), fill, Stroke::new(2.0, ring));
    if count > 1 {
        painter.text(
            pos,
            Align2::CENTER_CENTER,
            map_cluster_count_text(count),
            FontId::proportional(LABEL_SIZE),
            text,
        );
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

/// The zoom of the inspector's small map with the street map (ADR 0028 L9-Q5).
pub const LOCATION_STREET_ZOOM: f64 = 15.0;

/// The small map's view in `rect`: centred on `point` at `zoom`, its max zoom raised to `zoom`
/// when the built-in map's is lower; clamped at the world's edges.
pub fn location_view(rect: Rect, point: WorldPoint, zoom: f64) -> Option<MapView> {
    let mut view = MapView::new(
        f64::from(rect.width()),
        f64::from(rect.height()),
        SOURCE_A_MAX_ZOOM.max(zoom),
    )?;
    view.centre = point;
    view.zoom_at(zoom, [view.width / 2.0, view.height / 2.0]);
    Some(view)
}

/// Paints the inspector's small map in `rect` (ADR 0028 L4-Q2, T583, L9-Q5): the Map view's
/// background at `zoom` centred on `point`, then the street map's `tiles` that have a texture,
/// then one pin drawn as the Map view's current image. The pin is drawn where the view puts the
/// point, so it stays right when the view is clamped at the world's edges. Without the
/// background's data the map is the sea with the pin.
#[allow(clippy::too_many_arguments)] // the map's place, look and zoom, and the street map's tiles
pub fn paint_location_map(
    painter: &Painter,
    rect: Rect,
    background: &mut MapBackground,
    point: WorldPoint,
    theme: Theme,
    zoom: f64,
    tiles: &[(TileId, [f64; 4])],
    textures: &TileTextures,
) {
    let colours = map_colours(theme);
    let Some(view) = location_view(rect, point, zoom) else {
        painter.rect_filled(rect, 0.0, colours.sea);
        return;
    };
    background.paint(painter, rect, rect, view, theme);
    paint_tiles(painter, rect, tiles, textures);
    let [x, y] = view.to_screen(point);
    let style = MapPinStyle::Current;
    painter.circle(
        pos2(rect.min.x + x as f32, rect.min.y + y as f32),
        style.radius(1),
        style.colours().0,
        Stroke::new(2.0, colours.ring),
    );
}

/// The pointer over the map's own surface (T596): the map's `response` contains it, also while
/// another widget is dragged (which takes `hover_pos` away), and it is in none of `covers`, the
/// Map view's own widgets over it (its controls' column and the attribution's link), which egui
/// counts as within the map's response too.
pub fn pointer_on_map(response: &Response, covers: &[Rect]) -> Option<Pos2> {
    if !response.contains_pointer() {
        return None;
    }
    response
        .ctx
        .pointer_hover_pos()
        .filter(|pointer| !covers.iter().any(|cover| cover.contains(*pointer)))
}

/// Updates the view for a wheel or drag and returns the map surface's click response. The wheel
/// zooms at the pointer on the map's own surface (`pointer_on_map` with `covers`), also while
/// images are dragged from the map strip (T596).
pub fn map_pointer(
    ui: &mut Ui,
    rect: Rect,
    enabled: bool,
    covers: &[Rect],
    view: &mut MapView,
) -> Response {
    let id = ui.make_persistent_id("map");
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
    if enabled {
        if let Some(pointer) = pointer_on_map(&response, covers) {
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

/// While images are dragged from the map strip (ADR 0028 L5-Q1, L5-Q2, T596): the point, a pin
/// as the Map view's current image (`paint_location_map`'s pin) centred on `point` while the
/// pointer is over the map, and, when more than one image is carried, a cluster pin of marked
/// images (the carried ones are) with `count` on the `pile`'s top right corner.
pub fn paint_drag_pins(
    painter: &Painter,
    pile: Rect,
    count: u32,
    point: Option<Pos2>,
    theme: Theme,
) {
    let ring = Stroke::new(2.0, map_colours(theme).ring);
    if count > 1 {
        let style = MapPinStyle::Marked;
        let (fill, text) = style.colours();
        let centre = pile.right_top();
        painter.circle(centre, style.radius(count), fill, ring);
        painter.text(
            centre,
            Align2::CENTER_CENTER,
            map_cluster_count_text(count),
            FontId::proportional(LABEL_SIZE),
            text,
        );
    }
    if let Some(point) = point {
        let style = MapPinStyle::Current;
        painter.circle(point, style.radius(1), style.colours().0, ring);
    }
}

/// The size of the Map view's line while an image's position is placed (T595).
const PLACING_TEXT_SIZE: f32 = 16.0;

/// The Map view's line while the image named `name` is placed (ADR 0028 L5-Q5, T595), at the
/// top of the map and centred beside the zoom buttons' `column`, not over it: it wraps within the
/// map's width less the column, so a long name is never cut off. Returns the line's rectangle.
pub fn paint_placing_line(
    painter: &Painter,
    rect: Rect,
    column: Rect,
    name: &str,
    theme: Theme,
) -> Rect {
    let left = column.right().max(rect.left()) + CONTROLS_INSET;
    let right = rect.right() - CONTROLS_INSET;
    paint_map_text_wrapped(
        painter,
        pos2((left + right) / 2.0, rect.top() + CONTROLS_INSET),
        Align2::CENTER_TOP,
        &crate::location_text::place_on_map_text(name),
        PLACING_TEXT_SIZE,
        right - left,
        &map_colours(theme),
    )
}

/// How far inside the map's top left corner its controls are drawn.
const CONTROLS_INSET: f32 = 8.0;

/// How far from the map's left edge the centre of a pin of any size is beside the controls, not
/// under them. Measured from their texts, so that it is known before they are drawn.
pub fn map_controls_room(ui: &Ui) -> f32 {
    let text_width = [zoom_in_text(), zoom_out_text(), show_all_places_text()]
        .into_iter()
        .map(|text| {
            let text = egui::WidgetText::from(text);
            let wrap = Some(egui::TextWrapMode::Extend);
            let galley = text.into_galley(ui, wrap, f32::INFINITY, egui::TextStyle::Button);
            galley.size().x
        })
        .fold(0.0, f32::max);
    let controls = CONTROLS_INSET + text_width + 2.0 * ui.spacing().button_padding.x;
    // The ring is half outside the radius; the rest keeps the pin from touching them.
    controls + MapPinStyle::Current.radius(u32::MAX) + 4.0
}

/// Draws the controls above the map and reports a click on Show All, and the column the controls
/// take (T595: the placing line is drawn beside it).
pub fn map_controls(ui: &mut Ui, rect: Rect, enabled: bool, view: &mut MapView) -> (bool, Rect) {
    let mut controls = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("map-controls")
            .max_rect(Rect::from_min_max(
                rect.min + vec2(CONTROLS_INSET, CONTROLS_INSET),
                rect.max,
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    controls.set_clip_rect(ui.clip_rect().intersect(rect));
    let show_all = controls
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
        .inner;
    (show_all, controls.min_rect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MapPin, NON_TEXT_CONTRAST, TEXT_CONTRAST, THEMES, contrast_ratio};
    use rawstride_map::WorldPoint;

    fn clusters(positions: &[WorldPoint]) -> BuiltClusters {
        BuiltClusters {
            index: ClusterIndex::build(positions, &|| false).unwrap(),
            pins: positions
                .iter()
                .enumerate()
                .map(|(index, &point)| MapPin { point, file: index })
                .collect::<Vec<_>>()
                .into(),
            change: Tab::default().change_value(),
            styles: Default::default(),
        }
    }

    /// ADR 0028 L5-Q1, L5-Q2 (T596): the drag's count pin is on the pile's top right corner only
    /// with more than one image, and the point's pin, the current image's, is centred on the
    /// point only while there is one.
    #[test]
    fn the_drag_pins_are_the_count_on_the_pile_and_the_point_at_the_pointer() {
        let ctx = egui::Context::default();
        let pile = Rect::from_min_size(pos2(100.0, 100.0), vec2(56.0, 37.0));
        let point = pos2(80.0, 70.0);
        let drawn = |count, point| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                paint_drag_pins(ui.painter(), pile, count, point, Theme::Dark);
            });
            output.textures_delta.clear();
            output.shapes
        };
        let circles = |shapes: &[egui::epaint::ClippedShape]| -> Vec<(Pos2, Color32)> {
            shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    Shape::Circle(circle) => Some((circle.center, circle.fill)),
                    _ => None,
                })
                .collect()
        };
        assert!(circles(&drawn(1, None)).is_empty());
        let current = MapPinStyle::Current.colours().0;
        assert_eq!(circles(&drawn(1, Some(point))), [(point, current)]);
        let shapes = drawn(3, Some(point));
        let marked = MapPinStyle::Marked.colours().0;
        assert_eq!(
            circles(&shapes),
            [(pile.right_top(), marked), (point, current)]
        );
        assert!(shapes.iter().any(|shape| matches!(
            &shape.shape,
            Shape::Text(text) if text.galley.text() == "3"
        )));
    }

    /// ADR 0028 L5-Q5 (T595): a long name on a narrow map wraps beside the zoom buttons' column,
    /// within the map, at its top.
    #[test]
    fn the_placing_line_wraps_beside_the_controls_within_the_map() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(260.0, 400.0));
            let column = Rect::from_min_size(pos2(18.0, 28.0), vec2(90.0, 80.0));
            let name = format!("{}.ARW", "a_very_long_file_name".repeat(4));
            let line = paint_placing_line(&ui.painter_at(rect), rect, column, &name, Theme::Dark);
            assert!(line.left() >= column.right(), "{line:?}");
            assert!(line.right() <= rect.right(), "{line:?}");
            assert!(
                (line.top() - rect.top() - CONTROLS_INSET).abs() < 0.5,
                "{line:?}"
            );
            assert!(line.height() > 2.0 * PLACING_TEXT_SIZE, "{line:?}");
        });
        output.textures_delta.clear();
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
            current: 0,
            marked: &crate::Selection::default(),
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
        let mut marked = crate::Selection::default();
        marked.all(&[1, 2]);
        let selection = PinSelection {
            current: 0,
            marked: &marked,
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
            let ring = outer_ring(styles[0].0, styles[0].1).unwrap();
            assert_eq!(ring.width, 2.0);
            assert_eq!(ring.color, MapPinStyle::Marked.colours().0);
            let colours = map_colours(theme);
            for background in [colours.land, colours.sea] {
                assert!(contrast_ratio(ring.color, background) >= NON_TEXT_CONTRAST);
            }
            for (style, marked) in [(MapPinStyle::Current, false), styles[1], styles[2]] {
                assert!(outer_ring(style, marked).is_none());
            }
        }
    }

    #[test]
    fn the_map_is_light_in_both_themes_a_little_darker_in_the_dark_one() {
        let light = map_colours(Theme::Light);
        let dark = map_colours(Theme::Dark);
        let dimmed = |colour: Color32| {
            let channel = |value: u8| (f32::from(value) * 0.88).round() as u8;
            Color32::from_rgb(
                channel(colour.r()),
                channel(colour.g()),
                channel(colour.b()),
            )
        };
        assert_eq!(dark.sea, dimmed(light.sea));
        assert_eq!(dark.land, dimmed(light.land));
        assert_eq!(dark.lake, dimmed(light.lake));
        assert_eq!(dark.coast, dimmed(light.coast));
        assert_eq!(dark.border, dimmed(light.border));
        assert_eq!(dark.halo, dimmed(light.halo));
        assert_eq!(dark.label, light.label);
        assert_eq!(dark.ring, light.ring);
        for theme in THEMES {
            let colours = map_colours(theme);
            for background in [colours.land, colours.sea] {
                assert!(
                    contrast_ratio(background, Color32::BLACK) > 9.0,
                    "{background:?}"
                );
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
            paint_location_map(
                &ui.painter_at(rect),
                rect,
                &mut background,
                point,
                theme,
                LOCATION_ZOOM,
                &[],
                &TileTextures::new(Duration::ZERO),
            );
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

    /// ADR 0028 L7-Q32: on the built-in map, and on the street map's land, water and forest.
    #[test]
    fn a_tracks_line_has_contrast_on_both_maps_in_both_themes() {
        for theme in THEMES {
            let colours = map_colours(theme);
            let mut grounds = vec![colours.land, colours.sea, colours.lake];
            for [r, g, b] in [[0xf2, 0xef, 0xe9], [0xaa, 0xd3, 0xdf], [0xad, 0xd1, 0x9e]] {
                let mut pixel = [r, g, b, 255];
                rawstride_map::tile_colours(&mut pixel, tile_theme(theme));
                let [r, g, b, _] = pixel;
                grounds.push(Color32::from_rgb(r, g, b));
            }
            for ground in grounds {
                let contrast = contrast_ratio(TRACK_COLOUR, ground);
                assert!(contrast >= NON_TEXT_CONTRAST, "{ground:?}: {contrast}");
            }
        }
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
