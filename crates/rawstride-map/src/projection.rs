use std::f64::consts::PI;

pub const TILE_SIZE: f64 = 256.0;
pub const MAX_LATITUDE: f64 = 85.051_128_779_806_59;
pub const SOURCE_A_MAX_ZOOM: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

/// Normalized Web Mercator coordinates, increasing east and south.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPoint {
    pub x: f64,
    pub y: f64,
}

pub fn to_world(p: LatLon) -> Option<WorldPoint> {
    if !(-90.0..=90.0).contains(&p.lat) || !(-180.0..=180.0).contains(&p.lon) {
        return None;
    }

    let phi = p.lat.clamp(-MAX_LATITUDE, MAX_LATITUDE).to_radians();
    let last = 1.0 - 1e-12;
    Some(WorldPoint {
        x: ((p.lon + 180.0) / 360.0).min(last),
        y: ((1.0 - (phi.tan() + phi.cos().recip()).ln() / PI) / 2.0).clamp(0.0, last),
    })
}

pub fn to_lat_lon(w: WorldPoint) -> LatLon {
    LatLon {
        lat: (PI * (1.0 - 2.0 * w.y)).sinh().atan().to_degrees(),
        lon: (w.x - 0.5) * 360.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapView {
    pub centre: WorldPoint,
    pub zoom: f64,
    pub width: f64,
    pub height: f64,
    pub max_zoom: f64,
}

impl MapView {
    pub fn new(width: f64, height: f64, max_zoom: f64) -> Option<Self> {
        if !valid_size(width, height) || !(0.0..=22.0).contains(&max_zoom) {
            return None;
        }
        Some(Self {
            centre: WorldPoint { x: 0.5, y: 0.5 },
            zoom: 0.0,
            width,
            height,
            max_zoom,
        })
    }

    pub fn world_size(&self) -> f64 {
        TILE_SIZE * self.zoom.exp2()
    }

    pub fn to_screen(&self, w: WorldPoint) -> [f64; 2] {
        let size = self.world_size();
        [
            (w.x - self.centre.x) * size + self.width / 2.0,
            (w.y - self.centre.y) * size + self.height / 2.0,
        ]
    }

    pub fn to_world_point(&self, screen: [f64; 2]) -> WorldPoint {
        let [sx, sy] = screen;
        let size = self.world_size();
        WorldPoint {
            x: self.centre.x + (sx - self.width / 2.0) / size,
            y: self.centre.y + (sy - self.height / 2.0) / size,
        }
    }

    pub fn visible_world_rect(&self) -> (WorldPoint, WorldPoint) {
        let clip = |p: WorldPoint| WorldPoint {
            x: p.x.clamp(0.0, 1.0),
            y: p.y.clamp(0.0, 1.0),
        };
        (
            clip(self.to_world_point([0.0, 0.0])),
            clip(self.to_world_point([self.width, self.height])),
        )
    }

    pub fn set_size(&mut self, width: f64, height: f64) {
        if valid_size(width, height) {
            self.width = width;
            self.height = height;
            self.clamp_centre();
        }
    }

    pub fn pan_by(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            let size = self.world_size();
            self.centre.x -= dx / size;
            self.centre.y -= dy / size;
            self.clamp_centre();
        }
    }

    pub fn zoom_at(&mut self, zoom: f64, screen: [f64; 2]) {
        let [sx, sy] = screen;
        if !zoom.is_finite() || !sx.is_finite() || !sy.is_finite() {
            return;
        }
        let anchor = self.to_world_point(screen);
        self.zoom = zoom.max(0.0).min(self.max_zoom);
        let shifted = self.to_world_point(screen);
        self.centre.x += anchor.x - shifted.x;
        self.centre.y += anchor.y - shifted.y;
        self.clamp_centre();
    }

    pub fn fit(&mut self, min: WorldPoint, max: WorldPoint, margin: f64) {
        if ![min.x, min.y, max.x, max.y, margin]
            .into_iter()
            .all(f64::is_finite)
            || min.x > max.x
            || min.y > max.y
        {
            return;
        }
        let width = self.width - 2.0 * margin;
        let height = self.height - 2.0 * margin;
        self.zoom = if width <= 0.0 || height <= 0.0 {
            0.0
        } else {
            let zoom_for = |available: f64, span: f64| {
                if span == 0.0 {
                    self.max_zoom
                } else {
                    (available / span / TILE_SIZE).log2()
                }
            };
            zoom_for(width, max.x - min.x)
                .min(zoom_for(height, max.y - min.y))
                .max(0.0)
                .min(self.max_zoom)
        };
        self.centre = WorldPoint {
            x: min.x.midpoint(max.x),
            y: min.y.midpoint(max.y),
        };
        self.clamp_centre();
    }

    fn clamp_centre(&mut self) {
        let size = self.world_size();
        let clamp_axis = |centre: f64, view: f64| {
            let half = (view / 2.0 / size).min(0.5);
            centre.clamp(half, 1.0 - half)
        };
        self.centre.x = clamp_axis(self.centre.x, self.width);
        self.centre.y = clamp_axis(self.centre.y, self.height);
    }
}

fn valid_size(width: f64, height: f64) -> bool {
    width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileId {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl TileId {
    pub fn containing(w: WorldPoint, z: u8) -> Option<Self> {
        if z > 30 || !(0.0..1.0).contains(&w.x) || !(0.0..1.0).contains(&w.y) {
            return None;
        }
        let count = f64::from(1_u32.checked_shl(u32::from(z))?);
        Some(Self {
            z,
            x: (w.x * count) as u32,
            y: (w.y * count) as u32,
        })
    }
}

pub fn tile_zoom(view: &MapView) -> u8 {
    view.zoom.min(view.max_zoom).max(0.0).floor() as u8
}

pub fn tiles_in_view(view: &MapView, z: u8) -> Vec<(TileId, [f64; 4])> {
    if z > 30 || z > tile_zoom(view).saturating_add(1) {
        return Vec::new();
    }
    let Some(count) = 1_u32.checked_shl(u32::from(z)) else {
        return Vec::new();
    };
    let scale = f64::from(count);
    let (min, max) = view.visible_world_rect();
    // Include a neighbor at each end for rounding at exact screen edges.
    let candidates = |min: f64, max: f64| {
        let first = ((min * scale) as u32).saturating_sub(1);
        let end = ((max * scale).ceil() as u32).saturating_add(1).min(count);
        first..end
    };
    let mut tiles = Vec::new();
    for y in candidates(min.y, max.y) {
        for x in candidates(min.x, max.x) {
            let [left, top] = view.to_screen(WorldPoint {
                x: f64::from(x) / scale,
                y: f64::from(y) / scale,
            });
            let [right, bottom] = view.to_screen(WorldPoint {
                x: (f64::from(x) + 1.0) / scale,
                y: (f64::from(y) + 1.0) / scale,
            });
            if right > 0.0 && left < view.width && bottom > 0.0 && top < view.height {
                tiles.push((TileId { z, x, y }, [left, top, right, bottom]));
            }
        }
    }
    let distance_squared = |id: &TileId| {
        let dx = f64::from(id.x) + 0.5 - view.centre.x * scale;
        let dy = f64::from(id.y) + 0.5 - view.centre.y * scale;
        dx * dx + dy * dy
    };
    tiles.sort_unstable_by(|(a, _), (b, _)| {
        distance_squared(a)
            .total_cmp(&distance_squared(b))
            .then_with(|| (a.y, a.x).cmp(&(b.y, b.x)))
    });
    tiles
}
