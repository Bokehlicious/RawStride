//! The map of the Match GPX Track window (ADR 0028 L7): the line of its tracks, the pins of the
//! images that get a position, and the map's view.
//! The input and the drawing are the window's.

use std::fmt;
use std::time::Duration;

use rawstride_map::{
    ClusterIndex, GpxTime, GpxTrack, LatLon, MapView, WorldPoint, clip_line, simplify_line,
    tile_zoom, to_world,
};

use crate::KeptView;
use crate::map_draw::{LOCATION_STREET_ZOOM, pins_in_view};
use crate::match_gpx::MatchResult;
use crate::match_gpx_files::{GpxState, ListedGpx};

/// The room between the track and the map's edges, in points.
const TRACK_MARGIN: f64 = 30.0;

/// How far the thinned line can be from the real one, in points on the screen.
const LINE_TOLERANCE: f64 = 0.5;

/// The width of the line, in points. A piece that is shorter is a dot.
pub const TRACK_WIDTH: f64 = 3.0;

/// How far outside the map the line goes on, so that its cut ends are not seen, in points.
const OUTSIDE: f64 = 10.0;

/// What is drawn of a track, in points from the map's upper left corner.
#[derive(Clone, Debug, PartialEq)]
pub enum TrackPiece {
    Line(Vec<[f64; 2]>),
    Dot([f64; 2]),
}

/// A pin for one image to be written, or for several with their number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImagePin {
    /// In points from the map's upper left corner.
    pub at: [f64; 2],
    pub count: u32,
    /// One of the images at least was taken in the hour of a clock change (L7-Q31).
    pub to_check: bool,
}

/// What is seen on the map of an image to be written.
#[derive(Clone, Copy, PartialEq)]
struct PlacedImage {
    position: LatLon,
    to_check: bool,
}

#[derive(Clone, Copy)]
struct TrackPoint {
    time: GpxTime,
    at: WorldPoint,
}

/// A part of a track without a break, thinned.
struct Piece {
    line: Vec<WorldPoint>,
    bounds: Bounds,
}

struct Thinned {
    longest_gap: Duration,
    whole_zoom: u8,
    pieces: Vec<Piece>,
}

/// The tracks of the usable files on the map, and what the map shows of the world.
#[derive(Default)]
pub struct GpxMap {
    /// The files the tracks are from, in order.
    files: Vec<u64>,
    /// Each track's points as the matcher uses them.
    tracks: Vec<Vec<TrackPoint>>,
    /// `None` without a track.
    bounds: Option<Bounds>,
    /// How far from the map's left edge the track begins at least when all of it is shown.
    left_room: f64,
    /// Where the user left the map; `None` while it shows all of the track.
    kept: Option<KeptView>,
    thinned: Option<Thinned>,
    /// The images to be written, in the list's order.
    images: Vec<PlacedImage>,
    /// `images` grouped as the Map view's pins, by their places in the list.
    groups: Option<ClusterIndex>,
    #[cfg(test)]
    times_thinned: usize,
    #[cfg(test)]
    times_grouped: usize,
}

impl fmt::Debug for GpxMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpxMap")
            .field("files", &self.files)
            .field("kept", &self.kept)
            .finish_non_exhaustive()
    }
}

impl GpxMap {
    /// Takes the tracks and the images to be written, both from one result. False when there is no
    /// track: then the view is forgotten too.
    pub fn take_in(&mut self, result: &MatchResult) -> bool {
        self.set_images(result);
        self.set_files(result.files)
    }

    /// Groups the images only when one, its place or its colour is another than before.
    fn set_images(&mut self, result: &MatchResult) {
        let images = || {
            result.to_write().map(|image| PlacedImage {
                position: image.position,
                to_check: image.in_clock_change,
            })
        };
        if images().eq(self.images.iter().copied()) {
            return;
        }
        #[cfg(test)]
        {
            self.times_grouped += 1;
        }
        self.images = images().collect();
        // Leaves out a place that is no number, and keeps the numbers of the others.
        const NOWHERE: WorldPoint = WorldPoint {
            x: f64::NAN,
            y: f64::NAN,
        };
        let places = self.images.iter().map(|image| to_world(image.position));
        let places: Vec<_> = places.map(|place| place.unwrap_or(NOWHERE)).collect();
        self.groups = ClusterIndex::build(&places, &|| false);
    }

