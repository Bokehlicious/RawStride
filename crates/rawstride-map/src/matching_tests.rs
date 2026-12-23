//! Every track here is made up (ADR 0028 L6-Q12).

use std::time::Duration;

use crate::gpx::read_gpx_bytes;
use crate::*;

/// 2026-05-01 00:00:00 UTC.
const MAY_1: i64 = 1_777_593_600;
const NOON: i64 = MAY_1 + 12 * 3_600;

const UTC: MatchOptions = MatchOptions {
    zone_minutes: 0,
    clock_error: 0,
    longest_gap: Duration::from_secs(300),
};

type Found = Result<MatchedPosition, NoPosition>;

/// A point at `NOON` plus these seconds and nanoseconds.
fn exact_point(seconds: i64, nanos: u32, lat: f64, lon: f64) -> GpxPoint {
    GpxPoint {
        time: GpxTime {
            seconds: NOON + seconds,
            nanos,
        },
        position: LatLon { lat, lon },
        altitude: None,
    }
}

fn point(seconds: i64, lat: f64, lon: f64) -> GpxPoint {
    exact_point(seconds, 0, lat, lon)
}

fn high_point(seconds: i64, altitude: Option<f64>) -> GpxPoint {
    GpxPoint {
        altitude,
        ..point(seconds, 1.0, 2.0)
    }
}

fn track(points: &[GpxPoint]) -> GpxTrack {
    GpxTrack {
        points: points.to_vec(),
    }
}

fn capture(date: [u32; 3], clock: [u32; 3]) -> CaptureTime {
    CaptureTime {
        year: date[0] as i32,
        month: date[1],
        day: date[2],
        hour: clock[0],
        minute: clock[1],
        second: clock[2],
        nanos: 0,
        zone_minutes: None,
    }
}

fn may_1(hour: u32, minute: u32, second: u32) -> CaptureTime {
    capture([2026, 5, 1], [hour, minute, second])
}

/// The capture time in UTC at `NOON` plus these seconds and nanoseconds.
fn at_exact(seconds: i64, nanos: u32) -> CaptureTime {
    let second = u32::try_from(12 * 3_600 + seconds).unwrap();
    CaptureTime {
        nanos,
        ..may_1(second / 3_600, second / 60 % 60, second % 60)
    }
}

fn at(seconds: i64) -> CaptureTime {
    at_exact(seconds, 0)
}

fn in_zone(time: CaptureTime, minutes: i16) -> CaptureTime {
    CaptureTime {
        zone_minutes: Some(minutes),
        ..time
    }
}

fn find(tracks: &[GpxTrack], image: CaptureTime, options: &MatchOptions) -> Found {
    let found = TrackMatcher::new(tracks)
        .match_images(&[Some(image)], options)
        .unwrap();
    assert_eq!(found.len(), 1);
    found[0]
}

#[track_caller]
fn assert_at(found: Found, lat: f64, lon: f64) {
    let position = found.unwrap().position;
    assert!(
        (position.lat - lat).abs() < 1e-9 && (position.lon - lon).abs() < 1e-9,
        "{position:?}, expected {lat}, {lon}"
    );
}

/// From 10° to 11° north in 100 seconds.
fn walk() -> GpxTrack {
    track(&[point(0, 10.0, 20.0), point(100, 11.0, 20.0)])
}

#[test]
fn matching_uses_the_images_own_zone_before_the_chosen_one() {
    let options = MatchOptions {
        zone_minutes: 60,
        ..UTC
    };
    let images = [
        Some(may_1(13, 0, 50)),
        Some(in_zone(may_1(14, 0, 25), 120)),
        Some(in_zone(may_1(8, 30, 16), -210)),
        Some(in_zone(may_1(12, 0, 10), 0)),
        // Noon in the chosen zone is an hour before the track.
        Some(may_1(12, 0, 50)),
    ];
    let found = TrackMatcher::new(&[walk()])
        .match_images(&images, &options)
        .unwrap();
    assert_at(found[0], 10.5, 20.0);
    assert_at(found[1], 10.25, 20.0);
    assert_at(found[2], 10.16, 20.0);
    assert_at(found[3], 10.1, 20.0);
    assert_eq!(found[4], Err(NoPosition::OutsideTracks));
}

