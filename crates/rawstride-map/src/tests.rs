use super::*;

fn point(x: f64, y: f64) -> WorldPoint {
    WorldPoint { x, y }
}

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}"
    );
}

#[test]
fn projection_and_input_limits() {
    let project = |lat, lon| to_world(LatLon { lat, lon });
    assert_eq!(project(0.0, 0.0), Some(point(0.5, 0.5)));
    assert_eq!(project(0.0, 90.0).unwrap().x, 0.75);
    near(project(45.0, 0.0).unwrap().y, 0.359_725_0, 1e-7);
    near(project(90.0, 0.0).unwrap().y, 0.0, 1e-12);
    let edge = project(-90.0, 180.0).unwrap();
    for axis in [edge.x, edge.y] {
        assert!(axis > 1.0 - 1e-9 && axis < 1.0);
    }
    assert_eq!(project(0.0, -180.0).unwrap().x, 0.0);
    for (lat, lon) in [
        (f64::NAN, 0.0),
        (0.0, f64::INFINITY),
        (90.000_01, 0.0),
        (0.0, -180.000_01),
    ] {
        assert_eq!(project(lat, lon), None);
    }
}

#[test]
fn projection_round_trip() {
    for lat in (-85..=85).step_by(5) {
        for lon in (-180..=179).step_by(7) {
            let p = LatLon {
                lat: f64::from(lat),
                lon: f64::from(lon),
            };
            let back = to_lat_lon(to_world(p).unwrap());
            near(back.lat, p.lat, 1e-9);
            near(back.lon, p.lon, 1e-9);
        }
    }
    assert_eq!(
        to_lat_lon(point(1.5, -10.0)),
        LatLon {
            lat: 90.0,
            lon: 360.0
        }
    );
}

#[test]
fn screen_transforms_are_inverses() {
    let mut view = MapView::new(800.0, 600.0, SOURCE_A_MAX_ZOOM).unwrap();
    for zoom in [0.0, 3.5, 12.0] {
        view.zoom_at(zoom, [400.0, 300.0]);
        for [sx, sy] in [[0.0, 0.0], [650.0, 212.0], [800.0, 600.0], [-4.0, 700.0]] {
            let [x, y] = view.to_screen(view.to_world_point([sx, sy]));
            near(x, sx, 1e-6);
            near(y, sy, 1e-6);
        }
    }
}

#[test]
fn zoom_preserves_pointer_anchor_and_limits_zoom() {
    let mut view = MapView::new(800.0, 600.0, 12.0).unwrap();
    view.zoom_at(3.0, [400.0, 300.0]);
    let pointer = [600.0, 200.0];
    let anchor = view.to_world_point(pointer);
    view.zoom_at(7.25, pointer);
    let [x, y] = view.to_screen(anchor);
    near(x, 600.0, 1e-6);
    near(y, 200.0, 1e-6);
    assert_eq!(view.zoom, 7.25);
    let before = view;
    view.zoom_at(f64::NAN, pointer);
    assert_eq!(view, before);
    view.zoom_at(30.0, pointer);
    assert_eq!(view.zoom, 12.0);
    view.zoom_at(-1.0, pointer);
    assert_eq!(view.zoom, 0.0);
}

#[test]
fn panning_and_resizing_keep_one_world() {
    let mut view = MapView::new(800.0, 600.0, 12.0).unwrap();
    view.pan_by(300.0, -600.0);
    assert_eq!(view.centre, point(0.5, 0.5));
    assert_eq!(
        view.visible_world_rect(),
        (point(0.0, 0.0), point(1.0, 1.0))
    );
    view.zoom_at(5.0, [400.0, 300.0]);
    view.pan_by(-1e6, 0.0);
    let [right, _] = view.to_screen(point(1.0, 1.0));
    near(right, 800.0, 1e-6);
    view.pan_by(0.0, -1e6);
    let [_, bottom] = view.to_screen(point(1.0, 1.0));
    near(bottom, 600.0, 1e-6);
    view.set_size(9000.0, 600.0);
    assert_eq!(view.centre.x, 0.5);
}