    /// The pins seen in `view`, those to be checked last, so that none is under another.
    pub fn pins(&self, view: &MapView) -> Vec<ImagePin> {
        let Some(groups) = &self.groups else {
            return Vec::new();
        };
        let to_check = |image: u32| {
            let image = self.images.get(image as usize);
            image.is_some_and(|image| image.to_check)
        };
        let mut pins: Vec<_> = pins_in_view(view, groups)
            .into_iter()
            .map(|pin| ImagePin {
                at: view.to_screen(pin.position),
                count: pin.count,
                to_check: groups.members(pin.key).into_iter().any(to_check),
            })
            .collect();
        // The sort is stable.
        pins.sort_by_key(|pin| pin.to_check);
        pins
    }

    /// Takes the tracks of the usable files. False when there is none.
    fn set_files(&mut self, files: &[ListedGpx]) -> bool {
        let usable = || {
            files.iter().filter_map(|file| match &file.state {
                GpxState::Usable(usable) => Some((file.id(), usable)),
                GpxState::Reading | GpxState::Refused(_) => None,
            })
        };
        if !usable().map(|(id, _)| id).eq(self.files.iter().copied()) {
            self.files = usable().map(|(id, _)| id).collect();
            self.tracks = usable()
                .flat_map(|(_, usable)| usable.tracks.iter().map(points_in_time_order))
                .collect();
            self.bounds = bounds_of_tracks(&self.tracks);
            self.thinned = None;
        }
        if self.bounds.is_none() {
            self.kept = None;
        }
        self.bounds.is_some()
    }

    /// Leaves `room` points at the left of the track for the map's buttons while all of it is shown
    /// (L7-Q36).
    pub fn set_left_room(&mut self, room: f64) {
        self.left_room = room;
    }

    /// What a map of `width` × `height` points shows; `None` without a track or without room.
    pub fn view(&self, width: f64, height: f64, max_zoom: f64) -> Option<MapView> {
        let bounds = self.bounds?;
        let mut view = MapView::new(width, height, max_zoom)?;
        if let Some(kept) = self.kept {
            view.centre = kept.centre;
            view.zoom = kept.zoom.min(max_zoom);
        } else {
            let left = self.left_room.max(TRACK_MARGIN);
            // Fitted in the part of the map that is left, with the same margin on its four sides.
            view.width = (width - left + TRACK_MARGIN).max(1.0);
            view.fit(bounds.min, bounds.max, TRACK_MARGIN);
            view.zoom = view.zoom.min(LOCATION_STREET_ZOOM);
            // In the middle of the whole map, moved aside only as far as the buttons need.
            let size = view.world_size();
            let begins = (width - (bounds.max.x - bounds.min.x) * size) / 2.0;
            view.centre = bounds.centre();
            view.centre.x -= (left - begins).max(0.0) / size;
        }
        // Keeps the centre inside the world at this zoom.
        view.set_size(width, height);
        Some(view)
    }

    /// The user has moved or zoomed the map to `view`.
    pub fn keep(&mut self, view: &MapView) {
        self.kept = Some(KeptView {
            centre: view.centre,
            zoom: view.zoom,
        });
    }

    /// The map shows all of the track again, also when a file comes or goes.
    pub fn show_all(&mut self) {
        self.kept = None;
    }