#[test]
fn matching_adds_the_clocks_error_to_the_cameras_time() {
    let with_error = |clock_error| MatchOptions { clock_error, ..UTC };
    let slow = with_error(37);
    let fast = with_error(-37);
    assert_at(find(&[walk()], at(13), &slow), 10.5, 20.0);
    assert_at(find(&[walk()], at(87), &fast), 10.5, 20.0);
    // Also for an image with a zone of its own.
    let own = in_zone(may_1(14, 0, 13), 120);
    assert_at(find(&[walk()], own, &slow), 10.5, 20.0);

    // Many hours, and into the day after or before.
    let next_day = capture([2026, 4, 30], [23, 59, 10]);
    let to_noon = 12 * 3_600 + 50;
    assert_at(
        find(&[walk()], next_day, &with_error(to_noon + 25)),
        10.25,
        20.0,
    );
    let day_before = capture([2026, 5, 2], [0, 0, 5]);
    assert_at(
        find(&[walk()], day_before, &with_error(-12 * 3_600)),
        10.05,
        20.0,
    );
}

#[test]
fn matching_counts_over_midnight_and_the_years_end() {
    // 2027-01-01 00:00:00 UTC is 245 days after 2026-05-01.
    let new_year = 245 * 86_400 - 12 * 3_600;
    let tracks = [track(&[
        point(new_year - 50, 10.0, 20.0),
        point(new_year + 50, 11.0, 20.0),
    ])];
    let old = capture([2026, 12, 31], [23, 59, 40]);
    let new = capture([2027, 1, 1], [0, 0, 20]);
    let with_error = |clock_error| MatchOptions { clock_error, ..UTC };
    assert_at(find(&tracks, old, &UTC), 10.3, 20.0);
    assert_at(find(&tracks, new, &UTC), 10.7, 20.0);
    assert_at(find(&tracks, old, &with_error(30)), 10.6, 20.0);
    assert_at(find(&tracks, new, &with_error(-30)), 10.4, 20.0);
    // The zone moves the image over the year's end too.
    let own = in_zone(capture([2027, 1, 1], [0, 59, 40]), 60);
    assert_at(find(&tracks, own, &UTC), 10.3, 20.0);
}

#[test]
fn matching_a_clock_error_too_large_to_count_is_outside() {
    let edge = |seconds| GpxPoint {
        time: GpxTime { seconds, nanos: 0 },
        ..point(0, 1.0, 2.0)
    };
    let tracks = [walk(), track(&[edge(i64::MIN), edge(i64::MAX)])];
    let images = [
        Some(in_zone(capture([9999, 12, 31], [23, 59, 59]), -840)),
        Some(in_zone(capture([1, 1, 1], [0, 0, 0]), 840)),
    ];
    for (clock_error, outside) in [(i64::MAX, 0), (i64::MIN, 1)] {
        let options = MatchOptions { clock_error, ..UTC };
        let found = TrackMatcher::new(&tracks)
            .match_images(&images, &options)
            .unwrap();
        assert_eq!(found[outside], Err(NoPosition::OutsideTracks));
        assert_eq!(found[1 - outside], Err(NoPosition::GapTooLong));
    }
}

#[test]
fn matching_an_image_without_a_real_capture_time_gives_no_position() {
    let good = at(50);
    let times = [
        capture([2026, 0, 1], [12, 0, 0]),
        capture([2026, 13, 1], [12, 0, 0]),
        capture([2026, 5, 0], [12, 0, 0]),
        capture([2026, 4, 31], [12, 0, 0]),
        capture([2026, 2, 29], [12, 0, 0]),
        capture([2100, 2, 29], [12, 0, 0]),
        capture([0, 1, 1], [12, 0, 0]),
        capture([10_000, 1, 1], [12, 0, 0]),
        CaptureTime { year: -1, ..good },
        CaptureTime {
            year: i32::MIN,
            ..good
        },
        CaptureTime {
            year: i32::MAX,
            month: u32::MAX,
            day: u32::MAX,
            hour: u32::MAX,
            minute: u32::MAX,
            second: u32::MAX,
            nanos: u32::MAX,
            zone_minutes: Some(i16::MIN),
        },
        may_1(24, 0, 0),
        may_1(12, 60, 0),
        may_1(12, 0, 60),
        CaptureTime {
            nanos: 1_000_000_000,
            ..good
        },
    ];
    let mut images: Vec<_> = times.into_iter().map(Some).collect();
    images.push(None);
    let found = TrackMatcher::new(&[walk()])
        .match_images(&images, &UTC)
        .unwrap();
    for (image, found) in images.iter().zip(found) {
        assert_eq!(found, Err(NoPosition::NoCaptureTime), "{image:?}");
    }

    // The first and last that exist.
    for image in [
        capture([1, 1, 1], [0, 0, 0]),
        capture([9999, 12, 31], [23, 59, 59]),
        capture([2028, 2, 29], [12, 0, 0]),
        capture([2000, 2, 29], [12, 0, 0]),
    ] {
        assert_eq!(
            find(&[walk()], image, &UTC),
            Err(NoPosition::OutsideTracks),
            "{image:?}"
        );
    }
}

