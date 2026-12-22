//! Per-tab state, positions and framing for the Map view (ADR 0028 L3).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rawstride_map::{CLUSTER_MAX_ZOOM, ClusterKey, LatLon, MapView, WorldPoint, to_world};

use crate::FileList;
use crate::filter_values::ImagePosition;
use crate::map_clusters::BuiltClusters;
use crate::tabs::{Tab, TabChange, ViewMode};

pub const FIT_MARGIN: f64 = 60.0;
pub const FIT_MAX_ZOOM: f64 = 10.0;
const PIN_MARGIN: f64 = 30.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabMap {
    /// The tab shows the map instead of the contact sheet (L3-Q2).
    pub shown: bool,
    /// Where the user left the map; `None` while it follows all the pins.
    pub view: Option<KeptView>,
    /// "Show only images without a position" (§4.6 point 2).
    pub only_without: bool,
    /// "Show only images in the map area" (L3-Q19, T661); never together with `only_without`.
    pub only_in_area: bool,
    /// The view this tab's map was drawn with last, whose rectangle is the map area; `None` until
    /// the map has been drawn for the tab's folder.
    pub area: Option<MapView>,
    /// The current image when this tab's map was last drawn.
    pub followed: Option<PathBuf>,
    /// An image with a known position chosen by navigation since the last map frame.
    pub follow_target: Option<PathBuf>,
    /// A point to bring into the kept view once the map's dimensions are known.
    pub show_point: Option<WorldPoint>,
    /// The image whose position a click on the map sets, in the tab's own form, from Set on Map…
    /// until the click or the end of placing (ADR 0028 L5-Q5, T595).
    pub placing: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptView {
    pub centre: WorldPoint,
    pub zoom: f64,
}

/// What an image's pin becomes when RawStride's own position write of its file succeeds (ADR
/// 0028 L5-Q9, L3-Q13, T593), kept by the main window per image of a position batch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PinAfterWrite {
    /// The pin moves to the written point.
    At { latitude: f64, longitude: f64 },
    /// The pin is removed (T594).
    None,
    /// The pin stays until the read after the batch shows what the file holds: the write kept
    /// another position the image had (`keep_other: true`).
    Keep,
}

impl PinAfterWrite {
    /// The position the tab knows after the write; `None` for `Keep`.
    pub fn position(self) -> Option<ImagePosition> {
        match self {
            Self::At {
                latitude,
                longitude,
            } => Some(ImagePosition::At {
                latitude,
                longitude,
            }),
            Self::None => Some(ImagePosition::None),
            Self::Keep => None,
        }
    }
}

/// The tolerance of `rawstride_metadata::same_position`, in degrees, applied to the map's floats.
const SAME_POSITION_DEGREES: f64 = 0.0001;

/// Whether an image whose position the map knows as `known` has another position than
/// `latitude`, `longitude` (ADR 0028 L5-Q3, T593): a known position more than 0.0001° away in
/// latitude or longitude, or one not known (not read yet, or unreadable). An image known without
/// a position has none.
pub fn has_other_position(known: ImagePosition, latitude: f64, longitude: f64) -> bool {
    match known {
        ImagePosition::At {
            latitude: at_latitude,
            longitude: at_longitude,
        } => {
            (at_latitude - latitude).abs() > SAME_POSITION_DEGREES
                || (at_longitude - longitude).abs() > SAME_POSITION_DEGREES
        }
        ImagePosition::None => false,
        ImagePosition::Unknown | ImagePosition::Unreadable => true,
    }
}

/// Whether an image whose position the map knows as `known` is already at `latitude`,
/// `longitude` (ADR 0028 L5-Q4, T660): a known position that is not another one
/// (`has_other_position`).
pub fn is_at_place(known: ImagePosition, latitude: f64, longitude: f64) -> bool {
    matches!(known, ImagePosition::At { .. }) && !has_other_position(known, latitude, longitude)
}