    /// What is seen of the tracks in `view`. A track is broken where two points are further apart
    /// than `longest_gap`, since it gives no position there.
    pub fn pieces(&mut self, longest_gap: Duration, view: &MapView) -> Vec<TrackPiece> {
        let whole_zoom = tile_zoom(view);
        let made = self.thinned.take().filter(|thinned| {
            thinned.longest_gap == longest_gap && thinned.whole_zoom == whole_zoom
        });
        let thinned = made.unwrap_or_else(|| {
            #[cfg(test)]
            {
                self.times_thinned += 1;
            }
            Thinned {
                longest_gap,
                whole_zoom,
                pieces: thinned_pieces(&self.tracks, longest_gap, whole_zoom),
            }
        });
        let min = view.to_world_point([-OUTSIDE, -OUTSIDE]);
        let max = view.to_world_point([view.width + OUTSIDE, view.height + OUTSIDE]);
        let mut seen = Vec::new();
        for Piece { line, bounds } in &thinned.pieces {
            if bounds.length() * view.world_size() < TRACK_WIDTH {
                seen.push(TrackPiece::Dot(view.to_screen(bounds.centre())));
                continue;
            }
            // Clipped here, since a place far outside the map is not exact in the drawing's `f32`.
            for line in clip_line(line, min, max) {
                let line = line.into_iter().map(|point| view.to_screen(point));
                seen.push(TrackPiece::Line(line.collect()));
            }
        }
        self.thinned = Some(thinned);
        seen
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    min: WorldPoint,
    max: WorldPoint,
}

impl Bounds {
    fn around(points: impl IntoIterator<Item = WorldPoint>) -> Option<Self> {
        let mut points = points.into_iter();
        let first = points.next()?;
        let start = Self {
            min: first,
            max: first,
        };
        Some(points.fold(start, |bounds, point| Self {
            min: WorldPoint {
                x: bounds.min.x.min(point.x),
                y: bounds.min.y.min(point.y),
            },
            max: WorldPoint {
                x: bounds.max.x.max(point.x),
                y: bounds.max.y.max(point.y),
            },
        }))
    }

    fn length(&self) -> f64 {
        (self.max.x - self.min.x).hypot(self.max.y - self.min.y)
    }