#[test]
fn matching_allows_zones_of_exactly_14_hours() {
    let east = in_zone(capture([2026, 5, 2], [2, 0, 50]), 840);
    let west = in_zone(capture([2026, 4, 30], [22, 0, 50]), -840);
    assert_at(find(&[walk()], east, &UTC), 10.5, 20.0);
    assert_at(find(&[walk()], west, &UTC), 10.5, 20.0);
    for minutes in [841, -841, i16::MAX, i16::MIN] {
        // The image would have a position in the chosen zone.
        assert_eq!(
            find(&[walk()], in_zone(at(50), minutes), &UTC),
            Err(NoPosition::ImpossibleZone),
            "{minutes}"
        );
        assert_eq!(
            find(&[walk()], in_zone(may_1(24, 0, 0), minutes), &UTC),
            Err(NoPosition::NoCaptureTime),
            "{minutes}"
        );
    }
}

#[test]
fn matching_refuses_a_run_with_an_impossible_chosen_zone() {
    let matcher = TrackMatcher::new(&[walk()]);
    let run = |zone_minutes, images: &[Option<CaptureTime>]| {
        matcher.match_images(
            images,
            &MatchOptions {
                zone_minutes,
                ..UTC
            },
        )
    };
    for minutes in [841, -841, i16::MAX, i16::MIN] {
        // Also when no image needs the chosen zone.
        assert_eq!(
            run(minutes, &[Some(in_zone(at(50), 0))]),
            Err(ImpossibleChosenZone)
        );
        assert_eq!(run(minutes, &[]), Err(ImpossibleChosenZone));
    }
    let east = run(840, &[Some(capture([2026, 5, 2], [2, 0, 50]))]).unwrap();
    assert_at(east[0], 10.5, 20.0);
    let west = run(-840, &[Some(capture([2026, 4, 30], [22, 0, 50]))]).unwrap();
    assert_at(west[0], 10.5, 20.0);
}

#[test]
fn matching_places_an_image_in_proportion_to_the_time() {
    let tracks = [track(&[
        point(0, 10.0, 20.0),
        point(100, 11.0, 18.0),
        point(200, -3.0, 18.5),
    ])];
    assert_at(find(&tracks, at(25), &UTC), 10.25, 19.5);
    assert_at(find(&tracks, at(99), &UTC), 10.99, 18.02);
    assert_at(find(&tracks, at(150), &UTC), 4.0, 18.25);
}

#[test]
fn matching_compares_fractions_without_rounding() {
    let tracks = [track(&[
        exact_point(0, 250_000_000, 10.0, 20.0),
        exact_point(0, 750_000_000, 11.0, 20.0),
    ])];
    let image = |nanos| at_exact(0, nanos);
    assert_at(find(&tracks, image(500_000_000), &UTC), 10.5, 20.0);
    assert_at(find(&tracks, image(600_000_000), &UTC), 10.7, 20.0);
    // Just inside and just outside each end.
    assert_at(
        find(&tracks, image(250_000_001), &UTC),
        10.000_000_002,
        20.0,
    );
    assert_at(
        find(&tracks, image(749_999_999), &UTC),
        10.999_999_998,
        20.0,
    );
    for nanos in [249_999_999, 750_000_001, 0, 999_999_999] {
        assert_eq!(
            find(&tracks, image(nanos), &UTC),
            Err(NoPosition::OutsideTracks),
            "{nanos}"
        );
    }
}