/// The latitude and longitude of the first of `positions`, those of a pin's or a cluster's images
/// in display order, when every one of them is at that place (`is_at_place`); `None` otherwise,
/// also with a position not known or no image (ADR 0028 L5-Q4, T660).
pub fn same_place(positions: impl IntoIterator<Item = ImagePosition>) -> Option<(f64, f64)> {
    let mut positions = positions.into_iter();
    let ImagePosition::At {
        latitude,
        longitude,
    } = positions.next()?
    else {
        return None;
    };
    positions
        .all(|known| is_at_place(known, latitude, longitude))
        .then_some((latitude, longitude))
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapPin {
    pub file: usize,
    pub point: WorldPoint,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapImages {
    pub pins: Arc<Vec<MapPin>>,
    pub change: TabChange,
    fitted: Option<MapView>,
    pub without: usize,
    pub unreadable: usize,
    pub unknown: usize,
}

enum Position {
    Pin(WorldPoint),
    Without,
    Unreadable,
    Unknown,
}

fn visible_positions(tab: &Tab) -> impl Iterator<Item = (usize, Position)> {
    tab.visible.iter().filter_map(|&index| {
        let path = tab.files.path(index)?;
        let position = to_map_position(tab.image_position_at(index, &path));
        Some((index, position))
    })
}

fn to_map_position(position: ImagePosition) -> Position {
    match position {
        ImagePosition::At {
            latitude,
            longitude,
        } => to_world(LatLon {
            lat: latitude,
            lon: longitude,
        })
        .map_or(Position::Without, Position::Pin),
        ImagePosition::None => Position::Without,
        ImagePosition::Unreadable => Position::Unreadable,
        ImagePosition::Unknown => Position::Unknown,
    }
}

impl Tab {
    pub fn image_position(&self, path: &Path) -> ImagePosition {
        let position = self.filter_values.position(path);
        if position == ImagePosition::Unknown
            && self.catalog.is_some()
            && let Some(index) = self.files.position_of(path)
        {
            return self.image_position_at(index, path);
        }
        position
    }

    /// `image_position` of the file `index`, whose path is `path`, without a search for its index.
    pub fn image_position_at(&self, index: usize, path: &Path) -> ImagePosition {
        let position = self.filter_values.position(path);
        if position == ImagePosition::Unknown {
            self.files
                .catalog_entry(index)
                .map_or(position, |entry| entry.position)
        } else {
            position
        }
    }

    /// Bring the map's own pin into view, using the Location section's coordinates if the
    /// map has not read this folder image's position yet.
    pub fn show_current_map_point(&mut self, latitude: f64, longitude: f64) {
        self.map.show_point = if self.map.view.is_some() {
            match self
                .files
                .path(self.current)
                .map(|path| to_map_position(self.image_position_at(self.current, &path)))
            {
                Some(Position::Pin(point)) => Some(point),
                _ => to_world(LatLon {
                    lat: latitude,
                    lon: longitude,
                }),
            }
        } else {
            None
        };
    }
}

/// Whether to draw the filled or empty position mark for the original file.
pub fn position_mark(tab: &Tab, path: &Path) -> Option<bool> {
    match to_map_position(tab.image_position(path)) {
        Position::Pin(_) => Some(true),
        Position::Without => Some(false),
        Position::Unreadable | Position::Unknown => None,
    }
}

pub fn map_images(tab: &Tab) -> MapImages {
    let mut pins = Vec::new();
    let (mut without, mut unreadable, mut unknown) = (0, 0, 0);
    for (file, position) in visible_positions(tab) {
        match position {
            Position::Pin(point) => pins.push(MapPin { file, point }),
            Position::Without => without += 1,
            Position::Unreadable => unreadable += 1,
            Position::Unknown => unknown += 1,
        }
    }
    MapImages {
        pins: Arc::new(pins),
        change: tab.change_value(),
        fitted: None,
        without,
        unreadable,
        unknown,
    }
}

impl MapImages {
    pub fn view(
        &mut self,
        map: &TabMap,
        width: f64,
        height: f64,
        max_zoom: f64,
    ) -> Option<MapView> {
        if map.view.is_some() {
            return shown_view(map, &self.pins, width, height, max_zoom);
        }
        if self
            .fitted
            .is_none_or(|v| (v.width, v.height, v.max_zoom) != (width, height, max_zoom))
        {
            self.fitted = fitted_view(&self.pins, width, height, max_zoom);
        }
        self.fitted
    }
}

pub fn images_without_position(tab: &Tab) -> Vec<usize> {
    visible_positions(tab)
        .filter_map(|(index, position)| matches!(position, Position::Without).then_some(index))
        .collect()
}

/// Whether `point` is seen on the map drawn with `view` (ADR 0028 L3-Q5, L3-Q19): within its
/// rectangle, the edges included.
pub fn in_map_area(view: &MapView, point: WorldPoint) -> bool {
    let [x, y] = view.to_screen(point);
    (0.0..=view.width).contains(&x) && (0.0..=view.height).contains(&y)
}

/// The images of the map's filmstrip, in the shown order: all the tab's shown images, or those
/// that its ticked check box leaves. Until the map has been drawn no image is outside its area.
pub fn strip_list(tab: &Tab) -> Vec<usize> {
    if tab.map.only_without {
        images_without_position(tab)
    } else if tab.map.only_in_area
        && let Some(area) = tab.map.area
    {
        visible_positions(tab)
            .filter_map(|(index, position)| {
                matches!(position, Position::Pin(point) if in_map_area(&area, point))
                    .then_some(index)
            })
            .collect()
    } else {
        tab.visible.clone()
    }
}

/// Members are sorted by pin number, hence in display order for this build.
pub fn cluster_files(tab: &Tab, built: &BuiltClusters, key: ClusterKey) -> Vec<usize> {
    if built.change != tab.change_value() {
        return Vec::new();
    }
    built
        .index
        .members(key)
        .into_iter()
        .filter_map(|index| built.pins.get(index as usize).map(|pin| pin.file))
        .collect()
}

/// Finds the first whole zoom at which the group's members appear as separate items.
pub fn splitting_zoom(
    built: &BuiltClusters,
    key: ClusterKey,
    zoom: f64,
    max_zoom: f64,
) -> Option<f64> {
    if !zoom.is_finite() || !max_zoom.is_finite() {
        return None;
    }
    let members = built.index.members(key);
    let mut points = members
        .iter()
        .filter_map(|&index| built.pins.get(index as usize).map(|pin| pin.point));
    let first = points.next()?;
    let (mut min, mut max) = (first, first);
    for point in points {
        min.x = min.x.min(point.x);
        min.y = min.y.min(point.y);
        max.x = max.x.max(point.x);
        max.y = max.y.max(point.y);
    }
    min.x -= 1e-9;
    min.y -= 1e-9;
    max.x += 1e-9;
    max.y += 1e-9;
    // At higher zooms the index still returns this last level.
    let last = max_zoom.min(f64::from(CLUSTER_MAX_ZOOM) + 1.0);
    let mut step = (zoom.floor() + 1.0).max(0.0);
    while step <= last {
        let splits = built
            .index
            .query(step, min, max)
            .into_iter()
            .filter(|item| {
                built
                    .index
                    .members(item.key)
                    .into_iter()
                    .all(|index| members.binary_search(&index).is_ok())
            })
            .take(2)
            .count()
            == 2;
        if splits {
            return Some(step);
        }
        step += 1.0;
    }
    None
}

impl Tab {
    /// The once-a-frame check of placing (ADR 0028 L5-Q5, T595): it goes on only in the `active`
    /// tab while the tab shows the map in the contact sheet's mode (not the preview, not the
    /// contact sheet after **T**) and its current image, still in the visible list, is the
    /// placing image. Otherwise placing ends; nothing is written.
    pub fn check_placing(&mut self, active: bool) {
        let Some(placing) = &self.map.placing else {
            return;
        };
        let current = self.position().and_then(|_| self.files.path(self.current));
        if !active
            || self.mode != ViewMode::Grid
            || !self.map.shown
            || current.as_ref() != Some(placing)
        {
            self.map.placing = None;
        }
    }

    /// Queue a pan only for an active choice, with a position already available at that choice.
    pub(crate) fn queue_map_follow(&mut self, previous: usize) {
        if !self.map.shown || self.current == previous {
            return;
        }
        self.map.follow_target = self.files.path(self.current).filter(|path| {
            matches!(
                self.image_position_at(self.current, path),
                ImagePosition::At { .. }
            )
        });
    }
}

/// The view that shows every pin, at most at [`FIT_MAX_ZOOM`]; `max_zoom` is the map's own
/// (the street map's or the built-in map's, ADR 0028 L9-Q5).
pub fn fitted_view(pins: &[MapPin], width: f64, height: f64, max_zoom: f64) -> Option<MapView> {
    let mut view = MapView::new(width, height, max_zoom)?;
    if let Some((first, rest)) = pins.split_first() {
        let mut min = first.point;
        let mut max = first.point;
        for pin in rest {
            min.x = min.x.min(pin.point.x);
            min.y = min.y.min(pin.point.y);
            max.x = max.x.max(pin.point.x);
            max.y = max.y.max(pin.point.y);
        }
        view.fit(min, max, FIT_MARGIN);
        if view.zoom > FIT_MAX_ZOOM {
            view.zoom = FIT_MAX_ZOOM;
            view.set_size(width, height);
        }
    }
    Some(view)
}

/// The kept view, or the fitted one. A kept zoom above `max_zoom` is drawn at `max_zoom`, and
/// the kept view itself is left as it is, so its zoom comes back with a map that reaches it
/// (L9-Q5).
pub fn shown_view(
    map: &TabMap,
    pins: &[MapPin],
    width: f64,
    height: f64,
    max_zoom: f64,
) -> Option<MapView> {
    let Some(kept) = map.view else {
        return fitted_view(pins, width, height, max_zoom);
    };
    let mut view = MapView::new(width, height, max_zoom)?;
    view.centre = kept.centre;
    view.zoom = kept.zoom.min(max_zoom);
    view.set_size(width, height);
    Some(view)
}

pub fn view_showing(view: MapView, point: WorldPoint) -> Option<MapView> {
    let [x, y] = view.to_screen(point);
    if (PIN_MARGIN..=view.width - PIN_MARGIN).contains(&x)
        && (PIN_MARGIN..=view.height - PIN_MARGIN).contains(&y)
    {
        return None;
    }
    let mut moved = view;
    moved.pan_by(view.width / 2.0 - x, view.height / 2.0 - y);
    (moved != view).then_some(moved)
}

#[cfg(test)]
mod tests {
    use rawstride_map::SOURCE_A_MAX_ZOOM;
    use rawstride_metadata::Rating;

    use crate::catalog_tab::{CatalogFiles, CatalogKind};
    use crate::filter::StarFilter;
    use crate::meta_filter::ImageValues;
    use crate::sort::SortOrder;
    use crate::tabs::{Tabs, ViewMode};

    use super::*;

    fn point(x: f64, y: f64) -> WorldPoint {
        WorldPoint { x, y }
    }

    fn pin(file: usize, x: f64, y: f64) -> MapPin {
        MapPin {
            file,
            point: point(x, y),
        }
    }

    fn kept() -> TabMap {
        TabMap {
            shown: true,
            view: Some(KeptView {
                centre: point(0.125, 0.75),
                zoom: 3.0,
            }),
            only_without: true,
            ..TabMap::default()
        }
    }

    fn built(pins: Vec<MapPin>) -> BuiltClusters {
        let points: Vec<_> = pins.iter().map(|pin| pin.point).collect();
        BuiltClusters {
            index: rawstride_map::ClusterIndex::build(&points, &|| false).unwrap(),
            pins: Arc::new(pins),
            change: Tab::default().change_value(),
            styles: Default::default(),
        }
    }

    fn group(built: &BuiltClusters) -> ClusterKey {
        built.index.query(0.0, point(0.0, 0.0), point(1.0, 1.0))[0].key
    }

    #[test]
    fn another_position_is_one_beyond_the_tolerance_or_one_not_known() {
        let at = |latitude, longitude| ImagePosition::At {
            latitude,
            longitude,
        };
        assert!(!has_other_position(at(20.0, 40.0), 20.0, 40.0));
        assert!(!has_other_position(at(20.00009, 39.99991), 20.0, 40.0));
        assert!(has_other_position(at(20.0002, 40.0), 20.0, 40.0));
        assert!(has_other_position(at(20.0, 39.9998), 20.0, 40.0));
        assert!(!has_other_position(ImagePosition::None, 20.0, 40.0));
        assert!(has_other_position(ImagePosition::Unknown, 20.0, 40.0));
        assert!(has_other_position(ImagePosition::Unreadable, 20.0, 40.0));

        let point = PinAfterWrite::At {
            latitude: 20.0,
            longitude: 40.0,
        };
        assert_eq!(point.position(), Some(at(20.0, 40.0)));
        assert_eq!(PinAfterWrite::None.position(), Some(ImagePosition::None));
        assert_eq!(PinAfterWrite::Keep.position(), None);
    }

    #[test]
    fn a_pins_images_share_the_first_ones_place_within_the_tolerance_only() {
        let at = |latitude, longitude| ImagePosition::At {
            latitude,
            longitude,
        };
        let first = at(20.0, 40.0);
        assert_eq!(same_place([]), None);
        assert_eq!(same_place([first]), Some((20.0, 40.0)));
        // The first image's own position, not a mean.
        let near = [first, at(20.00009, 40.0), at(20.0, 39.99991)];
        assert_eq!(same_place(near), Some((20.0, 40.0)));
        // Outside in latitude only, and in longitude only.
        assert_eq!(same_place([first, first, at(20.0002, 40.0)]), None);
        assert_eq!(same_place([first, first, at(20.0, 39.9998)]), None);
        // Measured from the first: the outer two are too far apart when one of them is first.
        let (low, high) = (at(19.99992, 40.0), at(20.00008, 40.0));
        assert_eq!(same_place([first, low, high]), Some((20.0, 40.0)));
        assert_eq!(same_place([low, first, high]), None);
        for not_known in [
            ImagePosition::None,
            ImagePosition::Unknown,
            ImagePosition::Unreadable,
        ] {
            assert_eq!(same_place([not_known]), None);
            assert_eq!(same_place([not_known, first]), None);
            assert_eq!(same_place([first, not_known]), None);
            assert!(!is_at_place(not_known, 20.0, 40.0));
        }
        assert!(is_at_place(at(20.00009, 39.99991), 20.0, 40.0));
        assert!(!is_at_place(at(20.0002, 40.0), 20.0, 40.0));
        assert!(!is_at_place(at(20.0, 39.9998), 20.0, 40.0));
    }

    #[test]
    fn a_click_on_clusters_from_an_earlier_list_does_nothing() {
        let mut tabs = Tabs::default();
        tabs.open_in_active("photos".into(), vec!["a.jpg".into(), "b.jpg".into()], 0)
            .unwrap();
        let tab = tabs.active_mut().unwrap();
        let mut old = built(vec![pin(0, 0.5, 0.5), pin(1, 0.5, 0.5)]);
        old.change = tab.change_value();
        assert_eq!(cluster_files(tab, &old, group(&old)), [0, 1]);
        tab.exports_hidden.insert("b.jpg".into());
        tab.refilter(true, &|_| None, None);
        assert_eq!(tab.visible, [0]);
        assert!(cluster_files(tab, &old, group(&old)).is_empty());
    }

    #[test]
    fn the_first_splitting_zoom_respects_the_limit_and_coincident_points_do_not_split() {
        let separate = built(vec![pin(0, 0.5, 0.5), pin(1, 0.51, 0.5)]);
        let key = group(&separate);
        assert_eq!(splitting_zoom(&separate, key, 0.6, 12.0), Some(4.0));
        assert_eq!(splitting_zoom(&separate, key, 3.0, 3.0), None);
        assert_eq!(splitting_zoom(&separate, key, 0.6, 3.0), None);
        let coincident = built(vec![pin(0, 0.5, 0.5), pin(1, 0.5, 0.5)]);
        assert_eq!(
            splitting_zoom(&coincident, group(&coincident), 0.0, 12.0),
            None
        );
    }

    #[test]
    fn the_map_uses_only_visible_images_in_their_display_order() {
        let files = [
            "east.arw",
            "missing.arw",
            "unreadable.arw",
            "unknown.arw",
            "west.arw",
            "invalid.arw",
            "filtered.arw",
            "east.jpg",
        ]
        .map(PathBuf::from);
        let mut tabs = Tabs::default();
        tabs.open_in_active("photos".into(), files.to_vec(), 0)
            .unwrap();
        let tab = tabs.active_mut().unwrap();
        tab.filter.stars = StarFilter::Unrated;
        tab.exports_hidden.insert(files[7].clone());
        let at = |longitude| ImagePosition::At {
            latitude: 0.0,
            longitude,
        };
        let positions = [
            at(90.0),
            ImagePosition::None,
            ImagePosition::Unreadable,
            ImagePosition::Unknown,
            at(-90.0),
            at(181.0),
            ImagePosition::Unreadable,
            at(90.0),
        ];
        for (path, position) in files.iter().zip(positions) {
            let values = ImageValues::new(&path.file_name().unwrap().to_string_lossy());
            tab.filter_values.record_known(path, values);
            tab.filter_values.set_known_position(path, position);
        }
        tab.refilter(
            true,
            &|path| {
                (path == files[6]).then_some(Rating {
                    stars: Some(3),
                    ..Rating::default()
                })
            },
            None,
        );
        assert_eq!(tab.visible, [0, 1, 2, 3, 4, 5]);
        tab.visible.reverse();
        tab.map.only_without = true;

        let images = map_images(tab);
        assert_eq!(
            images,
            MapImages {
                pins: Arc::new(vec![pin(4, 0.25, 0.5), pin(0, 0.75, 0.5)]),
                change: tab.change_value(),
                fitted: None,
                without: 2,
                unreadable: 1,
                unknown: 1,
            }
        );
        let indexes = images_without_position(tab);
        assert_eq!(indexes, [5, 1]);
        assert_eq!(indexes.len(), images.without);
        assert_eq!(strip_list(tab), indexes);
        tab.map.only_without = false;
        assert_eq!(strip_list(tab), tab.visible);
    }

    #[test]
    fn a_point_on_the_edge_is_in_the_map_area_and_one_just_outside_is_not() {
        // 1024 points of world at zoom 2: the area is 0.375–0.625 by 0.4375–0.5625.
        let mut view = MapView::new(256.0, 128.0, SOURCE_A_MAX_ZOOM).unwrap();
        view.zoom = 2.0;
        let step = 1.0 / 1024.0;
        for (x, y) in [
            (0.5, 0.5),
            (0.375, 0.5),
            (0.625, 0.5),
            (0.5, 0.4375),
            (0.5, 0.5625),
            (0.375, 0.4375),
            (0.625, 0.5625),
        ] {
            assert!(in_map_area(&view, point(x, y)), "{x}, {y}");
        }
        for (x, y) in [
            (0.375 - step, 0.5),
            (0.625 + step, 0.5),
            (0.5, 0.4375 - step),
            (0.5, 0.5625 + step),
        ] {
            assert!(!in_map_area(&view, point(x, y)), "{x}, {y}");
        }
    }

    #[test]
    fn the_strip_lists_only_the_images_in_the_last_drawn_map_area() {
        let files: Vec<PathBuf> = (0..7).map(|index| format!("{index}.jpg").into()).collect();
        let mut tabs = Tabs::default();
        tabs.open_in_active("photos".into(), files.clone(), 0)
            .unwrap();
        let tab = tabs.active_mut().unwrap();
        let at = |longitude| ImagePosition::At {
            latitude: 0.0,
            longitude,
        };
        let positions = [
            at(-45.0),
            at(45.0),
            at(-46.0),
            at(46.0),
            ImagePosition::None,
            ImagePosition::Unreadable,
            ImagePosition::Unknown,
        ];
        for (path, position) in files.iter().zip(positions) {
            let values = ImageValues::new(&path.display().to_string());
            tab.filter_values.record_known(path, values);
            tab.filter_values.set_known_position(path, position);
        }
        tab.map.only_in_area = true;
        assert_eq!(strip_list(tab), tab.visible, "the map is not drawn yet");

        let mut view = MapView::new(256.0, 128.0, SOURCE_A_MAX_ZOOM).unwrap();
        view.zoom = 2.0;
        let change = tab.change_value();
        tab.map.area = Some(view);
        assert_eq!(strip_list(tab), [0, 1]);
        assert_eq!(tab.change_value(), change, "the pins are not built again");
        // An image that gets a position in the area comes in, and one that loses it leaves.
        tab.filter_values.set_known_position(&files[6], at(10.0));
        tab.filter_values
            .set_known_position(&files[0], ImagePosition::None);
        assert_eq!(strip_list(tab), [1, 6]);

        tab.map.only_in_area = false;
        assert_eq!(strip_list(tab), tab.visible);
    }

    #[test]
    fn relisting_keeps_the_map_state_and_reopening_resets_it() {
        let mut tabs = Tabs::default();
        tabs.open_in_active("photos".into(), vec!["a.jpg".into()], 0)
            .unwrap();
        let tab = tabs.active_mut().unwrap();
        tab.map = kept();
        tab.relist(
            vec!["a.jpg".into(), "b.jpg".into()],
            None,
            &|_| false,
            SortOrder::default(),
            true,
            &|_| None,
            &|_| None,
        )
        .unwrap();
        assert_eq!(tab.map, kept());
        tabs.set_mode(ViewMode::Loupe);
        tabs.set_mode(ViewMode::Grid);
        assert_eq!(tabs.active().unwrap().map, kept());
        tabs.open_in_active("photos".into(), vec!["a.jpg".into()], 0)
            .unwrap();
        assert_eq!(tabs.active().unwrap().map, TabMap::default());
    }

    /// ADR 0028 L5-Q5 (T595): placing goes on only in the active tab showing the map, with the
    /// placing image current and visible.
    #[test]
    fn placing_ends_off_the_map_on_another_image_or_tab_and_when_hidden() {
        let files = ["a.jpg", "b.jpg"].map(PathBuf::from);
        let placing = |tab: &mut Tab| {
            tab.mode = ViewMode::Grid;
            tab.map.shown = true;
            tab.current = 0;
            tab.visible = vec![0, 1];
            tab.map.placing = Some(files[0].clone());
        };
        let mut tabs = Tabs::default();
        tabs.open_in_active("photos".into(), files.to_vec(), 0)
            .unwrap();
        let tab = tabs.active_mut().unwrap();

        placing(tab);
        tab.check_placing(true);
        assert_eq!(tab.map.placing.as_ref(), Some(&files[0]));

        let ends: [&dyn Fn(&mut Tab) -> bool; 6] = [
            &|_| false,
            &|tab| {
                tab.mode = ViewMode::Loupe;
                true
            },
            &|tab| {
                tab.map.shown = false;
                true
            },
            &|tab| {
                tab.current = 1;
                true
            },
            // Hidden by a filter, or removed from the list.
            &|tab| {
                tab.visible = vec![1];
                true
            },
            &|tab| {
                tab.files.take(0);
                tab.visible = vec![0];
                true
            },
        ];
        for (index, end) in ends.iter().enumerate() {
            let mut tab = tab.clone();
            placing(&mut tab);
            let active = end(&mut tab);
            tab.check_placing(active);
            assert_eq!(tab.map.placing, None, "{index}");
        }
    }

    #[test]
    fn replacing_catalog_hits_keeps_the_map_state() {
        let mut tabs = Tabs::default();
        let order = SortOrder::default();
        tabs.open_catalog(
            CatalogKind::Search,
            Default::default(),
            Default::default(),
            order,
            CatalogFiles::default(),
            (0, 0),
        )
        .unwrap();
        tabs.active_mut().unwrap().map = kept();
        let files = CatalogFiles {
            files: crate::catalog_files_at_for_test([(
                PathBuf::from("new.jpg"),
                "disk",
                "",
                true,
                crate::CatalogEntry::default(),
            )]),
            ..CatalogFiles::default()
        };
        tabs.set_catalog_files(tabs.active_index(), order, files, (1, 0))
            .unwrap();
        let tab = tabs.active().unwrap();
        assert_eq!(tab.files.to_vec(), [PathBuf::from("new.jpg")]);
        assert_eq!(tab.map, kept());
    }

    #[test]
    fn fitting_no_pins_shows_the_whole_world() {
        let view = MapView::new(700.0, 500.0, SOURCE_A_MAX_ZOOM).unwrap();
        assert_eq!(
            fitted_view(&[], 700.0, 500.0, SOURCE_A_MAX_ZOOM),
            Some(view)
        );
        assert!(fitted_view(&[], 0.0, 500.0, SOURCE_A_MAX_ZOOM).is_none());
    }

    #[test]
    fn fitting_one_pin_caps_the_zoom_and_keeps_its_centre() {
        let pins = [pin(0, 0.25, 0.75)];
        let view = fitted_view(&pins, 700.0, 500.0, SOURCE_A_MAX_ZOOM).unwrap();
        assert_eq!(view.zoom, 10.0);
        assert_eq!(view.max_zoom, SOURCE_A_MAX_ZOOM);
        assert_eq!(view.centre, pins[0].point);
        assert_eq!(
            shown_view(&TabMap::default(), &pins, 700.0, 500.0, SOURCE_A_MAX_ZOOM),
            Some(view)
        );
    }

    #[test]
    fn fitting_far_apart_pins_leaves_the_margin_on_all_edges() {
        let pins = [pin(0, 0.1, 0.9), pin(1, 0.9, 0.1)];
        let view = fitted_view(&pins, 900.0, 600.0, SOURCE_A_MAX_ZOOM).unwrap();
        let margin = FIT_MARGIN - 1.0;
        for pin in pins {
            let [x, y] = view.to_screen(pin.point);
            assert!((margin..=view.width - margin).contains(&x), "{x}");
            assert!((margin..=view.height - margin).contains(&y), "{y}");
        }
    }

    #[test]
    fn a_kept_view_uses_its_zoom_and_clamps_its_centre_at_the_new_size() {
        let map = kept();
        let pins = [pin(0, 0.75, 0.25)];
        let small = shown_view(&map, &pins, 256.0, 256.0, SOURCE_A_MAX_ZOOM).unwrap();
        let large = shown_view(&map, &pins, 1024.0, 1536.0, SOURCE_A_MAX_ZOOM).unwrap();
        assert_eq!(small.centre, point(0.125, 0.75));
        assert_eq!(large.centre, point(0.25, 0.625));
        assert_eq!(small.zoom, 3.0);
        assert_eq!(large.zoom, 3.0);
        assert!(shown_view(&map, &pins, 256.0, f64::NAN, SOURCE_A_MAX_ZOOM).is_none());
    }

    #[test]
    fn a_kept_zoom_above_the_maps_max_is_drawn_at_the_max_and_kept() {
        let mut map = kept();
        if let Some(view) = &mut map.view {
            view.zoom = 19.0;
        }
        let pins = [pin(0, 0.75, 0.25)];
        let built_in = shown_view(&map, &pins, 700.0, 500.0, SOURCE_A_MAX_ZOOM).unwrap();
        assert_eq!(built_in.zoom, SOURCE_A_MAX_ZOOM);
        assert_eq!(built_in.max_zoom, SOURCE_A_MAX_ZOOM);
        let street = shown_view(&map, &pins, 700.0, 500.0, 19.0).unwrap();
        assert_eq!(street.zoom, 19.0);
        assert_eq!(street.max_zoom, 19.0);
        assert_eq!(map.view.map(|view| view.zoom), Some(19.0));
        let fitted = fitted_view(&[], 700.0, 500.0, 19.0).unwrap();
        assert_eq!(fitted.max_zoom, 19.0);
    }

    #[test]
    fn showing_a_pin_pans_only_as_needed_and_clamps_at_the_world_edge() {
        let mut view = MapView::new(400.0, 400.0, SOURCE_A_MAX_ZOOM).unwrap();
        view.zoom = 3.0;
        assert!(view_showing(view, view.to_world_point([30.0, 200.0])).is_none());

        let outside = point(0.75, 0.625);
        let moved = view_showing(view, outside).unwrap();
        assert_eq!(moved.centre, outside);
        assert_eq!(moved.zoom, view.zoom);

        let edge = point(0.0, 0.5);
        let moved = view_showing(view, edge).unwrap();
        assert_eq!(moved.to_screen(edge), [0.0, 200.0]);
        assert_eq!(moved.zoom, view.zoom);
        assert!(view_showing(moved, edge).is_none());
    }
}
