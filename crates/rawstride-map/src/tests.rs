use super::*;
use std::cell::Cell as Counter;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rawstride-map-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn cache_tile(y: u32) -> TileId {
    TileId { z: 3, x: 2, y }
}

fn cache_tile_folder(folder: &Path) -> PathBuf {
    folder
        .join(TileSource::openstreetmap().cache_key())
        .join("3")
        .join("2")
}

fn cache_file_time(path: &Path) -> u64 {
    fs::metadata(path)
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn control(value: &str) -> CacheHeaders {
    CacheHeaders {
        cache_control: Some(value.into()),
        ..CacheHeaders::default()
    }
}

#[test]
fn tile_source_default_and_custom_addresses() {
    let tile = TileId {
        z: 15,
        x: 17_600,
        y: 9_500,
    };
    let source = TileSource::openstreetmap();
    assert_eq!(
        source.template(),
        "https://tile.openstreetmap.org/{z}/{x}/{y}.png"
    );
    assert_eq!(source.attribution(), "© OpenStreetMap contributors");
    assert_eq!(source.max_zoom(), 19);
    assert_eq!(source.host(), "tile.openstreetmap.org");
    assert_eq!(source.path(tile), "/15/17600/9500.png");
    let custom = TileSource::parse("https://a:443/path/{y}?x={x}&zoom={z}", "å\n", 22).unwrap();
    assert_eq!(custom.host(), "a:443");
    assert_eq!(custom.path(tile), "/path/9500?x=17600&zoom=15");
    assert_eq!(custom.attribution(), "å\n");
    assert_eq!(custom.max_zoom(), 22);
}

#[test]
fn tile_source_rejects_bad_templates_and_zoom() {
    for template in [
        "http://a/{z}/{x}/{y}",
        "https:///{z}/{x}/{y}",
        "https://{z}.a/{x}/{y}",
        "https://a/{z}/{x}/{y}/{z}",
        "https://a/{z}/{x}",
        "https://a/{z}/{x}/{y}/{s}",
        "https://a/{z}/{x}/{y}/ ",
        "https://a/{z}/{x}/{y}/å",
        "https://a/{z}/{x}/{y}/\x7f",
        "https://a/{z}/{x}/{y}}",
        "https://a/{z}/{x}/{y}{",
        "a",
    ] {
        assert_eq!(TileSource::parse(template, "", 19), None, "{template:?}");
    }
    assert_eq!(TileSource::parse("https://a/{z}/{x}/{y}", "", 23), None);
}

#[test]
fn tile_source_keys_use_fnv1a_of_the_template() {
    let default = TileSource::openstreetmap();
    let custom = TileSource::parse("https://a/{z}/{x}/{y}", "", 0).unwrap();
    assert_eq!(default.cache_key(), "5eadd9700772b9dc");
    assert_ne!(default.cache_key(), custom.cache_key());
    assert_eq!(
        custom.cache_key(),
        TileSource::parse(custom.template(), "New credit", 22)
            .unwrap()
            .cache_key()
    );
    assert_eq!(tile_source::fnv1a(b"a"), 0xaf63dc4c8601ec8c);
}

#[test]
fn tile_freshness_prefers_cache_control_and_saturates() {
    let now = 100;
    for (value, age) in [
        ("max-age=86400", 86_400),
        (" Max-Age=86400, public ", 86_400),
        ("max-age=\"5\"", 7 * 86_400),
        ("max-age=+5", 7 * 86_400),
        ("max-age=18446744073709551616", 7 * 86_400),
        ("no-cache", 0),
        ("no-store", 0),
        ("max-age=0", 0),
        ("max-age=600, NO-CACHE", 0),
        ("no-store, max-age=600", 0),
    ] {
        assert_eq!(fresh_until(&control(value), now), now + age, "{value}");
    }
    assert_eq!(
        fresh_until(&control("max-age=18446744073709551615"), now),
        u64::MAX
    );
    assert_eq!(fresh_until(&CacheHeaders::default(), now), now + 7 * 86_400);
    assert_eq!(fresh_until(&CacheHeaders::default(), u64::MAX), u64::MAX);
}

#[test]
fn tile_freshness_parses_only_imf_fixdates() {
    let example = "Sun, 06 Nov 1994 08:49:37 GMT";
    let expiry = 784_111_777;
    let now = expiry - 1000;
    let mut headers = CacheHeaders {
        expires: Some(example.into()),
        ..CacheHeaders::default()
    };
    assert_eq!(fresh_until(&headers, now), expiry);
    assert_eq!(fresh_until(&headers, expiry + 1), expiry + 1);
    headers.cache_control = Some("max-age=5".into());
    assert_eq!(fresh_until(&headers, now), now + 5);
    headers.cache_control = Some("max-age=\"5\"".into());
    assert_eq!(fresh_until(&headers, now), expiry);
    headers.cache_control = None;
    headers.expires = Some("Fri, 29 Feb 2000 00:00:00 GMT".into());
    assert_eq!(fresh_until(&headers, now), 951_782_400);
    for value in [
        "Sun, 30 Feb 2000 08:49:37 GMT",
        "Sun, 29 Feb 2100 08:49:37 GMT",
        "Sunday, 06-Nov-94 08:49:37 GMT",
        "Fry, 06 Nov 1994 08:49:37 GMT",
        "Sun, 6 Nov 1994 08:49:37 GMT",
        "Sun, 06 Nov 1994 24:49:37 GMT",
        "Sun, 06 Nov 1994 08:60:37 GMT",
        "Sun, 06 Nov 1994 08:49:60 GMT",
    ] {
        headers.expires = Some(value.into());
        assert_eq!(fresh_until(&headers, now), now + 7 * 86_400, "{value}");
    }
}

#[test]
fn tile_cache_reopens_shows_stale_tiles_and_refreshes_validators() {
    let folder = temp_dir("cache-reopen");
    let source = TileSource::openstreetmap();
    let tile = cache_tile(0);
    let mut cache = TileCache::open(&folder, &source, 100).unwrap();
    let mut headers = control("max-age=10");
    headers.etag = Some("W/\"original\"".into());
    headers.last_modified = Some("Sun, 06 Nov 1994 08:49:37 GMT".into());
    cache.store(tile, b"tile", &headers, 100).unwrap();
    drop(cache);

    let mut cache = TileCache::open(&folder, &source, 100).unwrap();
    let fresh = cache.get(tile, 109).unwrap();
    assert_eq!(fresh.bytes, b"tile");
    assert!(fresh.fresh);
    assert_eq!(fresh.etag, headers.etag);
    assert_eq!(fresh.last_modified, headers.last_modified);
    assert!(!cache.get(tile, 110).unwrap().fresh);

    let mut revalidated = control("max-age=20");
    revalidated.etag = Some("\"changed = tag\"".into());
    cache.refresh(tile, &revalidated, 111).unwrap();
    let refreshed = cache.get(tile, 112).unwrap();
    assert!(refreshed.fresh);
    assert_eq!(refreshed.bytes, b"tile");
    assert_eq!(refreshed.etag, revalidated.etag);
    assert_eq!(refreshed.last_modified, headers.last_modified);
    assert_eq!(
        cache_file_time(&cache_tile_folder(&folder).join("0.txt")),
        111
    );
    cache.refresh(cache_tile(1), &revalidated, 113).unwrap();
    assert!(cache.get(cache_tile(1), 114).is_none());
    cache
        .store(cache_tile(2), b"stale", &control("no-store"), 115)
        .unwrap();
    assert!(!cache.get(cache_tile(2), 116).unwrap().fresh);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_evicts_oldest_with_tile_id_as_tiebreaker() {
    let folder = temp_dir("cache-lru");
    let mut cache = TileCache::open(&folder, &TileSource::openstreetmap(), 3).unwrap();
    let headers = CacheHeaders::default();
    cache.store(cache_tile(1), b"b", &headers, 101).unwrap();
    cache.store(cache_tile(2), b"c", &headers, 102).unwrap();
    cache.store(cache_tile(3), b"d", &headers, 103).unwrap();
    cache.get(cache_tile(1), 102).unwrap();
    cache.store(cache_tile(0), b"a", &headers, 100).unwrap();
    assert!(cache.get(cache_tile(1), 104).is_none());
    for y in [0, 2, 3] {
        assert!(cache.get(cache_tile(y), 105).is_some());
    }
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_preserves_an_oversized_tile_alone() {
    let folder = temp_dir("cache-oversized");
    let mut cache = TileCache::open(&folder, &TileSource::openstreetmap(), 2).unwrap();
    let headers = CacheHeaders::default();
    cache.store(cache_tile(1), b"a", &headers, 100).unwrap();
    cache.store(cache_tile(2), b"large", &headers, 101).unwrap();
    assert!(cache.get(cache_tile(1), 102).is_none());
    assert_eq!(cache.get(cache_tile(2), 103).unwrap().bytes, b"large");
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_replaces_the_accounted_size_on_store() {
    let folder = temp_dir("cache-replace");
    let mut cache = TileCache::open(&folder, &TileSource::openstreetmap(), 3).unwrap();
    let headers = CacheHeaders::default();
    cache.store(cache_tile(1), b"ab", &headers, 100).unwrap();
    cache.store(cache_tile(2), b"c", &headers, 101).unwrap();
    cache.store(cache_tile(1), b"a", &headers, 102).unwrap();
    cache.store(cache_tile(3), b"d", &headers, 103).unwrap();
    assert_eq!(cache.get(cache_tile(1), 104).unwrap().bytes, b"a");
    assert!(cache.get(cache_tile(2), 105).is_some());
    assert!(cache.get(cache_tile(3), 106).is_some());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_uses_the_sidecar_mtime_after_reopening() {
    let folder = temp_dir("cache-mtime");
    let source = TileSource::openstreetmap();
    let headers = CacheHeaders::default();
    let mut cache = TileCache::open(&folder, &source, 2).unwrap();
    cache.store(cache_tile(1), b"a", &headers, 100).unwrap();
    cache.store(cache_tile(2), b"b", &headers, 101).unwrap();
    let sidecar = cache_tile_folder(&folder).join("1.txt");
    assert_eq!(cache_file_time(&sidecar), 100);
    drop(cache);

    let mut cache = TileCache::open(&folder, &source, 2).unwrap();
    cache.get(cache_tile(1), 102).unwrap();
    assert_eq!(cache_file_time(&sidecar), 102);
    cache.get(cache_tile(1), 103).unwrap();
    assert_eq!(cache_file_time(&sidecar), 102);
    drop(cache);

    let mut cache = TileCache::open(&folder, &source, 2).unwrap();
    cache.store(cache_tile(3), b"c", &headers, 104).unwrap();
    assert!(cache.get(cache_tile(2), 105).is_none());
    assert!(cache.get(cache_tile(1), 106).is_some());
    assert_eq!(cache_file_time(&sidecar), 106);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_removes_orphans_and_sidecars_without_freshness() {
    let folder = temp_dir("cache-orphans");
    let tiles = cache_tile_folder(&folder);
    fs::create_dir_all(&tiles).unwrap();
    fs::write(tiles.join("1.png"), b"a").unwrap();
    fs::write(tiles.join("2.png"), b"b").unwrap();
    fs::write(
        tiles.join("2.txt"),
        "fresh_until = invalid\netag = \"abc\"\n",
    )
    .unwrap();
    fs::write(tiles.join("3.txt"), "fresh_until = 1000\n").unwrap();
    fs::write(tiles.join("4.png"), b"d").unwrap();
    fs::write(
        tiles.join("4.txt"),
        "fresh_until = 1000\nunknown = ignore\netag =  \"abc\" = x \n",
    )
    .unwrap();
    let mut cache = TileCache::open(&folder, &TileSource::openstreetmap(), 100).unwrap();
    assert!(!tiles.join("1.png").exists());
    assert!(!tiles.join("3.txt").exists());
    assert!(tiles.join("2.txt").exists());
    assert!(cache.get(cache_tile(2), 100).is_none());
    assert!(!tiles.join("2.png").exists());
    assert!(!tiles.join("2.txt").exists());
    let tile = cache.get(cache_tile(4), 101).unwrap();
    assert_eq!(tile.etag.as_deref(), Some(" \"abc\" = x "));
    assert_eq!(tile.last_modified, None);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_removes_only_old_temporary_files() {
    let folder = temp_dir("cache-tmp");
    let tiles = cache_tile_folder(&folder);
    fs::create_dir_all(&tiles).unwrap();
    let old = tiles.join("0.png.10.tmp");
    let young = tiles.join("1.txt.10.tmp");
    File::create(&old)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(7200))
        .unwrap();
    fs::write(&young, b"working").unwrap();
    TileCache::open(&folder, &TileSource::openstreetmap(), 0).unwrap();
    assert!(!old.exists());
    assert!(young.exists());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_finds_tiles_from_another_instance_and_removes_them() {
    let folder = temp_dir("cache-shared");
    let source = TileSource::openstreetmap();
    let mut first = TileCache::open(&folder, &source, 100).unwrap();
    let mut second = TileCache::open(&folder, &source, 100).unwrap();
    let tile = cache_tile(1);
    second
        .store(tile, b"shared", &CacheHeaders::default(), 100)
        .unwrap();
    assert_eq!(first.get(tile, 101).unwrap().bytes, b"shared");
    first.remove(tile).unwrap();
    first.remove(tile).unwrap();
    assert!(second.get(tile, 102).is_none());
    assert!(cache_tile_folder(&folder).is_dir());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_readers_see_consistent_pairs_during_replacement() {
    let folder = temp_dir("cache-concurrent");
    let source = TileSource::openstreetmap();
    let tile = cache_tile(1);
    let mut writer = TileCache::open(&folder, &source, 100).unwrap();
    let mut reader = TileCache::open(&folder, &source, 100).unwrap();
    let store = |writer: &mut TileCache, version: u64| {
        let version_text = version.to_string();
        let headers = CacheHeaders {
            etag: Some(version_text.clone()),
            ..CacheHeaders::default()
        };
        writer
            .store(tile, version_text.as_bytes(), &headers, 100 + version)
            .unwrap();
    };
    store(&mut writer, 0);
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            start.wait();
            for version in 1..32 {
                store(&mut writer, version);
            }
        });
        start.wait();
        for now in 200..232 {
            let kept = reader.get(tile, now).unwrap();
            assert_eq!(kept.bytes, kept.etag.unwrap().as_bytes());
        }
    });
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_limits_addresses_separately_and_empties_all() {
    let folder = temp_dir("cache-all");
    let mut first = TileCache::open(&folder, &TileSource::openstreetmap(), 1).unwrap();
    let custom = TileSource::parse("https://a/{z}/{x}/{y}", "", 20).unwrap();
    let mut second = TileCache::open(&folder, &custom, 1).unwrap();
    let headers = CacheHeaders::default();
    first.store(cache_tile(1), b"a", &headers, 100).unwrap();
    second.store(cache_tile(1), b"b", &headers, 101).unwrap();
    second.store(cache_tile(2), b"c", &headers, 102).unwrap();
    assert_eq!(first.get(cache_tile(1), 103).unwrap().bytes, b"a");
    assert_eq!(second.get(cache_tile(2), 104).unwrap().bytes, b"c");
    assert!(second.get(cache_tile(1), 105).is_none());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
    TileCache::empty_all(&folder).unwrap();
    assert!(folder.is_dir());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    TileCache::empty_all(&folder.join("missing")).unwrap();
    assert!(!folder.join("missing").exists());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_store_returns_an_error_for_a_blocked_zoom_folder() {
    let folder = temp_dir("cache-blocked-zoom");
    let source = TileSource::openstreetmap();
    let mut cache = TileCache::open(&folder, &source, 100).unwrap();
    fs::write(folder.join(source.cache_key()).join("3"), b"obstacle").unwrap();
    assert!(
        cache
            .store(cache_tile(1), b"a", &CacheHeaders::default(), 100)
            .is_err()
    );
    assert!(cache.get(cache_tile(1), 101).is_none());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_failed_replacement_removes_files_and_temporaries() {
    let folder = temp_dir("cache-failed-write");
    let mut cache = TileCache::open(&folder, &TileSource::openstreetmap(), 1).unwrap();
    let headers = CacheHeaders::default();
    let tile = cache_tile(1);
    cache.store(tile, b"a", &headers, 100).unwrap();
    let tiles = cache_tile_folder(&folder);
    let txt = tiles.join("1.txt");
    fs::remove_file(&txt).unwrap();
    fs::create_dir(&txt).unwrap();
    assert!(cache.store(tile, b"b", &headers, 101).is_err());
    assert!(!tiles.join("1.png").exists());
    assert!(!txt.is_file());
    assert!(
        fs::read_dir(&tiles)
            .unwrap()
            .all(|entry| entry.unwrap().path().extension().unwrap() != "tmp")
    );
    fs::remove_dir(&txt).unwrap();
    cache.store(cache_tile(2), b"c", &headers, 102).unwrap();
    assert_eq!(cache.get(cache_tile(2), 103).unwrap().bytes, b"c");
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_cache_failed_refresh_preserves_the_previous_pair() {
    let folder = temp_dir("cache-failed-refresh");
    let mut cache = TileCache::open(&folder, &TileSource::openstreetmap(), 10).unwrap();
    let tile = cache_tile(1);
    cache.store(tile, b"a", &control("max-age=5"), 100).unwrap();
    assert!(
        cache
            .refresh(tile, &control("max-age=50"), u64::MAX)
            .is_err()
    );
    let kept = cache.get(tile, 106).unwrap();
    assert_eq!(kept.bytes, b"a");
    assert!(!kept.fresh);
    assert_eq!(fs::read_dir(cache_tile_folder(&folder)).unwrap().count(), 2);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tile_colours_keep_hue_and_alpha_in_both_themes() {
    let pixels = [
        0, 0, 0, 17, 255, 255, 255, 32, 0, 0, 255, 128, 0, 128, 0, 255,
    ];
    for (theme, expected) in [
        (
            TileTheme::Dark,
            [
                0, 0, 0, 17, 224, 224, 224, 32, 28, 28, 196, 128, 14, 99, 14, 255,
            ],
        ),
        (
            TileTheme::Light,
            [
                0, 0, 0, 17, 255, 255, 255, 32, 32, 32, 223, 128, 16, 112, 16, 255,
            ],
        ),
    ] {
        let mut actual = pixels;
        tile_colours(&mut actual, theme);
        for (index, (got, want)) in actual.into_iter().zip(expected).enumerate() {
            assert!(
                got.abs_diff(want) <= u8::from(index % 4 != 3),
                "{theme:?}, channel {index}: {got} != {want}"
            );
        }
        let mut partial = [0, 128, 255, 100, 8];
        tile_colours(&mut partial, theme);
        assert_eq!(partial, [0, 128, 255, 100, 8]);
    }
}

#[test]
fn a_dark_theme_tile_is_light_and_not_inverted() {
    let mut pixels = [255, 255, 255, 200, 0, 0, 0, 60];
    tile_colours(&mut pixels, TileTheme::Dark);
    assert_eq!(pixels, [224, 224, 224, 200, 0, 0, 0, 60]);
}

fn point(x: f64, y: f64) -> WorldPoint {
    WorldPoint { x, y }
}

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}"
    );
}

fn rectangles_intersect(a: ([f32; 2], [f32; 2]), b: ([f32; 2], [f32; 2])) -> bool {
    let (a_min, a_max) = a;
    let (b_min, b_max) = b;
    a_min[0] <= b_max[0] && b_min[0] <= a_max[0] && a_min[1] <= b_max[1] && b_min[1] <= a_max[1]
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

fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<WorldPoint> {
    vec![point(x0, y0), point(x1, y0), point(x1, y1), point(x0, y1)]
}

fn twice_area(points: &[WorldPoint]) -> f64 {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - a.y * b.x)
        .sum()
}

fn point_distance(a: WorldPoint, b: WorldPoint) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

#[test]
fn simplify_line_keeps_endpoints_and_zigzag_corners() {
    let line = [point(0.0, 0.0), point(0.5, 0.5), point(1.0, 1.0)];
    let ends = [line[0], line[2]];
    assert_eq!(simplify_line(&line, 0.0), ends);
    assert_eq!(simplify_line(&line, f64::NAN), ends);
    assert_eq!(simplify_line(&line, -1.0), ends);
    let zigzag: Vec<_> = (0..5)
        .map(|i| point(f64::from(i) / 4.0, f64::from(i % 2) * 0.1))
        .collect();
    assert_eq!(simplify_line(&zigzag, 0.05), zigzag);
}

#[test]
fn simplify_line_keeps_every_input_within_tolerance() {
    let line: Vec<_> = (0..200)
        .map(|i| {
            let x = f64::from(i) / 199.0;
            point(x, 0.5 + 0.2 * (20.0 * x).sin() + 0.05 * (70.0 * x).cos())
        })
        .collect();
    let tolerance = 0.007;
    let simplified = simplify_line(&line, tolerance);
    assert!(simplified.len() < line.len());
    for p in line {
        assert!(
            simplified.windows(2).any(|pair| {
                let (a, b) = (pair[0], pair[1]);
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let t =
                    (((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                point_distance(p, point(a.x + t * dx, a.y + t * dy)) <= tolerance
            }),
            "{p:?}"
        );
    }
}

#[test]
fn simplify_ring_retains_start_and_corners_or_collapses() {
    let ring = [
        point(0.0, 0.0),
        point(0.5, 0.0),
        point(1.0, 0.0),
        point(1.0, 0.5),
        point(1.0, 1.0),
        point(0.5, 1.0),
        point(0.0, 1.0),
        point(0.0, 0.5),
    ];
    let expected = square(0.0, 0.0, 1.0, 1.0);
    assert_eq!(simplify_ring(&ring, 0.01), expected);
    assert_eq!(simplify_ring(&ring, f64::NAN), expected);
    assert!(simplify_ring(&square(0.0, 0.0, 0.001, 0.001), 0.01).is_empty());
}

#[test]
fn clip_convex_polygons_to_a_closed_rectangle() {
    let min = point(0.25, 0.0);
    let max = point(0.75, 1.0);
    let half_outside = [point(0.0, 0.0), point(0.5, 0.0), point(0.25, 1.0)];
    near(
        twice_area(&clip_polygon(&half_outside, min, max)).abs() / 2.0,
        0.125,
        1e-12,
    );
    let inside = [point(0.25, 0.0), point(0.5, 0.0), point(0.25, 1.0)];
    assert_eq!(clip_polygon(&inside, min, max), inside);
    assert!(clip_polygon(&inside, point(0.75, 0.0), point(1.0, 1.0)).is_empty());
    assert!(clip_polygon(&inside, point(0.5, 0.0), point(1.0, 1.0)).is_empty());
}

#[test]
fn clip_line_joins_segments_and_splits_outside_excursions() {
    let min = point(0.25, 0.25);
    let max = point(0.75, 0.75);
    let line = [
        point(0.0, 0.375),
        point(0.5, 0.375),
        point(1.0, 0.375),
        point(1.0, 0.625),
        point(0.0, 0.625),
    ];
    let expected = vec![
        vec![point(0.25, 0.375), point(0.5, 0.375), point(0.75, 0.375)],
        vec![point(0.75, 0.625), point(0.25, 0.625)],
    ];
    assert_eq!(clip_line(&line, min, max), expected);
    assert_eq!(clip_line(&expected[0], min, max), expected[..1]);
    let repeated = [point(0.5, 0.5), point(0.5, 0.5), point(0.5, 0.625)];
    assert_eq!(clip_line(&repeated, min, max), [repeated.to_vec()]);
    assert!(clip_line(&repeated[..2], min, max).is_empty());
    let tangent = [point(0.0, 0.5), point(0.5, 1.0)];
    assert!(clip_line(&tangent, min, max).is_empty());
}

fn assert_triangulation_area(outer: &[WorldPoint], holes: &[Vec<WorldPoint>]) {
    let points: Vec<_> = outer
        .iter()
        .chain(holes.iter().flatten())
        .copied()
        .collect();
    let expected =
        twice_area(outer).abs() - holes.iter().map(|hole| twice_area(hole).abs()).sum::<f64>();
    let triangles = triangulate(outer, holes).expect("valid polygon should triangulate");
    let actual = triangles
        .into_iter()
        .map(|indices| {
            let [a, b, c] = indices.map(|i| points[i as usize]);
            let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            assert!(area > 0.0, "{indices:?}");
            area
        })
        .sum::<f64>();
    near(actual, expected, expected * 1e-9);
}

#[test]
fn triangulates_convex_and_concave_polygons_and_holes_in_both_windings() {
    let mut comb = square(0.0, 0.0, 1.0, 0.25);
    for tooth in (0..20).rev() {
        let left = f64::from(tooth * 2 + 1) / 41.0;
        let right = f64::from(tooth * 2 + 2) / 41.0;
        let i = comb.len() - 1;
        comb.splice(
            i..i,
            [
                point(right, 0.25),
                point(right, 0.75),
                point(left, 0.75),
                point(left, 0.25),
            ],
        );
    }
    let outer = square(0.0, 0.0, 1.0, 1.0);
    let convex_with_extra_points = vec![
        point(0.0, 0.0),
        point(0.0, 0.0),
        point(0.5, 0.0),
        point(1.0, 0.0),
        point(1.0, 1.0),
        point(0.0, 1.0),
    ];
    // These holes share a horizontal band so the second ray can hit the first hole.
    let first = square(0.1, 0.15, 0.4, 0.4);
    let second = square(0.6, 0.1, 0.85, 0.45);
    // The notch blocks the bridge to the endpoint of the ray's first hit.
    let notched = vec![
        point(0.0, 0.1),
        point(0.95, 0.1),
        point(0.99, 0.95),
        point(0.68, 0.95),
        point(0.65, 0.64),
        point(0.58, 0.95),
        point(0.0, 0.95),
    ];
    let left_hole = vec![point(0.15, 0.4), point(0.3, 0.5), point(0.15, 0.6)];
    let cases = [
        (convex_with_extra_points, vec![]),
        (comb, vec![]),
        (outer.clone(), vec![first.clone()]),
        (outer, vec![first, second]),
        (notched, vec![left_hole]),
    ];
    for (mut outer, mut holes) in cases {
        for _ in 0..2 {
            assert_triangulation_area(&outer, &holes);
            outer.reverse();
            for hole in &mut holes {
                hole.reverse();
            }
        }
    }
}

#[test]
fn triangulates_a_star_with_fifty_thousand_points() {
    let points: Vec<_> = (0..50_000)
        .map(|i| {
            let angle = std::f64::consts::TAU * f64::from(i) / 50_000.0;
            let radius = if i % 2 == 0 { 0.48 } else { 0.27 };
            point(0.5 + radius * angle.cos(), 0.5 + radius * angle.sin())
        })
        .collect();
    assert_triangulation_area(&points, &[]);
}

#[test]
fn triangulation_handles_degenerate_and_invalid_rings() {
    let figure_eight = [
        point(0.0, 0.0),
        point(1.0, 1.0),
        point(1.0, 0.0),
        point(0.0, 1.0),
    ];
    let _ = triangulate(&figure_eight, &[]);
    let outer = square(0.1, 0.1, 0.8, 0.8);
    assert!(triangulate(&outer, &[square(0.86, 0.2, 0.95, 0.5)]).is_none());
    assert!(triangulate(&outer, &[square(0.2, 0.1, 0.5, 0.5)]).is_none());
    assert!(triangulate(&outer, &[square(0.2, 0.2, f64::NAN, 0.5)]).is_none());
    let straight = [point(0.0, 0.0), point(0.25, 0.25), point(0.5, 0.5)];
    assert_eq!(triangulate(&straight, &[]), Some(Vec::new()));
}

fn map_fixture() -> ([LevelIn; 2], [PlaceIn; 3]) {
    let zooms = [(0.0, 1), (3.0, 3)];
    let levels = zooms.map(|(min_zoom, grid_zoom)| {
        let lake = square(0.46, 0.46, 0.54, 0.54);
        LevelIn {
            min_zoom,
            grid_zoom,
            fills: vec![
                FillIn {
                    layer: Layer::Land,
                    outer: square(0.4, 0.4, 0.6, 0.6),
                    holes: vec![lake.clone()],
                },
                FillIn {
                    layer: Layer::Lake,
                    outer: lake,
                    holes: vec![],
                },
            ],
            lines: vec![
                LineIn {
                    layer: Layer::Coast,
                    points: vec![point(0.4, 0.5), point(0.6, 0.5)],
                },
                LineIn {
                    layer: Layer::Border,
                    points: vec![point(0.5, 0.4), point(0.5, 0.6)],
                },
            ],
        }
    });
    let places = [
        (point(0.0, 1.0), "Lake Town", 0.0, 0, 123_456),
        (point(0.41, 0.44), "Åvik", 2.5, 7, 42),
        (point(1.0, 0.0), "East Town", 4.0, 20, 1),
    ]
    .map(|(position, name, min_zoom, rank, population)| PlaceIn {
        position,
        name: name.into(),
        min_zoom,
        rank,
        population,
    });
    (levels, places)
}

fn all_cells(map: &MapData<'_>, level: usize) -> Vec<CellRef> {
    map.cells_intersecting(level, point(0.0, 0.0), point(1.0, 1.0))
}

fn mesh_area(mesh: &FillMesh) -> f64 {
    mesh.triangles
        .iter()
        .map(|indices| {
            let [a, b, c] = indices.map(|i| mesh.vertices[usize::from(i)]);
            let twice = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            assert_ne!(twice, 0.0);
            twice.abs() / 2.0
        })
        .sum()
}

#[test]
fn map_round_trip_preserves_geometry_places_and_closed_cell_queries() {
    let (levels, places) = map_fixture();
    let bytes = write(&levels, &places).unwrap();
    assert_eq!(write(&levels, &places).unwrap(), bytes);
    let map = MapData::read(&bytes).unwrap();
    assert_eq!(map.level_count(), 2);
    assert_eq!(map.level_min_zoom(0), Some(0.0));
    assert_eq!(map.level_min_zoom(1), Some(3.0));
    assert_eq!(map.level_min_zoom(2), None);
    for (zoom, level) in [
        (-0.1, None),
        (0.0, Some(0)),
        (0.1, Some(0)),
        (2.9, Some(0)),
        (3.0, Some(1)),
        (3.1, Some(1)),
    ] {
        assert_eq!(map.level_for_zoom(zoom), level);
    }
    assert_eq!(map.places().len(), places.len());
    for (decoded, source) in map.places().iter().zip(places) {
        assert_eq!(
            (
                &decoded.name,
                decoded.min_zoom,
                decoded.rank,
                decoded.population
            ),
            (
                &source.name,
                source.min_zoom,
                source.rank,
                source.population
            )
        );
        assert!(point_distance(decoded.position, source.position) <= 2.0_f64.powi(-31));
    }

    for (level, source) in levels.iter().enumerate() {
        let size = 1.0 / f64::from(1_u32 << source.grid_zoom);
        let step = size / 65_535.0;
        let refs: Vec<_> = (0..4).map(|index| CellRef { level, index }).collect();
        assert_eq!(all_cells(&map, level), refs);
        assert_eq!(
            map.cells_intersecting(level, point(0.5, 0.5), point(0.5, 0.5)),
            refs
        );
        assert_eq!(
            map.cells_intersecting(level, point(0.49, 0.5), point(0.49, 0.51)),
            [refs[0], refs[2]]
        );
        assert!(
            map.cells_intersecting(level, point(f64::NAN, 0.0), point(1.0, 1.0))
                .is_empty()
        );
        assert!(
            map.cells_intersecting(level, point(0.6, 0.0), point(0.5, 1.0))
                .is_empty()
        );
        assert!(
            map.cells_intersecting(level, point(1.01, 0.0), point(1.1, 1.0))
                .is_empty()
        );

        for (i, cell_ref) in refs.into_iter().enumerate() {
            let x = if i % 2 == 0 { 0.5 - size } else { 0.5 };
            let y = if i < 2 { 0.5 - size } else { 0.5 };
            let (min, max) = (point(x, y), point(x + size, y + size));
            let cell = map.cell(cell_ref).unwrap();
            assert_eq!(cell.fills.len(), 2);
            assert_eq!(cell.lines.len(), 2);
            for (mesh, fill) in cell.fills.iter().zip(&source.fills) {
                assert_eq!(mesh.layer, fill.layer);
                let lake = 0.04_f64.powi(2);
                let area = if mesh.layer == Layer::Lake {
                    lake
                } else {
                    0.1_f64.powi(2) - lake
                };
                near(mesh_area(mesh), area, 4.0 * size * step);

                let input: Vec<_> = fill
                    .outer
                    .iter()
                    .chain(fill.holes.iter().flatten())
                    .copied()
                    .collect();
                let unquantised: Vec<_> = triangulate(&fill.outer, &fill.holes)
                    .unwrap()
                    .into_iter()
                    .flat_map(|indices| clip_polygon(&indices.map(|i| input[i as usize]), min, max))
                    .collect();
                for &p in &mesh.vertices {
                    assert!((min.x..=max.x).contains(&p.x) && (min.y..=max.y).contains(&p.y));
                    assert!(unquantised.iter().any(|&q| point_distance(p, q) <= step));
                }
            }

            let coast_end = if i % 2 == 0 { 0.4 } else { 0.6 };
            let border_end = if i < 2 { 0.4 } else { 0.6 };
            let centre = point(0.5, 0.5);
            let coast_end = point(coast_end, 0.5);
            let border_end = point(0.5, border_end);
            let coast = if i % 2 == 0 {
                [coast_end, centre]
            } else {
                [centre, coast_end]
            };
            let border = if i < 2 {
                [border_end, centre]
            } else {
                [centre, border_end]
            };
            for (piece, (layer, expected)) in cell
                .lines
                .iter()
                .zip([(Layer::Coast, coast), (Layer::Border, border)])
            {
                assert_eq!(piece.layer, layer);
                assert_eq!(piece.points.len(), expected.len());
                for (&p, q) in piece.points.iter().zip(expected) {
                    if q == centre {
                        assert_eq!(p, q);
                    }
                    assert!(point_distance(p, q) <= step);
                }
            }
        }
    }
}

#[test]
fn writer_refuses_unrepresentable_geometry_and_metadata() {
    let fills = (0..128)
        .flat_map(|y| {
            (0..128).map(move |x| {
                let x = f64::from(x) / 128.0;
                let y = f64::from(y) / 128.0;
                FillIn {
                    layer: Layer::Land,
                    outer: square(x, y, x + 0.003, y + 0.003),
                    holes: vec![],
                }
            })
        })
        .collect();
    let mut too_large = LevelIn {
        min_zoom: 0.0,
        grid_zoom: 0,
        fills,
        lines: vec![],
    };
    assert_eq!(
        write(std::slice::from_ref(&too_large), &[]),
        Err(DataError::TooManyPoints {
            level: 0,
            x: 0,
            y: 0
        })
    );
    too_large.fills.clear();
    too_large.lines.push(LineIn {
        layer: Layer::Shore,
        points: (0..65_536)
            .map(|i| point(f64::from(i) / 65_535.0, 1.0))
            .collect(),
    });
    assert_eq!(
        write(&[too_large], &[]),
        Err(DataError::TooManyPoints {
            level: 0,
            x: 0,
            y: 0
        })
    );

    let (mut levels, mut places) = map_fixture();
    places[0].name = "å".repeat(128);
    assert_eq!(write(&levels, &places), Err(DataError::NameTooLong));
    places[0].name.clear();
    places[0].position.x = f64::INFINITY;
    assert_eq!(write(&levels, &places), Err(DataError::BadPlace));
    levels[1].min_zoom = levels[0].min_zoom;
    assert_eq!(write(&levels, &[]), Err(DataError::BadLevel));
    levels[1].min_zoom = 3.0;
    levels[1].grid_zoom = 13;
    assert_eq!(write(&levels, &[]), Err(DataError::BadLevel));
    levels[1].grid_zoom = 3;
    let original = levels[0].fills[0].outer[0];
    levels[0].fills[0].outer[0].x = f64::NAN;
    assert_eq!(write(&levels, &[]), Err(DataError::BadPoint));
    levels[0].fills[0].outer[0] = original;
    levels[0].fills[0].layer = Layer::Coast;
    assert_eq!(write(&levels, &[]), Err(DataError::WrongLayer));
    levels[0].fills[0].layer = Layer::Land;
    levels[0].fills[0].holes[0] = square(0.7, 0.7, 0.8, 0.8);
    assert_eq!(
        write(&levels, &[]),
        Err(DataError::Triangulation { level: 0, fill: 0 })
    );
}

#[test]
fn map_reader_handles_every_truncation_and_single_byte_overwrite() {
    let (levels, places) = map_fixture();
    let bytes = write(&levels, &places).unwrap();
    for length in 0..bytes.len() {
        if let Ok(map) = MapData::read(&bytes[..length]) {
            assert!(
                (0..map.level_count())
                    .flat_map(|i| all_cells(&map, i))
                    .any(|cell| map.cell(cell).is_err()),
                "accepted a truncation at byte {length}"
            );
        }
    }
    let mut extra = bytes.clone();
    extra.push(0);
    assert_eq!(
        MapData::read(&extra).unwrap_err(),
        DataError::BadPayloadRange
    );
    for i in 0..bytes.len() {
        let mut damaged = bytes.clone();
        damaged[i] = 0xff;
        if let Ok(map) = MapData::read(&damaged) {
            for cell in (0..map.level_count()).flat_map(|i| all_cells(&map, i)) {
                let _ = map.cell(cell);
            }
        }
    }
    let map = MapData::read(&bytes).unwrap();
    for cell in [
        CellRef { level: 0, index: 4 },
        CellRef { level: 2, index: 0 },
    ] {
        assert_eq!(map.cell(cell).unwrap_err(), DataError::BadCellRef);
    }
}

#[test]
fn map_reader_checks_payload_counts_codes_and_indices_lazily() {
    let level = LevelIn {
        min_zoom: 0.0,
        grid_zoom: 0,
        fills: vec![FillIn {
            layer: Layer::Land,
            outer: square(0.0, 0.0, 1.0, 1.0),
            holes: vec![],
        }],
        lines: vec![LineIn {
            layer: Layer::Border,
            points: vec![point(1.0, 0.0), point(1.0, 1.0)],
        }],
    };
    let bytes = write(&[level], &[]).unwrap();
    assert_eq!(&bytes[..14], b"RSMAP\0\x01\0\x01\0\0\0\0\0");
    let payload = 14 + 9 + 20;
    let indices = payload + 1 + 4 + 4 * 4 + 4;
    let next_layer = indices + 2 * 6;
    let cell = CellRef { level: 0, index: 0 };
    let map = MapData::read(&bytes).unwrap();
    assert_eq!(
        map.cell(cell).unwrap().lines[0].points,
        [point(1.0, 0.0), point(1.0, 1.0)]
    );
    for (offset, value, error) in [
        (payload, 0, DataError::BadLayer),
        (payload + 4, 255, DataError::Truncated),
        (indices, 4, DataError::BadTriangleIndex),
        (next_layer, 1, DataError::BadLayer),
        (next_layer + 5, 1, DataError::BadPointCount),
    ] {
        let mut damaged = bytes.clone();
        damaged[offset] = value;
        let map = MapData::read(&damaged).unwrap();
        assert_eq!(map.cell(cell).unwrap_err(), error);
    }
}

fn all_clusters(index: &ClusterIndex, zoom: f64) -> Vec<ClusterItem> {
    index.query(zoom, point(0.0, 0.0), point(1.0, 1.0))
}

#[test]
fn map_clusters_group_nearby_positions_and_keep_equal_positions_together() {
    let a = point(0.5, 0.5);
    let b = point(a.x + 10.0 / (TILE_SIZE * 2.0_f64.powi(5)), a.y);
    let index = ClusterIndex::build(&[a, b], &|| false).unwrap();
    let clusters = all_clusters(&index, 5.0);
    assert_eq!(clusters.len(), 1);
    assert_eq!(clusters[0].count, 2);
    let separate = all_clusters(&index, 8.0);
    assert_eq!(separate.len(), 2);
    assert!(separate.iter().all(|item| item.count == 1));

    let duplicates = ClusterIndex::build(&[a, a, a], &|| false).unwrap();
    let clusters = all_clusters(&duplicates, 19.0);
    assert_eq!(clusters.len(), 1);
    assert_eq!(clusters[0].position, a);
    assert_eq!(clusters[0].count, 3);
    assert_eq!(duplicates.members(clusters[0].key), [0, 1, 2]);
    assert!(
        duplicates
            .members(all_clusters(&index, 19.0)[1].key)
            .is_empty()
    );
}

#[test]
fn map_clusters_use_seed_distance_and_count_weighted_centres() {
    let a = point(0.5, 0.5);
    let spacing = 30.0 / (TILE_SIZE * 2.0_f64.powi(5));
    let b = point(a.x + spacing, a.y);
    let c = point(a.x + 2.0 * spacing, a.y);
    let index = ClusterIndex::build(&[a, c, b, b], &|| false).unwrap();
    let clusters = all_clusters(&index, 5.0);
    assert_eq!(clusters.len(), 2);
    assert_eq!(clusters[0].position, point((a.x + 2.0 * b.x) / 3.0, a.y));
    assert_eq!(clusters[0].count, 3);
    assert_eq!(index.members(clusters[0].key), [0, 2, 3]);
    assert_eq!(clusters[1].position, c);
    assert_eq!(index.members(clusters[1].key), [1]);

    // The world edges are distinct even when displayed at the lowest zoom.
    let edges = ClusterIndex::build(&[point(0.0, 0.5), point(1.0, 0.5)], &|| false).unwrap();
    assert_eq!(all_clusters(&edges, 0.0).len(), 2);
}

#[test]
fn map_cluster_members_partition_the_input_at_every_level() {
    let mut random = SplitMix64(0x5EED);
    let positions: Vec<_> = (0..5_000)
        .map(|i| {
            if i % 10 == 0 {
                point(0.5, 0.5)
            } else {
                point(random.uniform(0.0, 1.0), random.uniform(0.0, 1.0))
            }
        })
        .collect();
    let index = ClusterIndex::build(&positions, &|| false).unwrap();
    assert_eq!(index.len(), positions.len());
    for zoom in 0..=17 {
        let items = all_clusters(&index, f64::from(zoom));
        assert_eq!(
            items.iter().map(|item| item.count as usize).sum::<usize>(),
            index.len()
        );
        let mut numbers = Vec::new();
        for item in items {
            let members = index.members(item.key);
            assert_eq!(members.len(), item.count as usize);
            assert!(members.windows(2).all(|pair| pair[0] < pair[1]));
            numbers.extend(members);
        }
        numbers.sort_unstable();
        assert!(numbers.into_iter().eq(0..positions.len() as u32));
    }
}

#[test]
fn map_cluster_items_and_keys_are_deterministic() {
    let mut random = SplitMix64(0x5EED);
    let mut positions: Vec<_> = (0..500)
        .map(|_| point(random.uniform(0.25, 0.75), random.uniform(0.25, 0.75)))
        .collect();
    positions.push(positions[42]);
    let a = ClusterIndex::build(&positions, &|| false).unwrap();
    let b = ClusterIndex::build(&positions, &|| false).unwrap();
    for zoom in 0..=17 {
        assert_eq!(
            all_clusters(&a, f64::from(zoom)),
            all_clusters(&b, f64::from(zoom))
        );
    }
}

#[test]
fn map_cluster_queries_select_the_level_and_filter_inclusive_rectangles() {
    let a = point(0.5, 0.5);
    let b = point(a.x + 20.0 / (TILE_SIZE * 2.0_f64.powi(16)), a.y);
    let mut random = SplitMix64(0x5EED);
    let mut positions: Vec<_> = (0..1_000)
        .map(|_| point(random.uniform(0.1, 0.9), random.uniform(0.1, 0.9)))
        .collect();
    positions.extend([a, b, point(0.0, 0.0), point(1.0, 1.0)]);
    let index = ClusterIndex::build(&positions, &|| false).unwrap();
    for zoom in 0..=17 {
        let zoom = f64::from(zoom);
        let all = all_clusters(&index, zoom);
        for (min, max) in [
            (point(0.2, 0.25), point(0.6, 0.75)),
            (point(0.0, 0.0), a),
            (a, a),
            (point(1.0, 1.0), point(2.0, 5.0)),
            (point(0.9, 0.0), point(1.0, 1.0)),
        ] {
            let expected: Vec<_> = all
                .iter()
                .copied()
                .filter(|item| {
                    (min.x..=max.x).contains(&item.position.x)
                        && (min.y..=max.y).contains(&item.position.y)
                })
                .collect();
            assert_eq!(index.query(zoom, min, max), expected);
        }
    }
    assert_eq!(all_clusters(&index, -1.0), all_clusters(&index, 0.0));
    assert_eq!(all_clusters(&index, 16.5), all_clusters(&index, 16.0));
    assert_eq!(all_clusters(&index, 17.0).len(), positions.len());
    assert_eq!(all_clusters(&index, 16.5).len(), positions.len() - 1);
    assert!(all_clusters(&index, f64::NAN).is_empty());
    assert!(all_clusters(&index, f64::INFINITY).is_empty());
    assert!(
        index
            .query(0.0, point(0.7, 0.5), point(0.1, 1.0))
            .is_empty()
    );
    assert!(
        index
            .query(0.0, point(0.1, 0.5), point(0.7, 0.0))
            .is_empty()
    );
}

#[test]
fn map_clusters_skip_invalid_positions_without_renumbering() {
    let index = ClusterIndex::build(
        &[
            point(f64::NAN, 0.0),
            point(-0.0, 0.0),
            point(1.5, 0.0),
            point(0.0, 0.0),
        ],
        &|| false,
    )
    .unwrap();
    assert_eq!(index.len(), 2);
    let items = all_clusters(&index, 17.0);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].count, 2);
    assert_eq!(index.members(items[0].key), [1, 3]);
}

#[test]
fn map_cluster_build_can_be_cancelled_before_and_during_work() {
    let positions = vec![point(0.5, 0.5); 140_000];
    assert!(ClusterIndex::build(&positions, &|| true).is_none());
    let calls = Counter::new(0);
    assert!(
        ClusterIndex::build(&positions, &|| {
            calls.set(calls.get() + 1);
            calls.get() == 3
        })
        .is_none()
    );
    assert_eq!(calls.get(), 3);
}

#[test]
fn empty_map_cluster_index_still_checks_for_cancellation() {
    let calls = Counter::new(0);
    let index = ClusterIndex::build(&[], &|| {
        calls.set(calls.get() + 1);
        false
    })
    .unwrap();
    assert!(calls.get() >= 18);
    assert_eq!(index.len(), 0);
    assert!(index.is_empty());
    for zoom in 0..=17 {
        assert!(all_clusters(&index, f64::from(zoom)).is_empty());
    }
}

struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    fn uniform(&mut self, min: f64, max: f64) -> f64 {
        let unit = (self.next() >> 11) as f64 / (1u64 << 53) as f64;
        min + (max - min) * unit
    }

    fn index(&mut self, len: usize) -> usize {
        let len = len as u64;
        let threshold = len.wrapping_neg() % len;
        loop {
            let value = self.next();
            if value >= threshold {
                return (value % len) as usize;
            }
        }
    }
}

fn map_cluster_timing_positions() -> (Vec<WorldPoint>, WorldPoint) {
    let mut random = SplitMix64(0x5EED);
    let places: Vec<_> = (0..300)
        .map(|_| LatLon {
            lat: random.uniform(35.0, 70.0),
            lon: random.uniform(-10.0, 30.0),
        })
        .collect();
    let mut counts = vec![0; places.len()];
    let mut sources = Vec::with_capacity(460_000);
    let mut positions = Vec::with_capacity(500_000);
    let offset = |random: &mut SplitMix64| {
        (0..3)
            .map(|_| random.uniform(-0.02 / 3.0, 0.02 / 3.0))
            .sum::<f64>()
    };
    for _ in 0..450_000 {
        let index = random.index(places.len());
        let place = places[index];
        positions.push(
            to_world(LatLon {
                lat: place.lat + offset(&mut random),
                lon: place.lon + offset(&mut random),
            })
            .unwrap(),
        );
        counts[index] += 1;
        sources.push(index);
    }
    for _ in 0..10_000 {
        let earlier = random.index(positions.len());
        positions.push(positions[earlier]);
        let index = sources[earlier];
        counts[index] += 1;
        sources.push(index);
    }
    for _ in 0..40_000 {
        positions.push(
            to_world(LatLon {
                lat: random.uniform(-60.0, 70.0),
                lon: random.uniform(-180.0, 180.0),
            })
            .unwrap(),
        );
    }
    let (busiest, _) = counts
        .into_iter()
        .enumerate()
        .max_by_key(|&(_, count)| count)
        .unwrap();
    (positions, to_world(places[busiest]).unwrap())
}

fn slowest_cluster_read(
    index: &ClusterIndex,
    zoom: f64,
    min: WorldPoint,
    max: WorldPoint,
) -> Duration {
    (0..5)
        .map(|_| {
            let start = Instant::now();
            let items = std::hint::black_box(index.query(zoom, min, max));
            let elapsed = start.elapsed();
            drop(items);
            elapsed
        })
        .max()
        .unwrap()
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}

#[test]
#[ignore = "release performance measurement"]
fn timing_of_map_clusters_500000() {
    let (positions, busiest) = map_cluster_timing_positions();
    let mut slowest_build = Duration::ZERO;
    let mut index = None;
    for _ in 0..3 {
        let start = Instant::now();
        let build = ClusterIndex::build(&positions, &|| false).unwrap();
        slowest_build = slowest_build.max(start.elapsed());
        index = Some(build);
    }
    let index = index.unwrap();
    println!(
        "Build (slowest of 3): {:.3} ms",
        milliseconds(slowest_build)
    );
    println!("Index memory: {} bytes", index.memory_bytes());
    for zoom in [0.0, 2.0, 4.0] {
        let elapsed = slowest_cluster_read(&index, zoom, point(0.0, 0.0), point(1.0, 1.0));
        println!("Whole world z{zoom}: {:.3} ms", milliseconds(elapsed));
    }
    for zoom in [6.0, 10.0, 13.0, 16.0, 17.0, 19.0] {
        let mut view = MapView::new(1920.0, 1080.0, 19.0).unwrap();
        view.zoom = zoom;
        view.centre = busiest;
        let (min, max) = view.visible_world_rect();
        let elapsed = slowest_cluster_read(&index, zoom, min, max);
        println!("1920×1080 view z{zoom}: {:.3} ms", milliseconds(elapsed));
    }
    for zoom in [8.0, 12.0] {
        let mut view = MapView::new(1920.0, 1080.0, 19.0).unwrap();
        view.zoom = zoom;
        view.centre = busiest;
        let mut slowest_step = Duration::ZERO;
        for _ in 0..20 {
            view.centre.x += 200.0 / view.world_size();
            let (min, max) = view.visible_world_rect();
            slowest_step = slowest_step.max(slowest_cluster_read(&index, zoom, min, max));
        }
        println!(
            "20-step eastward pan z{zoom} (slowest step): {:.3} ms",
            milliseconds(slowest_step)
        );
    }

    for zoom in 0..=17 {
        let count = all_clusters(&index, f64::from(zoom))
            .iter()
            .map(|item| item.count)
            .sum::<u32>();
        assert_eq!(count, 500_000, "zoom {zoom}");
    }
    let item = all_clusters(&index, 0.0)[0];
    assert_eq!(index.members(item.key).len(), item.count as usize);
}

fn map_test_view(width: f64, height: f64, zoom: f64, centre: WorldPoint) -> MapView {
    let mut view = MapView::new(width, height, SOURCE_A_MAX_ZOOM).unwrap();
    view.zoom_at(zoom, [width / 2.0, height / 2.0]);
    view.fit(centre, centre, 0.0);
    view.zoom_at(zoom, [width / 2.0, height / 2.0]);
    view
}

fn measure_fixed(name: &str) -> [f32; 2] {
    [7.0 * name.chars().count() as f32, 12.0]
}

fn mesh_bounds(mesh: &SceneMesh) -> ([f32; 2], [f32; 2]) {
    let mut min = [f32::INFINITY, f32::INFINITY];
    let mut max = [f32::NEG_INFINITY, f32::NEG_INFINITY];
    for vertex in &mesh.vertices {
        min[0] = min[0].min(vertex[0]);
        min[1] = min[1].min(vertex[1]);
        max[0] = max[0].max(vertex[0]);
        max[1] = max[1].max(vertex[1]);
    }
    (min, max)
}

#[test]
fn built_in_map_background_has_three_levels_and_stockholm() {
    let data = built_in().unwrap();
    assert_eq!(data.level_count(), 3);
    assert!(data.places().len() >= 5_000);
    let stockholm = data
        .places()
        .iter()
        .find(|place| place.name == "Stockholm")
        .expect("built-in map places include Stockholm");
    let stockholm_latlon = to_lat_lon(stockholm.position);
    near(stockholm_latlon.lat, 59.33, 0.05);
    near(stockholm_latlon.lon, 18.07, 0.05);
}

#[test]
fn map_background_level_changes_at_zoom_boundaries() {
    let point_at_centre = point(0.5, 0.5);
    let sizes = [0.005, 0.015, 0.002];
    let levels = [(0.0, 0), (4.0, 4), (8.0, 8)]
        .into_iter()
        .zip(sizes)
        .map(|((min_zoom, grid_zoom), size)| LevelIn {
            min_zoom,
            grid_zoom,
            fills: vec![FillIn {
                layer: Layer::Land,
                outer: square(0.5 - size, 0.5 - size, 0.5 + size, 0.5 + size),
                holes: vec![],
            }],
            lines: vec![],
        })
        .collect::<Vec<_>>();
    let bytes = write(&levels, &[]).unwrap();
    let data = MapData::read(&bytes).unwrap();
    for (zoom, size) in [3.9, 4.0, 8.0].into_iter().zip(sizes) {
        let view = map_test_view(800.0, 600.0, zoom, point_at_centre);
        let scene = scene(&data, &view, &measure_fixed);
        let mesh = scene
            .fills
            .iter()
            .find(|mesh| mesh.layer == Layer::Land)
            .expect("the selected level has a Land mesh");
        let (min, max) = mesh_bounds(mesh);
        near(
            f64::from(max[0] - min[0]),
            2.0 * size * view.world_size(),
            1.0,
        );
    }
}

#[test]
fn stockholm_map_background_has_land_lake_coast_and_label() {
    let data = built_in().unwrap();
    let stockholm = to_world(LatLon {
        lat: 59.3293,
        lon: 18.0686,
    })
    .unwrap();
    let view = map_test_view(800.0, 600.0, 9.0, stockholm);
    let scene = scene(&data, &view, &measure_fixed);
    assert!(scene.fills.iter().any(|mesh| mesh.layer == Layer::Land));
    assert!(scene.fills.iter().any(|mesh| mesh.layer == Layer::Lake));
    assert!(scene.lines.iter().any(|line| line.layer == Layer::Coast));
    for mesh in &scene.fills {
        for index in &mesh.indices {
            assert!((*index as usize) < mesh.vertices.len());
        }
    }
    assert!(scene.labels.iter().any(|label| label.name == "Stockholm"));
}

#[test]
fn mid_atlantic_map_background_has_no_land() {
    let data = built_in().unwrap();
    let atlantic = to_world(LatLon {
        lat: 30.0,
        lon: -40.0,
    })
    .unwrap();
    let view = map_test_view(800.0, 600.0, 8.0, atlantic);
    let scene = scene(&data, &view, &measure_fixed);
    assert!(!scene.fills.iter().any(|mesh| mesh.layer == Layer::Land));
}

#[test]
fn map_background_labels_stay_inside_without_overlap() {
    let data = built_in().unwrap();
    let origin = to_world(LatLon { lat: 0.0, lon: 0.0 }).unwrap();
    let view = map_test_view(800.0, 600.0, 2.0, origin);
    let scene = scene(&data, &view, &measure_fixed);
    let boxes: Vec<_> = scene
        .labels
        .iter()
        .map(|label| {
            let min = label.text_min;
            let max = [min[0] + label.text_size[0], min[1] + label.text_size[1]];
            (min, max)
        })
        .collect();
    for &(min, max) in &boxes {
        assert!(min[0] >= 0.0 && min[1] >= 0.0);
        assert!(max[0] <= view.width as f32);
        assert!(max[1] <= view.height as f32);
    }
    for (a, box_a) in boxes.iter().enumerate() {
        let expanded_a = (
            [box_a.0[0] - 2.0, box_a.0[1] - 2.0],
            [box_a.1[0] + 2.0, box_a.1[1] + 2.0],
        );
        for box_b in boxes.iter().skip(a + 1) {
            let expanded_b = (
                [box_b.0[0] - 2.0, box_b.0[1] - 2.0],
                [box_b.1[0] + 2.0, box_b.1[1] + 2.0],
            );
            assert!(!rectangles_intersect(expanded_a, expanded_b));
        }
    }
}

#[test]
fn map_background_rank_precedes_population() {
    let view = map_test_view(800.0, 600.0, 2.0, point(0.5, 0.5));
    let level = LevelIn {
        min_zoom: 0.0,
        grid_zoom: 0,
        fills: vec![],
        lines: vec![],
    };
    let places = [
        PlaceIn {
            position: point(0.5, 0.5),
            name: "A".into(),
            min_zoom: 2.0,
            rank: 1,
            population: 10,
        },
        PlaceIn {
            position: point(0.5 + 3.0 / view.world_size(), 0.5),
            name: "Much Bigger".into(),
            min_zoom: 2.0,
            rank: 2,
            population: 1_000,
        },
    ];
    let bytes = write(&[level], &places).unwrap();
    let data = MapData::read(&bytes).unwrap();
    let scene = scene(&data, &view, &measure_fixed);
    assert_eq!(scene.labels.len(), 1);
    assert_eq!(scene.labels[0].name, "A");
}

#[test]
fn map_background_drops_points_closer_than_half_a_point() {
    let level = LevelIn {
        min_zoom: 0.0,
        grid_zoom: 8,
        fills: vec![],
        lines: vec![LineIn {
            layer: Layer::Coast,
            points: (0..100)
                .map(|index| {
                    point(
                        0.5 + f64::from(index) * 0.1 / (TILE_SIZE * 2.0_f64.powi(10)),
                        0.5,
                    )
                })
                .collect(),
        }],
    };
    let bytes = write(&[level], &[]).unwrap();
    let data = MapData::read(&bytes).unwrap();
    let view = map_test_view(800.0, 600.0, 10.0, point(0.5, 0.5));
    let scene = scene(&data, &view, &measure_fixed);
    let line = scene
        .lines
        .iter()
        .find(|line| line.layer == Layer::Coast)
        .expect("the half-point test has a Coast line");
    assert!(line.points.len() < 100);

    let cell_ref = data
        .cells_intersecting(0, view.visible_world_rect().0, view.visible_world_rect().1)
        .into_iter()
        .next()
        .expect("the line has a cell");
    let decoded = data.cell(cell_ref).unwrap();
    let source = &decoded.lines[0].points;
    let first = view.to_screen(source[0]);
    let last = view.to_screen(*source.last().unwrap());
    near(f64::from(line.points[0][0]), first[0] as f64, 1e-4);
    near(f64::from(line.points[0][1]), first[1] as f64, 1e-4);
    near(
        f64::from(line.points.last().unwrap()[0]),
        last[0] as f64,
        1e-4,
    );
    near(
        f64::from(line.points.last().unwrap()[1]),
        last[1] as f64,
        1e-4,
    );
}

#[test]
fn map_background_counts_a_broken_cell() {
    let level = LevelIn {
        min_zoom: 0.0,
        grid_zoom: 0,
        fills: vec![FillIn {
            layer: Layer::Land,
            outer: square(0.0, 0.0, 1.0, 1.0),
            holes: vec![],
        }],
        lines: vec![],
    };
    let mut bytes = write(&[level], &[]).unwrap();
    // RSMAP: after the 14-byte header and 9-byte level record, x and y precede the offset.
    let offset_field = 14 + 9 + 2 * size_of::<u32>();
    let offset_bytes = bytes[offset_field..offset_field + size_of::<u64>()]
        .try_into()
        .unwrap();
    let payload = usize::try_from(u64::from_le_bytes(offset_bytes)).unwrap();
    bytes[payload] = 0;
    let data = MapData::read(&bytes).unwrap();
    let view = map_test_view(800.0, 600.0, 2.0, point(0.5, 0.5));
    let scene = scene(&data, &view, &measure_fixed);
    assert_eq!(scene.skipped_cells, 1);
    assert!(scene.fills.is_empty());
}

#[test]
#[ignore]
fn timing_of_map_background_scene() {
    let data = built_in().unwrap();
    let cases = [
        (
            LatLon {
                lat: 59.3293,
                lon: 18.0686,
            },
            2.0,
        ),
        (
            LatLon {
                lat: 59.3293,
                lon: 18.0686,
            },
            5.0,
        ),
        (
            LatLon {
                lat: 59.3293,
                lon: 18.0686,
            },
            9.0,
        ),
        (
            LatLon {
                lat: 59.3293,
                lon: 18.0686,
            },
            12.0,
        ),
        (
            LatLon {
                lat: 50.0,
                lon: 10.0,
            },
            4.0,
        ),
        (
            LatLon {
                lat: 50.0,
                lon: 10.0,
            },
            7.0,
        ),
    ];
    for (location, zoom) in cases {
        let centre = to_world(location).unwrap();
        let view = map_test_view(1920.0, 1080.0, zoom, centre);
        let mut times = Vec::with_capacity(5);
        let mut result = Scene {
            fills: Vec::new(),
            lines: Vec::new(),
            labels: Vec::new(),
            skipped_cells: 0,
        };
        for _ in 0..5 {
            let start = Instant::now();
            result = scene(&data, &view, &measure_fixed);
            times.push(start.elapsed());
        }
        times.sort_unstable();
        let median = times[2];
        let vertices = result
            .fills
            .iter()
            .map(|mesh| mesh.vertices.len())
            .sum::<usize>();
        let line_points = result
            .lines
            .iter()
            .map(|line| line.points.len())
            .sum::<usize>();
        assert!(result.fills.iter().any(|mesh| mesh.layer == Layer::Land));
        println!(
            "1920×1080 {} ({:.4}, {:.4}) z{zoom}: {:.3} ms, {vertices} vertices, {line_points} line points, {} labels",
            if location.lat == 59.3293 {
                "Stockholm"
            } else {
                "Europe"
            },
            location.lat,
            location.lon,
            median.as_secs_f64() * 1000.0,
            result.labels.len(),
        );
    }
}
