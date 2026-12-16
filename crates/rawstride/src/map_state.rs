//! Per-tab state, positions and framing for the Map view (ADR 0028 L3).

use std::path::PathBuf;

use rawstride_map::{LatLon, MapView, SOURCE_A_MAX_ZOOM, WorldPoint, to_world};

use crate::filter_values::ImagePosition;
use crate::tabs::Tab;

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
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptView {
    pub centre: WorldPoint,
    pub zoom: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapPin {
    pub path: PathBuf,
    pub point: WorldPoint,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapImages {
    pub pins: Vec<MapPin>,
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

fn visible_positions(tab: &Tab) -> impl Iterator<Item = (usize, &PathBuf, Position)> {
    tab.visible.iter().filter_map(|&index| {
        let path = tab.files.get(index)?;
        let position = match tab.filter_values.position(path) {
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
        };
        Some((index, path, position))
    })
}

pub fn map_images(tab: &Tab) -> MapImages {
    let mut images = MapImages::default();
    for (_, path, position) in visible_positions(tab) {
        match position {
            Position::Pin(point) => images.pins.push(MapPin {
                path: path.clone(),
                point,
            }),
            Position::Without => images.without += 1,
            Position::Unreadable => images.unreadable += 1,
            Position::Unknown => images.unknown += 1,
        }
    }
    images
}

pub fn images_without_position(tab: &Tab) -> Vec<usize> {
    visible_positions(tab)
        .filter_map(|(index, _, position)| matches!(position, Position::Without).then_some(index))
        .collect()
}

pub fn fitted_view(pins: &[MapPin], width: f64, height: f64) -> Option<MapView> {
    let mut view = MapView::new(width, height, SOURCE_A_MAX_ZOOM)?;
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

pub fn shown_view(map: &TabMap, pins: &[MapPin], width: f64, height: f64) -> Option<MapView> {
    let Some(kept) = map.view else {
        return fitted_view(pins, width, height);
    };
    let mut view = MapView::new(width, height, SOURCE_A_MAX_ZOOM)?;
    view.centre = kept.centre;
    view.zoom = kept.zoom;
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

    fn pin(path: &str, x: f64, y: f64) -> MapPin {
        MapPin {
            path: path.into(),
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
        }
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
        tabs.open_in_active("photos".into(), files.to_vec(), 0);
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
                pins: vec![pin("west.arw", 0.25, 0.5), pin("east.arw", 0.75, 0.5)],
                without: 2,
                unreadable: 1,
                unknown: 1,
            }
        );
        let indexes = images_without_position(tab);
        assert_eq!(indexes, [5, 1]);
        assert_eq!(indexes.len(), images.without);
    }

    #[test]
    fn relisting_keeps_the_map_state_and_reopening_resets_it() {
        let mut tabs = Tabs::default();
        tabs.open_in_active("photos".into(), vec!["a.jpg".into()], 0);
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
        );
        assert_eq!(tab.map, kept());
        tabs.set_mode(ViewMode::Loupe);
        tabs.set_mode(ViewMode::Grid);
        assert_eq!(tabs.active().unwrap().map, kept());
        tabs.open_in_active("photos".into(), vec!["a.jpg".into()], 0);
        assert_eq!(tabs.active().unwrap().map, TabMap::default());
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
        );
        tabs.active_mut().unwrap().map = kept();
        let files = CatalogFiles {
            paths: vec!["new.jpg".into()],
            ..CatalogFiles::default()
        };
        tabs.set_catalog_files(tabs.active_index(), order, files, (1, 0));
        let tab = tabs.active().unwrap();
        assert_eq!(tab.files, [PathBuf::from("new.jpg")]);
        assert_eq!(tab.map, kept());
    }

    #[test]
    fn fitting_no_pins_shows_the_whole_world() {
        let view = MapView::new(700.0, 500.0, SOURCE_A_MAX_ZOOM).unwrap();
        assert_eq!(fitted_view(&[], 700.0, 500.0), Some(view));
        assert!(fitted_view(&[], 0.0, 500.0).is_none());
    }

    #[test]
    fn fitting_one_pin_caps_the_zoom_and_keeps_its_centre() {
        let pins = [pin("a.jpg", 0.25, 0.75)];
        let view = fitted_view(&pins, 700.0, 500.0).unwrap();
        assert_eq!(view.zoom, 10.0);
        assert_eq!(view.max_zoom, SOURCE_A_MAX_ZOOM);
        assert_eq!(view.centre, pins[0].point);
        assert_eq!(
            shown_view(&TabMap::default(), &pins, 700.0, 500.0),
            Some(view)
        );
    }

    #[test]
    fn fitting_far_apart_pins_leaves_the_margin_on_all_edges() {
        let pins = [pin("a.jpg", 0.1, 0.9), pin("b.jpg", 0.9, 0.1)];
        let view = fitted_view(&pins, 900.0, 600.0).unwrap();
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
        let pins = [pin("a.jpg", 0.75, 0.25)];
        let small = shown_view(&map, &pins, 256.0, 256.0).unwrap();
        let large = shown_view(&map, &pins, 1024.0, 1536.0).unwrap();
        assert_eq!(small.centre, point(0.125, 0.75));
        assert_eq!(large.centre, point(0.25, 0.625));
        assert_eq!(small.zoom, 3.0);
        assert_eq!(large.zoom, 3.0);
        assert!(shown_view(&map, &pins, 256.0, f64::NAN).is_none());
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