#[test]
fn fit_uses_largest_zoom_inside_margin() {
    let mut view = MapView::new(800.0, 600.0, 18.0).unwrap();
    let min = point(0.49, 0.495);
    let max = point(0.51, 0.505);
    let fits = |view: &MapView| {
        [min, max].into_iter().all(|p| {
            let [x, y] = view.to_screen(p);
            (20.0 - 1e-6..=780.0 + 1e-6).contains(&x) && (20.0 - 1e-6..=580.0 + 1e-6).contains(&y)
        })
    };
    view.fit(min, max, 20.0);
    assert!(fits(&view));
    view.zoom_at(view.zoom + 0.01, [400.0, 300.0]);
    assert!(!fits(&view));
    view.fit(min, min, 20.0);
    assert_eq!(view.zoom, 18.0);
    view.fit(min, max, 400.0);
    assert_eq!(view.zoom, 0.0);
}

#[test]
fn invalid_sizes_and_zoom_limit_are_rejected() {
    let mut view = MapView::new(800.0, 600.0, 12.0).unwrap();
    let before = view;
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        for (width, height) in [(bad, 600.0), (800.0, bad)] {
            assert!(MapView::new(width, height, 12.0).is_none());
            view.set_size(width, height);
            assert_eq!(view, before);
        }
    }
    for bad in [23.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(MapView::new(800.0, 600.0, bad).is_none());
    }
}

#[test]
fn visible_tiles_match_strict_overlap_in_distance_order() {
    let mut view = MapView::new(512.0, 512.0, 12.0).unwrap();
    assert_eq!(
        tiles_in_view(&view, 0),
        vec![(TileId { z: 0, x: 0, y: 0 }, [128.0, 128.0, 384.0, 384.0])]
    );
    assert!(tiles_in_view(&view, 30).is_empty());
    assert!(tiles_in_view(&view, 31).is_empty());

    view.set_size(1000.0, 800.0);
    let centre = point(0.3, 0.4);
    view.fit(centre, centre, 0.0);
    view.zoom_at(3.5, [500.0, 400.0]);
    assert_eq!(tile_zoom(&view), 3);
    assert_eq!(view.centre, centre);
    let mut expected = Vec::new();
    for y in 0..8 {
        for x in 0..8 {
            let [left, top] = view.to_screen(point(f64::from(x) / 8.0, f64::from(y) / 8.0));
            let [right, bottom] =
                view.to_screen(point(f64::from(x + 1) / 8.0, f64::from(y + 1) / 8.0));
            if right > 0.0 && left < 1000.0 && bottom > 0.0 && top < 800.0 {
                expected.push((TileId { z: 3, x, y }, [left, top, right, bottom]));
            }
        }
    }
    let distance = |id: TileId| {
        let [x, y] = view.to_screen(point(
            (f64::from(id.x) + 0.5) / 8.0,
            (f64::from(id.y) + 0.5) / 8.0,
        ));
        (x - 500.0).hypot(y - 400.0)
    };
    expected.sort_by(|(a, _), (b, _)| {
        distance(*a)
            .total_cmp(&distance(*b))
            .then_with(|| (a.y, a.x).cmp(&(b.y, b.x)))
    });
    assert!(!expected.is_empty() && expected.len() < 64);
    assert_eq!(tiles_in_view(&view, 3), expected);
}

#[test]
fn tile_edges_and_world_bounds() {
    let mut view = MapView::new(512.0, 512.0, 12.0).unwrap();
    view.zoom_at(2.0, [256.0, 256.0]);
    let ids = |view: &MapView| {
        tiles_in_view(view, 2)
            .into_iter()
            .map(|(id, _)| (id.x, id.y))
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&view), vec![(1, 1), (2, 1), (1, 2), (2, 2)]);
    view.pan_by(1e6, 0.0);
    assert_eq!(ids(&view), vec![(0, 1), (1, 1), (0, 2), (1, 2)]);
    assert_eq!(
        TileId::containing(point(0.5, 0.5), 1),
        Some(TileId { z: 1, x: 1, y: 1 })
    );
    assert_eq!(TileId::containing(point(1.0, 0.0), 1), None);
    assert_eq!(TileId::containing(point(0.0, 0.0), 31), None);
}