    fn centre(&self) -> WorldPoint {
        WorldPoint {
            x: self.min.x.midpoint(self.max.x),
            y: self.min.y.midpoint(self.max.y),
        }
    }
}

/// The points that `TrackMatcher::new` keeps: in time order, and of several at one time the first
/// in the file.
fn points_in_time_order(track: &GpxTrack) -> Vec<TrackPoint> {
    let mut points: Vec<_> = track
        .points
        .iter()
        .filter_map(|point| {
            Some(TrackPoint {
                time: point.time,
                at: to_world(point.position)?,
            })
        })
        .collect();
    // The sort is stable.
    points.sort_by_key(|point| point.time);
    points.dedup_by_key(|point| point.time);
    points
}

/// All of the tracks, whatever the longest gap, so that a choice of it never moves the map.
fn bounds_of_tracks(tracks: &[Vec<TrackPoint>]) -> Option<Bounds> {
    let mut bounds = Bounds::around(tracks.iter().flatten().map(|point| point.at))?;
    let mut steps = tracks.iter().flat_map(|track| track.windows(2));
    if steps.any(|step| matches!(step, [a, b] if over_the_edge(a.at, b.at).is_some())) {
        bounds.min.x = 0.0;
        bounds.max.x = 1.0;
    }
    Some(bounds)
}

/// The pieces of the tracks, thinned enough for every zoom from `whole_zoom` up to the next one.
fn thinned_pieces(tracks: &[Vec<TrackPoint>], longest_gap: Duration, whole_zoom: u8) -> Vec<Piece> {
    let largest_world = rawstride_map::TILE_SIZE * (f64::from(whole_zoom) + 1.0).exp2();
    tracks
        .iter()
        .flat_map(|track| broken(track, longest_gap))
        .filter_map(|line| {
            Some(Piece {
                bounds: Bounds::around(line.iter().copied())?,
                line: simplify_line(&line, LINE_TOLERANCE / largest_world),
            })
        })
        .collect()
}

/// The track's pieces: broken in a gap longer than `longest_gap`, and at the map's edge where it
/// crosses the 180th meridian.
fn broken(track: &[TrackPoint], longest_gap: Duration) -> Vec<Vec<WorldPoint>> {
    let mut pieces = Vec::new();
    let mut piece = Vec::new();
    let mut last: Option<TrackPoint> = None;
    for &point in track {
        if let Some(last) = last {
            if nanos_between(last.time, point.time) > longest_gap.as_nanos() {
                pieces.push(std::mem::take(&mut piece));
            } else if let Some((out, back)) = over_the_edge(last.at, point.at) {
                piece.push(out);
                pieces.push(std::mem::replace(&mut piece, vec![back]));
            }
        }
        piece.push(point.at);
        last = Some(point);
    }
    pieces.push(piece);
    pieces
}

fn nanos_between(a: GpxTime, b: GpxTime) -> u128 {
    let nanos = |time: GpxTime| i128::from(time.seconds) * 1_000_000_000 + i128::from(time.nanos);
    nanos(a).abs_diff(nanos(b))
}

/// Where the way from `a` to `b` leaves the map and comes back when the short way crosses the
/// 180th meridian, which the matcher takes too.
fn over_the_edge(a: WorldPoint, b: WorldPoint) -> Option<(WorldPoint, WorldPoint)> {
    let way = b.x - a.x;
    if way.abs() <= 0.5 {
        return None;
    }
    let (out, back) = if way < 0.0 { (1.0, 0.0) } else { (0.0, 1.0) };
    let short_way = way + out - back;
    let part = ((out - a.x) / short_way).clamp(0.0, 1.0);
    let y = a.y + (b.y - a.y) * part;
    Some((WorldPoint { x: out, y }, WorldPoint { x: back, y }))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use rawstride_map::GpxPoint;
    use rawstride_metadata::{ImagePosition, ImageTime, ImageZone, TimeAndPosition};

    use super::*;
    use crate::computer_zone::ZoneAtTime;
    use crate::match_gpx::{
        GivenImage, ImageList, ImageStatus, MatchChoices, MatchGpx, ZoneChoice,
    };
    use crate::match_gpx_files::tests::{gpx, point, threads};

    /// A bent track with a point each minute.
    fn map() -> GpxMap {
        let points = (0..200_i32).map(|minute| GpxPoint {
            time: GpxTime {
                seconds: i64::from(minute) * 60,
                nanos: 0,
            },
            position: LatLon {
                lat: 20.0 + f64::from(minute % 7) * 0.01,
                lon: 40.0 + f64::from(minute) * 0.01,
            },
            altitude: None,
        });
        let track = GpxTrack {
            points: points.collect(),
        };
        let tracks = vec![points_in_time_order(&track)];
        GpxMap {
            bounds: bounds_of_tracks(&tracks),
            tracks,
            ..GpxMap::default()
        }
    }

    #[test]
    fn the_line_is_thinned_again_only_for_another_gap_or_whole_zoom() {
        let mut map = map();
        let gap = Duration::from_secs(300);
        let mut view = map.view(880.0, 288.0, 12.0).unwrap();
        view.zoom = 8.25;
        map.pieces(gap, &view);
        assert_eq!(map.times_thinned, 1);
        view.zoom = 8.99;
        view.pan_by(40.0, -20.0);
        map.pieces(gap, &view);
        assert_eq!(map.times_thinned, 1);
        for (zoom, gap, times) in [(9.0, 300, 2), (8.9, 300, 3), (8.9, 30, 4), (8.1, 30, 4)] {
            view.zoom = zoom;
            map.pieces(Duration::from_secs(gap), &view);
            assert_eq!(map.times_thinned, times, "{zoom} {gap}");
        }
    }

    #[test]
    fn a_kept_view_is_never_past_the_maps_largest_zoom() {
        let mut map = map();
        let mut view = map.view(880.0, 288.0, 19.0).unwrap();
        view.zoom = 17.0;
        map.keep(&view);
        for (max_zoom, zoom) in [(19.0, 17.0), (12.0, 12.0), (19.0, 17.0)] {
            assert_eq!(map.view(880.0, 288.0, max_zoom).unwrap().zoom, zoom);
        }
    }

    #[test]
    fn far_outside_the_map_the_line_is_cut() {
        let mut map = map();
        let mut view = map.view(880.0, 288.0, 19.0).unwrap();
        // A corner of the track: the points between corners are thinned away.
        view.centre = map.tracks[0][104].at;
        view.zoom = 19.0;
        let pieces = map.pieces(Duration::from_secs(300), &view);
        let [TrackPiece::Line(line)] = pieces.as_slice() else {
            panic!("{pieces:?}");
        };
        let corner = |&[x, y]: &[f64; 2]| (x - 440.0).hypot(y - 144.0) < 0.01;
        assert!(line.iter().any(corner), "{line:?}");
        for [x, y] in line {
            assert!((-10.1..=890.1).contains(x) && (-10.1..=298.1).contains(y));
        }
    }

    /// The images "a", "b" and "c", with "a" marked, and a track all of 2026-07-15 UTC.
    fn calculation() -> MatchGpx {
        let given = |name: &str| GivenImage {
            path: name.into(),
            absolute: Path::new("/disk").join(name),
            status: ImageStatus::Writable,
        };
        // The hour 02 is in a clock change.
        let zone = |time: &ImageTime| {
            Some(ZoneAtTime {
                minutes: 120,
                in_clock_change: time.hour == 2,
            })
        };
        let (read, wake, threads) = threads();
        let shown = ["a", "b", "c"].map(given).to_vec();
        let mut calculation =
            MatchGpx::start(vec![given("a")], shown, Box::new(zone), wake, read).unwrap();
        calculation.set_choices(MatchChoices {
            list: ImageList::Shown,
            ..calculation.choices()
        });
        let minutes = (0..=1_440).map(|minute| {
            let lat = f64::from(minute) / 60.0;
            point(1_784_073_600 + i64::from(minute) * 60, lat, Some(12.0))
        });
        calculation.add_file("a.gpx".into());
        threads.next_read().answer(Ok(gpx(minutes.collect())));
        while calculation.result().calculating {
            threads.wait("the tracks");
        }
        calculation
    }

    fn read(calculation: &mut MatchGpx, name: &str, hour: u8, zone: ImageZone) {
        let held = TimeAndPosition {
            capture_time: Some(ImageTime {
                year: 2026,
                month: 7,
                day: 15,
                hour,
                minute: 0,
                second: 0,
                nanosecond: 0,
                zone,
            }),
            position: ImagePosition::Missing,
        };
        calculation.add_read(vec![(Path::new("/disk").join(name), Ok(held))]);
    }

    #[test]
    fn the_images_are_grouped_again_only_for_another_image_place_or_colour() {
        let mut calculation = calculation();
        let mut map = GpxMap::default();
        let mut grouped = |calculation: &mut MatchGpx| {
            assert!(map.take_in(&calculation.result()));
            // Drawn, moved and zoomed.
            let mut view = map.view(880.0, 288.0, 12.0).unwrap();
            let pins = map.pins(&view);
            view.zoom += 1.5;
            view.pan_by(40.0, -20.0);
            map.pins(&view);
            let images: u32 = pins.iter().map(|pin| pin.count).sum();
            let to_check = pins.iter().filter(|pin| pin.to_check).count();
            (map.times_grouped, images, to_check)
        };
        let choose = |calculation: &mut MatchGpx, change: fn(&mut MatchChoices)| {
            let mut choices = calculation.choices();
            change(&mut choices);
            calculation.set_choices(choices);
        };
        assert_eq!(grouped(&mut calculation), (0, 0, 0));
        read(&mut calculation, "a", 6, ImageZone::Minutes(0));
        read(&mut calculation, "b", 2, ImageZone::Missing);
        for _ in 0..3 {
            assert_eq!(grouped(&mut calculation), (1, 2, 1));
        }
        choose(&mut calculation, |choices| choices.write_altitude = false);
        assert_eq!(
            calculation.result().to_write().next().unwrap().altitude,
            None
        );
        assert_eq!(grouped(&mut calculation), (1, 2, 1));
        choose(&mut calculation, |choices| {
            choices.longest_gap = Duration::from_secs(600);
        });
        assert_eq!(grouped(&mut calculation), (1, 2, 1));
        // An image more.
        read(&mut calculation, "c", 12, ImageZone::Minutes(0));
        assert_eq!(grouped(&mut calculation), (2, 3, 1));
        // Only another colour.
        choose(&mut calculation, |choices| {
            choices.zone = ZoneChoice::Minutes(120);
        });
        assert_eq!(grouped(&mut calculation), (3, 3, 0));
        // Only another place.
        choose(&mut calculation, |choices| {
            choices.zone = ZoneChoice::Minutes(-120);
        });
        assert_eq!(grouped(&mut calculation), (4, 3, 0));
        // Two images fewer.
        choose(&mut calculation, |choices| choices.list = ImageList::Marked);
        assert_eq!(grouped(&mut calculation), (5, 1, 0));
        assert_eq!(grouped(&mut calculation), (5, 1, 0));
    }
}
