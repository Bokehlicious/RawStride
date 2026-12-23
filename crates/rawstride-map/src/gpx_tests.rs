//! Every track here is made up (ADR 0028 L6-Q12).

use std::fs::{self, File};
use std::io;
use std::path::PathBuf;

use crate::gpx::{load, load_from, read_gpx_bytes};
use crate::*;

const GOOD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<gpx version="1.1" creator="test" xmlns="http://www.topografix.com/GPX/1/1">
  <metadata><name>A walk</name><time>2001-01-01T00:00:00Z</time></metadata>
  <trk>
    <name>Morning</name>
    <trkseg>
      <trkpt lat="10.5" lon="-20.25"><ele>100.5</ele><time>2026-05-01T08:00:00Z</time></trkpt>
      <trkpt lat="10.6" lon="-20.35"><time>2026-05-01T08:01:00.250Z</time></trkpt>
    </trkseg>
  </trk>
</gpx>
"#;

/// 2026-05-01 00:00:00 UTC.
const MAY_1: i64 = 1_777_593_600;

fn gpx(content: &str) -> String {
    format!(r#"<gpx xmlns="http://www.topografix.com/GPX/1/1">{content}</gpx>"#)
}

fn track(points: &str) -> String {
    gpx(&format!("<trk><trkseg>{points}</trkseg></trk>"))
}

const POINT: &str = r#"<trkpt lat="1" lon="2"><time>2026-05-01T00:00:00Z</time></trkpt>"#;

/// A track of one point with this content.
fn point(content: &str) -> String {
    track(&format!(r#"<trkpt lat="1" lon="2">{content}</trkpt>"#))
}

fn read(text: &str) -> Result<GpxFile, GpxError> {
    read_gpx_bytes(text.as_bytes())
}

fn only_point(text: &str) -> GpxPoint {
    let file = read(text).unwrap_or_else(|error| panic!("{error}: {text}"));
    assert_eq!(file.skipped, 0, "{text}");
    assert_eq!(file.tracks.len(), 1, "{text}");
    assert_eq!(file.tracks[0].points.len(), 1, "{text}");
    file.tracks[0].points[0]
}

fn time(text: &str) -> Option<GpxTime> {
    match read(&point(&format!("<time>{text}</time>"))) {
        Ok(file) => Some(file.tracks[0].points[0].time),
        Err(GpxError::NoUsablePoint { skipped: 1 }) => None,
        Err(error) => panic!("{error}: {text}"),
    }
}

fn altitude(content: &str) -> Option<f64> {
    only_point(&point(&format!(
        "<time>2026-05-01T00:00:00Z</time>{content}"
    )))
    .altitude
}

#[track_caller]
fn assert_damaged(text: &str) {
    let result = read(text);
    assert!(
        matches!(result, Err(GpxError::Damaged)),
        "{result:?}: {text}"
    );
}

#[track_caller]
fn assert_not_gpx(bytes: &[u8]) {
    let result = read_gpx_bytes(bytes);
    assert!(matches!(result, Err(GpxError::NotGpx)), "{result:?}");
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rawstride-gpx-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn gpx_points_have_time_position_and_altitude_in_the_files_order() {
    let file = read(GOOD).unwrap();
    let expected = GpxFile {
        tracks: vec![GpxTrack {
            points: vec![
                GpxPoint {
                    time: GpxTime {
                        seconds: MAY_1 + 8 * 3_600,
                        nanos: 0,
                    },
                    position: LatLon {
                        lat: 10.5,
                        lon: -20.25,
                    },
                    altitude: Some(100.5),
                },
                GpxPoint {
                    time: GpxTime {
                        seconds: MAY_1 + 8 * 3_600 + 60,
                        nanos: 250_000_000,
                    },
                    position: LatLon {
                        lat: 10.6,
                        lon: -20.35,
                    },
                    altitude: None,
                },
            ],
        }],
        skipped: 0,
    };
    assert_eq!(file, expected);

    // Points out of time order are not sorted.
    let later = POINT.replace("T00:", "T05:");
    let file = read(&track(&format!("{later}{POINT}"))).unwrap();
    let times: Vec<_> = file.tracks[0]
        .points
        .iter()
        .map(|point| point.time.seconds - MAY_1)
        .collect();
    assert_eq!(times, [5 * 3_600, 0]);
}

#[test]
fn gpx_segments_are_joined_and_tracks_are_not() {
    let segment = format!("<trkseg>{POINT}</trkseg>");
    let file = read(&gpx(&format!(
        "<trk>{segment}{segment}</trk><trk>{segment}</trk><trk><trkseg/></trk>"
    )))
    .unwrap();
    let points: Vec<_> = file.tracks.iter().map(|track| track.points.len()).collect();
    assert_eq!(points, [2, 1]);
}

#[test]
fn gpx_routes_and_places_are_passed_over_and_not_counted() {
    let others = r#"<wpt lat="5" lon="5"><time>2026-05-01T00:00:00Z</time></wpt><wpt lat="999" lon="5"/>
        <rte><rtept lat="6" lon="6"><time>2026-05-01T00:00:00Z</time></rtept><rtept/></rte>"#;
    let file = read(&gpx(&format!(
        "{others}<trk><trkseg>{POINT}</trkseg></trk>"
    )))
    .unwrap();
    assert_eq!((file.tracks.len(), file.skipped), (1, 0));
    assert_eq!(file.tracks[0].points.len(), 1);

    assert!(matches!(read(&gpx(others)), Err(GpxError::NoTrack)));
    assert!(matches!(read(&gpx("")), Err(GpxError::NoTrack)));
    assert!(matches!(read("<gpx/>"), Err(GpxError::NoTrack)));
}

#[test]
fn gpx_versions_and_prefixes_are_read() {
    let inside = format!("<trk><trkseg>{POINT}</trkseg></trk>");
    only_point(&format!("<gpx>{inside}</gpx>"));
    only_point(&format!(
        r#"<gpx version="1.0" xmlns="http://www.topografix.com/GPX/1/0">{inside}</gpx>"#
    ));
    let prefixed = inside
        .replace("</", "</g:")
        .replace("<t", "<g:t")
        .replace("<g:/", "</");
    only_point(&format!(
        r#"<g:gpx xmlns:g="http://www.topografix.com/GPX/1/1">{prefixed}</g:gpx>"#
    ));
    assert_damaged(&format!("<g:gpx>{prefixed}</g:gpx>"));
}

#[test]
fn gpx_only_a_points_own_values_count() {
    let own = "<ele>7</ele><time>2026-05-01T00:00:00Z</time>";
    for other in [
        "<extensions><time>2001-01-01T00:00:00Z</time><ele>9</ele></extensions>",
        "<link><time>2001-01-01T00:00:00Z</time><ele>9</ele></link>",
        r#"<x:time xmlns:x="other">2001-01-01T00:00:00Z</x:time><x:ele xmlns:x="other">9</x:ele>"#,
        r#"<time xmlns="other">2001-01-01T00:00:00Z</time><ele xmlns="other">9</ele>"#,
        "<undeclared:time>2001-01-01T00:00:00Z</undeclared:time>",
    ] {
        for content in [format!("{own}{other}"), format!("{other}{own}")] {
            let point = only_point(&point(&content));
            assert_eq!(point.time.seconds, MAY_1, "{content}");
            assert_eq!(point.altitude, Some(7.0), "{content}");
        }
        assert!(
            matches!(
                read(&point(other)),
                Err(GpxError::NoUsablePoint { skipped: 1 })
            ),
            "{other}"
        );
    }

    let foreign_track = format!(r#"<trk xmlns="other"><trkseg>{POINT}</trkseg></trk>"#);
    assert!(matches!(read(&gpx(&foreign_track)), Err(GpxError::NoTrack)));
}

#[test]
fn gpx_values_in_pieces_are_joined() {
    for value in [
        "1&#48;0",
        "1&#x30;0",
        "1<!-- a comment -->00",
        "1<![CDATA[0]]>0",
        "<![CDATA[100]]>",
        "1<?pi?>00",
        " \n 100 \t",
    ] {
        assert_eq!(
            altitude(&format!("<ele>{value}</ele>")),
            Some(100.0),
            "{value}"
        );
    }
    assert_eq!(
        time("2026-05-01<!-- -->T00:00&#58;<![CDATA[07]]>Z").map(|time| time.seconds),
        Some(MAY_1 + 7)
    );
    let text = track(POINT).replace(r#"lat="1""#, r#"lat="1&#48;""#);
    assert_eq!(only_point(&text).position.lat, 10.0);
}

#[test]
fn gpx_values_with_other_references_or_elements_are_unreadable() {
    for value in [
        "1&amp;00",
        "1&unknown;00",
        "1&#0;00",
        "1<b/>00",
        "1<b>0</b>0",
    ] {
        assert_eq!(altitude(&format!("<ele>{value}</ele>")), None, "{value}");
    }
    assert_eq!(time("2026-05-01T00:00:00&unknown;Z"), None);
    assert_eq!(time("2026-05-01T00:00:00<b/>Z"), None);
    let text = track(POINT).replace(r#"lat="1""#, r#"lat="1&unknown;""#);
    assert!(matches!(
        read(&text),
        Err(GpxError::NoUsablePoint { skipped: 1 })
    ));
}

#[test]
fn gpx_a_value_given_twice_is_unreadable() {
    let own = "<time>2026-05-01T00:00:00Z</time>";
    for content in [
        format!("{own}{own}"),
        format!("{own}<time/>"),
        format!("<time/>{own}"),
    ] {
        assert!(
            matches!(
                read(&point(&content)),
                Err(GpxError::NoUsablePoint { skipped: 1 })
            ),
            "{content}"
        );
    }
    assert_eq!(altitude("<ele>1</ele><ele>1</ele>"), None);
    // One point's values do not reach the next point.
    let file = read(&track(&format!(
        r#"<trkpt lat="1" lon="2">{own}<ele>5</ele></trkpt><trkpt lat="1" lon="2">{own}</trkpt><trkpt lat="1" lon="2"/>"#
    )))
    .unwrap();
    let altitudes: Vec<_> = file.tracks[0]
        .points
        .iter()
        .map(|point| point.altitude)
        .collect();
    assert_eq!(altitudes, [Some(5.0), None]);
    assert_eq!(file.skipped, 1);
}

#[test]
fn gpx_times_are_converted_to_utc() {
    for (text, seconds) in [
        ("1970-01-01T00:00:00Z", 0),
        ("1969-12-31T23:59:59Z", -1),
        ("2000-03-01T00:00:00Z", 951_868_800),
        ("2026-05-01T00:00:00Z", MAY_1),
        (" 2026-05-01T00:00:00 ", MAY_1),
        ("2026-05-01T01:30:00+02:00", MAY_1 - 1_800),
        ("2026-05-01T01:30:00+0200", MAY_1 - 1_800),
        ("2026-05-01T01:30:00+02", MAY_1 - 1_800),
        ("2026-04-30T20:00:00-05:30", MAY_1 + 5_400),
        ("2027-01-01T00:30:00+01:00", MAY_1 + 245 * 86_400 - 1_800),
        ("2026-04-30T24:00:00Z", MAY_1),
    ] {
        assert_eq!(time(text), Some(GpxTime { seconds, nanos: 0 }), "{text}");
    }
}

#[test]
fn gpx_times_keep_their_fraction() {
    for (text, seconds, nanos) in [
        ("2026-05-01T00:00:00.5Z", MAY_1, 500_000_000),
        ("2026-05-01T00:00:00.001Z", MAY_1, 1_000_000),
        ("2026-05-01T00:00:00,25+00:00", MAY_1, 250_000_000),
        ("2026-05-01T00:00:00.123456789999", MAY_1, 123_456_789),
        ("1969-12-31T23:59:59.75Z", -1, 750_000_000),
    ] {
        assert_eq!(time(text), Some(GpxTime { seconds, nanos }), "{text}");
    }
    assert!(time("2026-05-01T00:00:00.5Z") > time("2026-05-01T00:00:00.25Z"));
}

#[test]
fn gpx_leap_days_exist_only_in_leap_years() {
    for (day, march) in [
        ("2024-02-29", "2024-03-01"),
        ("2000-02-29", "2000-03-01"),
        ("2023-02-28", "2023-03-01"),
    ] {
        let day = time(&format!("{day}T00:00:00Z")).unwrap();
        let march = time(&format!("{march}T00:00:00Z")).unwrap();
        assert_eq!(march.seconds - day.seconds, 86_400);
    }
    assert_eq!(time("2023-02-29T00:00:00Z"), None);
    assert_eq!(time("1900-02-29T00:00:00Z"), None);
}

#[test]
fn gpx_what_is_not_a_date_and_time_is_unreadable() {
    for text in [
        "",
        "yesterday",
        "2026-05-01",
        "2026-05-01T",
        "2026-05-01 00:00:00Z",
        "2026-05-01T00:00Z",
        "2026-13-01T00:00:00Z",
        "2026-00-01T00:00:00Z",
        "2026-04-31T00:00:00Z",
        "2026-05-00T00:00:00Z",
        "2026-05-01T24:00:01Z",
        "2026-05-01T25:00:00Z",
        "2026-05-01T00:60:00Z",
        "2026-05-01T00:00:60Z",
        "2026-05-01T00:00:00.Z",
        "2026-05-01T00:00:00.5xZ",
        "2026-05-01T00:00:00+",
        "2026-05-01T00:00:00+02:60",
        "2026-05-01T00:00:00+14:01",
        "2026-05-01T00:00:00+2:00",
        "2026-05-01T00:00:00+å1",
        "2026-05-01T00:00:00ZZ",
        "2026-05-01T00:00:00:00Z",
        "2026-05-01-01T00:00:00Z",
        "+026-05-01T00:00:00Z",
        "26-05-01T00:00:00Z",
    ] {
        assert_eq!(time(text), None, "{text}");
    }
}

#[test]
fn gpx_points_without_a_time_or_position_are_skipped_and_counted() {
    let time = "<time>2026-05-01T00:00:00Z</time>";
    let bad = [
        r#"lat="90.0001" lon="0""#,
        r#"lat="-90.0001" lon="0""#,
        r#"lat="0" lon="180.0001""#,
        r#"lat="0" lon="-180.0001""#,
        r#"lat="NaN" lon="0""#,
        r#"lat="0" lon="inf""#,
        r#"lat="" lon="0""#,
        r#"lat="1,5" lon="0""#,
        r#"lat="0""#,
        r#"lon="0""#,
        r#"x:lat="0" lon="0""#,
        "",
    ];
    let mut points: String = bad
        .iter()
        .map(|attributes| format!("<trkpt {attributes}>{time}</trkpt>"))
        .collect();
    points += r#"<trkpt lat="0" lon="0"/><trkpt lat="0" lon="0"><time>never</time></trkpt>"#;
    let skipped = bad.len() + 2;
    let result = read(&track(&points));
    assert!(
        matches!(result, Err(GpxError::NoUsablePoint { skipped: count }) if count == skipped),
        "{result:?}"
    );

    for limits in [r#"lat="90" lon="180""#, r#"lat='-90' lon='-180'"#] {
        points += &format!("<trkpt {limits}>{time}</trkpt>");
    }
    let file = read(&track(&points)).unwrap();
    assert_eq!(file.skipped, skipped);
    let positions: Vec<_> = file.tracks[0]
        .points
        .iter()
        .map(|point| (point.position.lat, point.position.lon))
        .collect();
    assert_eq!(positions, [(90.0, 180.0), (-90.0, -180.0)]);

    assert!(matches!(
        read(&gpx("<trk/>")),
        Err(GpxError::NoUsablePoint { skipped: 0 })
    ));
}

#[test]
fn gpx_a_point_without_a_usable_altitude_is_kept() {
    for content in [
        "",
        "<ele/>",
        "<ele>high</ele>",
        "<ele>NaN</ele>",
        "<ele>inf</ele>",
        "<ele>1e999</ele>",
    ] {
        assert_eq!(altitude(content), None, "{content}");
    }
    assert_eq!(altitude("<ele>-12.5</ele>"), Some(-12.5));
}

#[test]
fn gpx_a_file_cut_off_anywhere_is_refused() {
    let whole = GOOD.trim_end();
    let root = whole.find("<gpx").unwrap() + "<gpx".len();
    for end in 0..whole.len() {
        let result = read(&whole[..end]);
        if end < root {
            assert!(matches!(result, Err(GpxError::NotGpx)), "{end}: {result:?}");
        } else {
            assert!(
                matches!(result, Err(GpxError::Damaged)),
                "{end}: {result:?}"
            );
        }
    }
    assert!(read(whole).is_ok());

    // Also after many good points.
    let long = track(&POINT.repeat(5_000));
    assert_damaged(long.strip_suffix("</gpx>").unwrap());
}

#[test]
fn gpx_files_that_are_not_well_formed_are_refused() {
    let good = track(POINT);
    for damaged in [
        // The elements.
        good.replace("</trkseg>", ""),
        good.replace("</trkseg></trk>", "</trk></trkseg>"),
        good.replace("</time>", "</ele>"),
        format!("{good}</gpx>"),
        good.replace("</trkseg>", "<></></trkseg>"),
        good.replace("</trkseg>", "<1/></trkseg>"),
        good.replace("</trkseg>", "<!-- a -- b --></trkseg>"),
        good.replace("</trkseg>", "<!-- open </trkseg>"),
        good.replace("</trkseg>", "a & b</trkseg>"),
        good.replace("</trkseg>", r#"<?xml version="1.0"?></trkseg>"#),
        good.replace("</trkseg>", "<!DOCTYPE gpx></trkseg>"),
        // Outside the root.
        format!("{good}{good}"),
        format!("{good}<other/>"),
        format!("{good}text"),
        format!("{good}&#32;"),
        format!("{good}<![CDATA[]]>"),
        format!("text{good}"),
        // A point's attributes.
        good.replace(r#"lat="1""#, r#"lat="1" lat="1""#),
        good.replace(r#"lat="1""#, "lat=1"),
        good.replace(r#"lat="1""#, "lat"),
        good.replace(r#"lat="1""#, r#"lat="1"#),
        good.replace(r#"lat="1" "#, r#"lat="1""#),
        good.replace(r#"lat="1""#, r#"lat="<1""#),
    ] {
        assert_damaged(&damaged);
    }
    // What may stand outside the root.
    only_point(&format!(
        "<?xml version='1.0'?>\n<!-- a --><!DOCTYPE gpx>\n<?pi?>{good}\r\n\t <!-- b --><?pi?>"
    ));
}

#[test]
fn gpx_a_nul_byte_anywhere_is_damage() {
    let good = GOOD.as_bytes();
    let root = GOOD.find("<gpx").unwrap();
    for at in 0..=good.len() {
        let mut bytes = good.to_vec();
        bytes.insert(at, 0);
        let result = read_gpx_bytes(&bytes);
        if (root + 1..=root + 3).contains(&at) {
            // Inside the root's name: refused, but no longer known as a GPX file.
            assert!(matches!(result, Err(GpxError::NotGpx)), "{at}: {result:?}");
        } else {
            assert!(matches!(result, Err(GpxError::Damaged)), "{at}: {result:?}");
        }
    }
    let mut bytes = good.to_vec();
    bytes.extend([0; 4_096]);
    assert!(matches!(read_gpx_bytes(&bytes), Err(GpxError::Damaged)));
}

#[test]
fn gpx_an_unknown_entity_between_the_points_is_damage() {
    let good = track(POINT);
    for place in ["<trk>", "<trkseg>", "<time>", "</trk>"] {
        let with = |reference: &str| good.replacen(place, &format!("{reference}{place}"), 1);
        assert_damaged(&with("&more;"));
        assert_damaged(&with("&#0;"));
        only_point(&with("&#32;&amp;"));
    }
    // A name may hold one, since names are not used.
    only_point(&good.replace("<trkseg>", "<name>a&aring;b</name><trkseg>"));
}

#[test]
fn gpx_other_files_are_not_gpx() {
    assert_not_gpx(b"");
    assert_not_gpx(b" \n");
    assert_not_gpx(b"plain text");
    assert_not_gpx(b"\xFF\xD8\xFF\xE0\0\x10JFIF\0<>&");
    assert_not_gpx(&[0; 100]);
    assert_not_gpx(b"<kml><trk/></kml>");
    assert_not_gpx(b"<!DOCTYPE html><html><br></html>");
    assert_not_gpx(b"<GPX/>");
    let utf_16: Vec<u8> = format!("\u{feff}{GOOD}")
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert!(read_gpx_bytes(&utf_16).is_err());
}

#[test]
fn gpx_names_in_another_encoding_and_a_byte_order_mark_are_accepted() {
    for declared in ["UTF-8", "ISO-8859-1"] {
        let text = GOOD.replace("UTF-8", declared);
        let (before, after) = text.split_once("Morning").unwrap();
        let bytes = [before.as_bytes(), b"Sm\xE5land", after.as_bytes()].concat();
        assert_eq!(read_gpx_bytes(&bytes).unwrap(), read(GOOD).unwrap());
    }
    assert_eq!(
        read(&format!("\u{feff}{GOOD}")).unwrap(),
        read(GOOD).unwrap()
    );
}

#[test]
fn gpx_entities_open_nothing_and_are_not_expanded() {
    let folder = temp_dir("entity");
    let secret = folder.join("altitude.txt");
    fs::write(&secret, "55").unwrap();
    let mut entities = format!(
        r#"<!ENTITY file SYSTEM "{}"><!ENTITY e0 "9999999999">"#,
        secret.display()
    );
    for level in 1..30 {
        let inner = format!("&e{};", level - 1).repeat(10);
        entities += &format!(r#"<!ENTITY e{level} "{inner}">"#);
    }
    let doctype = format!("<!DOCTYPE gpx [{entities}]>");
    let time = "<time>2026-05-01T00:00:00Z</time>";
    for value in ["&file;", "&e0;", "&e29;"] {
        let text = point(&format!("{time}<ele>{value}</ele>"));
        assert_eq!(
            only_point(&format!("{doctype}{text}")).altitude,
            None,
            "{value}"
        );
        assert_damaged(&format!("{doctype}{}", track(&format!("{POINT}{value}"))));
    }
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn gpx_deep_nesting_does_not_crash() {
    let levels = 70_000;
    let nested = format!("{}{}", "<a>".repeat(levels), "</a>".repeat(levels));
    assert_damaged(&gpx(&format!(
        "<trk><trkseg>{POINT}</trkseg></trk><extensions>{nested}</extensions>"
    )));
    assert_damaged(&gpx(&"<a>".repeat(levels)));
    assert_not_gpx(nested.as_bytes());

    // The root is the first of the 256 levels.
    let with = |levels: usize| {
        let nested = format!("{}{}", "<a>".repeat(levels), "</a>".repeat(levels));
        gpx(&format!("<trk><trkseg>{POINT}</trkseg></trk>{nested}"))
    };
    only_point(&with(255));
    assert_damaged(&with(256));
}

#[test]
fn gpx_size_limit_is_exact() {
    assert_eq!(MAX_GPX_FILE_SIZE, 100_000_000);
    let folder = temp_dir("size");
    let path = folder.join("track.gpx");
    fs::write(&path, GOOD).unwrap();
    let size = GOOD.len() as u64;
    assert_eq!(load(&path, size).unwrap(), GOOD.as_bytes());
    assert!(matches!(load(&path, size - 1), Err(GpxError::TooLarge)));

    // One byte above the real limit, without writing the bytes.
    let large = folder.join("large.gpx");
    File::create(&large)
        .unwrap()
        .set_len(MAX_GPX_FILE_SIZE + 1)
        .unwrap();
    assert!(matches!(read_gpx(&large), Err(GpxError::TooLarge)));
    fs::remove_dir_all(folder).unwrap();
}

/// Counts what is read of a file that never ends.
struct Endless(u64);

impl io::Read for Endless {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        buffer.fill(b' ');
        self.0 += buffer.len() as u64;
        Ok(buffer.len())
    }
}

#[test]
fn gpx_reading_stops_when_the_file_has_grown() {
    let mut source = Endless(0);
    let result = load_from(&mut source, 100_000);
    assert!(matches!(result, Err(GpxError::TooLarge)));
    assert_eq!(source.0, 100_001);
    assert_eq!(load_from(&b"abc"[..], 3).unwrap(), b"abc");
    assert!(matches!(
        load_from(&b"abcd"[..], 3),
        Err(GpxError::TooLarge)
    ));
}

#[test]
fn gpx_a_file_on_the_disk_is_read_and_left_unchanged() {
    let folder = temp_dir("disk");
    let path = folder.join("tur å.gpx");
    fs::write(&path, GOOD).unwrap();
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(read_gpx(&path).unwrap(), read(GOOD).unwrap());
    assert_eq!(fs::read(&path).unwrap(), GOOD.as_bytes());
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);

    let missing = read_gpx(&folder.join("missing.gpx"));
    assert!(
        matches!(&missing, Err(GpxError::Unreadable(error)) if error.kind() == io::ErrorKind::NotFound),
        "{missing:?}"
    );
    assert!(matches!(read_gpx(&folder), Err(GpxError::Unreadable(_))));
    fs::remove_dir_all(folder).unwrap();
}