#[test]
fn matching_at_a_points_time_gives_that_point_whatever_the_gaps() {
    let mut points = [
        point(0, 10.1, 20.3),
        point(10_000, 11.7, 21.9),
        point(20_000, 12.3, 22.1),
    ];
    points[1].altitude = Some(123.4);
    let options = MatchOptions {
        longest_gap: Duration::ZERO,
        ..UTC
    };
    for point in points {
        let image = at(point.time.seconds - NOON);
        let expected = MatchedPosition {
            position: point.position,
            altitude: point.altitude,
        };
        assert_eq!(find(&[track(&points)], image, &options), Ok(expected));
    }
    for seconds in [1, 9_999, 10_001, 19_999] {
        assert_eq!(
            find(&[track(&points)], at(seconds), &options),
            Err(NoPosition::GapTooLong)
        );
    }
}

#[test]
fn matching_allows_exactly_the_longest_gap() {
    let limit = [track(&[
        exact_point(0, 5, 10.0, 20.0),
        exact_point(300, 5, 11.0, 20.0),
    ])];
    let above = [track(&[
        exact_point(0, 5, 10.0, 20.0),
        exact_point(300, 6, 11.0, 20.0),
    ])];
    assert_at(find(&limit, at(150), &UTC), 10.5, 20.0);
    assert_eq!(find(&above, at(150), &UTC), Err(NoPosition::GapTooLong));
    // Near a point does not help.
    assert_eq!(find(&above, at(1), &UTC), Err(NoPosition::GapTooLong));
    let longer = MatchOptions {
        longest_gap: Duration::new(300, 1),
        ..UTC
    };
    assert_at(find(&above, at(150), &longer), 10.5, 20.0);
    let longest = MatchOptions {
        longest_gap: Duration::MAX,
        ..UTC
    };
    assert_at(find(&above, at(150), &longest), 10.5, 20.0);
}

#[test]
fn matching_takes_points_in_time_order() {
    let tracks = [track(&[
        point(200, 12.0, 20.0),
        point(0, 10.0, 20.0),
        point(300, 13.0, 20.0),
        point(100, 11.0, 20.0),
    ])];
    for seconds in [0, 50, 100, 150, 200, 250, 300] {
        let lat = 10.0 + seconds as f64 / 100.0;
        assert_at(find(&tracks, at(seconds), &UTC), lat, 20.0);
    }
}

#[test]
fn matching_uses_only_the_first_of_points_at_the_same_time() {
    let mut points = [
        point(100, 11.0, 20.0),
        point(0, 10.0, 20.0),
        point(100, 50.0, 60.0),
        point(200, 12.0, 20.0),
        point(100, 70.0, 80.0),
    ];
    // The first has no altitude, and none is taken from the others.
    for point in &mut points[1..] {
        point.altitude = Some(5.0);
    }
    let tracks = [track(&points)];
    for seconds in [50, 100, 150] {
        let found = find(&tracks, at(seconds), &UTC);
        assert_at(found, 10.0 + seconds as f64 / 100.0, 20.0);
        assert_eq!(found.unwrap().altitude, None);
    }
}

#[test]
fn matching_makes_no_difference_between_segments() {
    let file = read_gpx_bytes(
        br#"<gpx><trk>
<trkseg><trkpt lat="10" lon="20"><time>2026-05-01T12:00:00Z</time></trkpt></trkseg>
<trkseg><trkpt lat="11" lon="20"><time>2026-05-01T12:01:40Z</time></trkpt></trkseg>
</trk></gpx>"#,
    )
    .unwrap();
    assert_at(find(&file.tracks, at(50), &UTC), 10.5, 20.0);
}

#[test]
fn matching_interpolates_altitude_when_both_points_have_one() {
    let altitude = |before, after| {
        let tracks = [track(&[high_point(0, before), high_point(100, after)])];
        let found = find(&tracks, at(25), &UTC);
        assert_at(found, 1.0, 2.0);
        found.unwrap().altitude
    };
    assert_eq!(altitude(Some(100.0), Some(200.0)), Some(125.0));
    assert_eq!(altitude(Some(20.0), Some(-20.0)), Some(10.0));
    assert_eq!(altitude(Some(100.0), None), None);
    assert_eq!(altitude(None, Some(200.0)), None);
    assert_eq!(altitude(None, None), None);
    assert_eq!(altitude(Some(f64::MIN), Some(f64::MAX)), None);
    assert_eq!(altitude(Some(f64::NAN), Some(1.0)), None);

    let tracks = [track(&[high_point(0, Some(f64::INFINITY))])];
    let found = find(&tracks, at(0), &UTC);
    assert_at(found, 1.0, 2.0);
    assert_eq!(found.unwrap().altitude, None);
}

