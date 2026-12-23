//! Web Mercator coordinates, map views and tile addressing.
//! The built-in map geometry and data format implement ADR 0028 §2.5 and L2-Q4.
//! The source-A background scene implements ADR 0028 L2.
//! The reading of GPX files and the matching of images to them implement ADR 0028 L6.

mod background;
mod cluster;
mod data;
mod geometry;
mod gpx;
mod matching;
mod projection;
mod tile_cache;
mod tile_colours;
mod tile_source;

pub use background::{Scene, SceneLabel, SceneLine, SceneMesh, built_in, scene};
pub use cluster::{CLUSTER_MAX_ZOOM, CLUSTER_RADIUS, ClusterIndex, ClusterItem, ClusterKey};
pub use data::{
    Cell, CellRef, DataError, FillIn, FillMesh, Layer, LevelIn, LineIn, LinePiece, MapData, Place,
    PlaceIn, write,
};
pub use geometry::{clip_line, clip_polygon, simplify_line, simplify_ring, triangulate};
pub use gpx::{GpxError, GpxFile, GpxPoint, GpxTime, GpxTrack, MAX_GPX_FILE_SIZE, read_gpx};
pub use matching::{
    CaptureTime, ImpossibleChosenZone, MatchOptions, MatchedPosition, NoPosition, TrackMatcher,
};
pub use projection::{
    LatLon, MAX_LATITUDE, MapView, SOURCE_A_MAX_ZOOM, TILE_SIZE, TileId, WorldPoint, tile_zoom,
    tiles_in_view, to_lat_lon, to_world,
};
pub use tile_cache::{CacheHeaders, KeptTile, TileCache, fresh_until};
pub use tile_colours::{TileTheme, tile_colours};
pub use tile_source::TileSource;

#[cfg(test)]
mod gpx_tests;
#[cfg(test)]
mod matching_tests;
#[cfg(test)]
mod tests;
