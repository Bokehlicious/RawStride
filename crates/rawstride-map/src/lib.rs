//! Web Mercator coordinates, map views and tile addressing.

mod projection;

pub use projection::{
    LatLon, MAX_LATITUDE, MapView, SOURCE_A_MAX_ZOOM, TILE_SIZE, TileId, WorldPoint, tile_zoom,
    tiles_in_view, to_lat_lon, to_world,
};

#[cfg(test)]
mod tests;