#[test]
fn matching_a_track_of_one_point_needs_its_very_time() {
    let tracks = [track(&[point(0, 10.0, 20.0)])];
    assert_at(find(&tracks, at(0), &UTC), 10.0, 20.0);
    assert_eq!(
        find(&tracks, at_exact(0, 1), &UTC),
        Err(NoPosition::OutsideTracks)
    );
    assert_eq!(
        find(&tracks, at_exact(-1, 999_999_999), &UTC),
        Err(NoPosition::OutsideTracks)
    );
}

#[test]
fn matching_uses_the_track_with_the_nearest_point_and_never_mixes_two() {
    // An image at 50 lies 20 seconds after `near`'s point, and 40 before `other`'s.
    let near = track(&[point(30, 10.0, 20.0), point(130, 11.0, 20.0)]);
    let other = track(&[point(-10, 40.0, 50.0), point(90, 41.0, 50.0)]);
    for tracks in [[near.clone(), other.clone()], [other.clone(), near.clone()]] {
        assert_at(find(&tracks, at(50), &UTC), 10.2, 20.0);
        // Here `other`'s point after the image is the nearest.
        assert_at(find(&tracks, at(85), &UTC), 40.95, 50.0);
        // A point at the very time is the nearest of all.
        assert_at(find(&tracks, at(30), &UTC), 10.0, 20.0);
        assert_at(find(&tracks, at(90), &UTC), 41.0, 50.0);
    }
}

#[test]
fn matching_uses_the_first_of_two_equally_near_tracks() {
    let one = track(&[point(0, 10.0, 20.0), point(100, 11.0, 20.0)]);
    let two = track(&[point(-50, 40.0, 50.0), point(50, 41.0, 50.0)]);
    // 25 seconds after `one`'s first point and before `two`'s last.
    let image = at(25);
    assert_at(find(&[one.clone(), two.clone()], image, &UTC), 10.25, 20.0);
    assert_at(find(&[two.clone(), one.clone()], image, &UTC), 40.75, 50.0);
    // One nanosecond decides.
    assert_at(find(&[one, two], at_exact(25, 1), &UTC), 40.75, 50.0);

    let twice = [walk(), walk()];
    for seconds in [-1, 0, 50, 100, 101] {
        assert_eq!(
            find(&twice, at(seconds), &UTC),
            find(&twice[..1], at(seconds), &UTC)
        );
    }
}

#[test]
fn matching_passes_over_a_nearest_track_with_too_long_a_gap() {
    let broken = track(&[point(49, 10.0, 20.0), point(1_000, 11.0, 20.0)]);
    let whole = track(&[point(-50, 40.0, 50.0), point(150, 42.0, 50.0)]);
    let one_point = track(&[point(51, 70.0, 80.0)]);
    for tracks in [
        [broken.clone(), whole.clone(), one_point.clone()],
        [one_point.clone(), whole.clone(), broken.clone()],
    ] {
        assert_at(find(&tracks, at(50), &UTC), 41.0, 50.0);
    }
    // Without the whole track, the gap is the reason, in either order.
    for tracks in [
        [broken.clone(), one_point.clone()],
        [one_point.clone(), broken.clone()],
    ] {
        assert_eq!(find(&tracks, at(50), &UTC), Err(NoPosition::GapTooLong));
    }
}

#[test]
fn matching_between_two_tracks_is_outside() {
    let tracks = [
        track(&[point(0, 10.0, 20.0), point(10, 10.0, 20.0)]),
        track(&[point(20, 11.0, 20.0), point(30, 11.0, 20.0)]),
    ];
    for seconds in [-1, 11, 15, 19, 31] {
        assert_eq!(
            find(&tracks, at(seconds), &UTC),
            Err(NoPosition::OutsideTracks),
            "{seconds}"
        );
    }
    for seconds in [0, 10, 20, 30] {
        assert!(find(&tracks, at(seconds), &UTC).is_ok(), "{seconds}");
    }
}

#[test]
fn matching_goes_the_short_way_over_the_180th_meridian() {
    let lon = |before, after, seconds| {
        let tracks = [track(&[point(0, 0.0, before), point(100, 0.0, after)])];
        let lon = find(&tracks, at(seconds), &UTC).unwrap().position.lon;
        assert!((-180.0..=180.0).contains(&lon), "{lon}");
        lon
    };
    let close = |found: f64, expected: f64| {
        assert!((found - expected).abs() < 1e-9, "{found}, not {expected}");
    };
    close(lon(179.9, -179.9, 25), 179.95);
    close(lon(179.9, -179.9, 75), -179.95);
    close(lon(-179.9, 179.9, 25), -179.95);
    close(lon(-179.9, 179.9, 75), 179.95);
    // The middle is the meridian itself, which has two names.
    close(lon(179.9, -179.9, 50).abs(), 180.0);
    close(lon(-179.9, 179.9, 50).abs(), 180.0);
    close(lon(180.0, -180.0, 50).abs(), 180.0);
    close(lon(180.0, -179.0, 50), -179.5);
    close(lon(-180.0, 179.0, 50), 179.5);
    // A short way that does not pass the meridian.
    close(lon(-80.0, 90.0, 50), 5.0);
    close(lon(-0.5, 0.5, 25), -0.25);
}

#[test]
fn matching_stays_on_the_map_at_its_edges() {
    let mut random = Random(28);
    for _ in 0..2_000 {
        let edge = |random: &mut Random| 1.0 - random.below(1_000) as f64 * 1e-6;
        let (a, b, c, d) = (
            edge(&mut random),
            edge(&mut random),
            edge(&mut random),
            edge(&mut random),
        );
        let tracks = [track(&[
            exact_point(0, 0, a * 90.0, b * 180.0),
            exact_point(200, 1, 90.0 * c, d * -180.0),
        ])];
        for image in [at_exact(0, 1), at(100), at(200)] {
            let position = find(&tracks, image, &UTC).unwrap().position;
            assert!((-90.0..=90.0).contains(&position.lat), "{position:?}");
            assert!((-180.0..=180.0).contains(&position.lon), "{position:?}");
        }
    }
}

#[test]
fn matching_answers_in_the_images_order() {
    let tracks = [track(&[
        point(0, 10.0, 20.0),
        point(100, 11.0, 20.0),
        point(1_000, 12.0, 20.0),
    ])];
    let images = [
        Some(at(75)),
        None,
        Some(at(500)),
        Some(in_zone(at(50), 900)),
        Some(at(25)),
        Some(at(2_000)),
        Some(may_1(12, 0, 60)),
        Some(at(75)),
    ];
    let matcher = TrackMatcher::new(&tracks);
    let found = matcher.match_images(&images, &UTC).unwrap();
    assert_eq!(found.len(), images.len());
    assert_at(found[0], 10.75, 20.0);
    assert_eq!(found[1], Err(NoPosition::NoCaptureTime));
    assert_eq!(found[2], Err(NoPosition::GapTooLong));
    assert_eq!(found[3], Err(NoPosition::ImpossibleZone));
    assert_at(found[4], 10.25, 20.0);
    assert_eq!(found[5], Err(NoPosition::OutsideTracks));
    assert_eq!(found[6], Err(NoPosition::NoCaptureTime));
    assert_eq!(found[7], found[0]);

    // The same prepared tracks again, with other choices.
    let options = MatchOptions {
        zone_minutes: 1,
        clock_error: 10,
        longest_gap: Duration::from_secs(900),
    };
    let found = matcher.match_images(&images, &options).unwrap();
    assert_at(found[0], 10.25, 20.0);
    assert_at(found[2], 11.0 + 350.0 / 900.0, 20.0);
    assert_eq!(found[4], Err(NoPosition::OutsideTracks));
}

#[test]
fn matching_without_tracks_or_images() {
    let image = [Some(at(0)), None];
    for tracks in [&[][..], &[track(&[])]] {
        let matcher = TrackMatcher::new(tracks);
        assert_eq!(
            matcher.match_images(&image, &UTC),
            Ok(vec![
                Err(NoPosition::OutsideTracks),
                Err(NoPosition::NoCaptureTime)
            ])
        );
        assert_eq!(matcher.match_images(&[], &UTC), Ok(Vec::new()));
    }
    let matcher = TrackMatcher::new(&[walk()]);
    assert_eq!(matcher.match_images(&[], &UTC), Ok(Vec::new()));
}

/// The same numbers in every run.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32 % limit
    }
}

/// Nanoseconds after `NOON`.
fn after_noon(point: &GpxPoint) -> i64 {
    (point.time.seconds - NOON) * 1_000_000_000 + i64::from(point.time.nanos)
}

/// The rules again, by looking at every point of every track in the file's order.
fn plain_search(
    tracks: &[GpxTrack],
    image: i64,
    longest_gap: i64,
) -> Result<(f64, f64), NoPosition> {
    let mut best: Option<(i64, (f64, f64))> = None;
    let mut in_gap = false;
    for track in tracks {
        let mut before: Option<&GpxPoint> = None;
        let mut after: Option<&GpxPoint> = None;
        for point in &track.points {
            let time = after_noon(point);
            if time <= image && before.is_none_or(|before| time > after_noon(before)) {
                before = Some(point);
            }
            if time >= image && after.is_none_or(|after| time < after_noon(after)) {
                after = Some(point);
            }
        }
        let (Some(before), Some(after)) = (before, after) else {
            continue;
        };
        let to_before = image - after_noon(before);
        let to_after = after_noon(after) - image;
        if to_before + to_after > longest_gap {
            in_gap = true;
            continue;
        }
        let share = if to_before + to_after == 0 {
            0.0
        } else {
            to_before as f64 / (to_before + to_after) as f64
        };
        let mix = |before: f64, after: f64| before * (1.0 - share) + after * share;
        let position = (
            mix(before.position.lat, after.position.lat),
            mix(before.position.lon, after.position.lon),
        );
        let distance = to_before.min(to_after);
        if best.is_none_or(|(best, _)| distance < best) {
            best = Some((distance, position));
        }
    }
    match best {
        Some((_, position)) => Ok(position),
        None if in_gap => Err(NoPosition::GapTooLong),
        None => Err(NoPosition::OutsideTracks),
    }
}

#[test]
fn matching_agrees_with_a_plain_search_through_every_point() {
    // Few different times, so that points and images often meet at the same one.
    const NANOS: [u32; 4] = [0, 0, 1, 500_000_000];
    let mut random = Random(676);
    let (mut matched, mut in_gap, mut outside) = (0, 0, 0);
    for _ in 0..150 {
        let tracks: Vec<_> = (0..random.below(5))
            .map(|_| {
                let start = random.below(300);
                let length = 1 + random.below(300);
                let points: Vec<_> = (0..random.below(40))
                    .map(|_| {
                        exact_point(
                            i64::from(start + random.below(length)),
                            NANOS[random.below(4) as usize],
                            f64::from(random.below(160)) - 80.0,
                            f64::from(random.below(170)),
                        )
                    })
                    .collect();
                track(&points)
            })
            .collect();
        let gap = random.below(60);
        let options = MatchOptions {
            longest_gap: Duration::from_secs(gap.into()),
            ..UTC
        };
        let times: Vec<_> = (0..100)
            .map(|_| {
                (
                    i64::from(random.below(620)),
                    NANOS[random.below(4) as usize],
                )
            })
            .collect();
        let images: Vec<_> = times
            .iter()
            .map(|&(seconds, nanos)| Some(at_exact(seconds, nanos)))
            .collect();
        let found = TrackMatcher::new(&tracks)
            .match_images(&images, &options)
            .unwrap();
        assert_eq!(found.len(), times.len());
        for (&(seconds, nanos), found) in times.iter().zip(found) {
            let image = seconds * 1_000_000_000 + i64::from(nanos);
            match plain_search(&tracks, image, i64::from(gap) * 1_000_000_000) {
                Ok((lat, lon)) => {
                    assert_at(found, lat, lon);
                    matched += 1;
                }
                Err(reason) => {
                    assert_eq!(found, Err(reason), "{seconds} s {nanos} ns");
                    match reason {
                        NoPosition::GapTooLong => in_gap += 1,
                        _ => outside += 1,
                    }
                }
            }
        }
    }
    assert!(
        matched > 1_000 && in_gap > 1_000 && outside > 1_000,
        "{matched} matched, {in_gap} in a gap, {outside} outside"
    );
}
