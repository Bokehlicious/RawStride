//! Finds where images were taken from the recorded tracks of GPX files (ADR 0028 §2.4 and §4.16).

use std::fmt;
use std::time::Duration;

use crate::gpx::{days_in_month, days_since_1970};
use crate::{GpxPoint, GpxTime, GpxTrack, LatLon};

/// No time zone is further from UTC than 14 hours.
const MAX_ZONE_MINUTES: i16 = 14 * 60;

/// An image's capture time as the camera wrote it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    /// The fraction after `second`, 0 when the image has none.
    pub nanos: u32,
    /// The image's own time zone, in minutes east of UTC.
    pub zone_minutes: Option<i16>,
}

/// What the user chooses for a whole run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchOptions {
    /// The time zone of images without one of their own, in minutes east of UTC.
    pub zone_minutes: i16,
    /// Seconds added to every camera time: a clock 37 seconds slow is +37 (L6-Q8).
    pub clock_error: i64,
    /// Two points further apart than this give no position between them.
    pub longest_gap: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchedPosition {
    pub position: LatLon,
    /// Metres.
    pub altitude: Option<f64>,
}

/// Why an image gets no position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoPosition {
    /// The image has no capture time, or one that does not exist.
    NoCaptureTime,
    /// The image's own time zone is more than 14 hours from UTC (L6-Q14).
    ImpossibleZone,
    /// The image lies between two points of a track that are too far apart in time.
    GapTooLong,
    /// The image lies before the first or after the last point of every track.
    OutsideTracks,
}

/// The chosen time zone is more than 14 hours from UTC, so nothing is matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImpossibleChosenZone;

impl fmt::Display for ImpossibleChosenZone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("The chosen time zone is more than 14 hours from UTC")
    }
}

impl std::error::Error for ImpossibleChosenZone {}

/// The tracks of one or more GPX files, prepared once so that images can be matched again quickly.
#[derive(Clone, Debug)]
pub struct TrackMatcher {
    /// Each track's points in time order, with one point for each time.
    tracks: Vec<Vec<GpxPoint>>,
}

impl TrackMatcher {
    /// The order of `tracks` decides between two that are equally near an image.
    pub fn new(tracks: &[GpxTrack]) -> Self {
        let tracks = tracks
            .iter()
            .map(|track| {
                let mut points = track.points.clone();
                // The sort is stable, so the first in the file is kept of those at the same time.
                points.sort_by_key(|point| point_nanos(point.time));
                points.dedup_by_key(|point| point_nanos(point.time));
                points
            })
            .collect();
        Self { tracks }
    }

    /// Gives one result for each image, in the images' order. `None` is an image without a
    /// capture time.
    pub fn match_images(
        &self,
        images: &[Option<CaptureTime>],
        options: &MatchOptions,
    ) -> Result<Vec<Result<MatchedPosition, NoPosition>>, ImpossibleChosenZone> {
        if !is_possible_zone(options.zone_minutes) {
            return Err(ImpossibleChosenZone);
        }
        Ok(images
            .iter()
            .map(|image| self.find(utc_nanos(image.as_ref(), options)?, options.longest_gap))
            .collect())
    }

    fn find(&self, image: i128, longest_gap: Duration) -> Result<MatchedPosition, NoPosition> {
        let mut nearest: Option<(i128, MatchedPosition)> = None;
        let mut reason = NoPosition::OutsideTracks;
        for points in &self.tracks {
            match find_in_track(points, image, longest_gap) {
                Ok((distance, found)) => {
                    if nearest.is_none_or(|(nearest, _)| distance < nearest) {
                        nearest = Some((distance, found));
                    }
                }
                Err(NoPosition::GapTooLong) => reason = NoPosition::GapTooLong,
                Err(_) => {}
            }
        }
        nearest.map(|(_, found)| found).ok_or(reason)
    }
}

/// The position with the time to the track's nearest point.
fn find_in_track(
    points: &[GpxPoint],
    image: i128,
    longest_gap: Duration,
) -> Result<(i128, MatchedPosition), NoPosition> {
    let index = points.partition_point(|point| point_nanos(point.time) < image);
    let after = points.get(index).ok_or(NoPosition::OutsideTracks)?;
    let to_after = point_nanos(after.time) - image;
    if to_after == 0 {
        let found = MatchedPosition {
            position: after.position,
            altitude: after.altitude.filter(|altitude| altitude.is_finite()),
        };
        return Ok((0, found));
    }
    let before = index
        .checked_sub(1)
        .and_then(|index| points.get(index))
        .ok_or(NoPosition::OutsideTracks)?;
    let from_before = image - point_nanos(before.time);
    let gap = from_before + to_after;
    if gap.unsigned_abs() > longest_gap.as_nanos() {
        return Err(NoPosition::GapTooLong);
    }

    let part = from_before as f64 / gap as f64;
    let found = MatchedPosition {
        position: LatLon {
            // Rounding can pass the pole by the last digit.
            lat: between(before.position.lat, after.position.lat, part).clamp(-90.0, 90.0),
            lon: longitude_between(before.position.lon, after.position.lon, part),
        },
        altitude: before
            .altitude
            .zip(after.altitude)
            .map(|(before, after)| between(before, after, part))
            .filter(|altitude| altitude.is_finite()),
    };
    Ok((from_before.min(to_after), found))
}

fn between(before: f64, after: f64, part: f64) -> f64 {
    before + (after - before) * part
}

/// Takes the short way round, also over the 180th meridian.
fn longitude_between(before: f64, after: f64, part: f64) -> f64 {
    let after = if after - before > 180.0 {
        after - 360.0
    } else if after - before < -180.0 {
        after + 360.0
    } else {
        after
    };
    let lon = between(before, after, part);
    if lon > 180.0 {
        lon - 360.0
    } else if lon < -180.0 {
        lon + 360.0
    } else {
        lon
    }
}

fn is_possible_zone(minutes: i16) -> bool {
    (-MAX_ZONE_MINUTES..=MAX_ZONE_MINUTES).contains(&minutes)
}

fn utc_nanos(image: Option<&CaptureTime>, options: &MatchOptions) -> Result<i128, NoPosition> {
    let image = image.ok_or(NoPosition::NoCaptureTime)?;
    let local = local_seconds(image).ok_or(NoPosition::NoCaptureTime)?;
    let zone = image.zone_minutes.unwrap_or(options.zone_minutes);
    if !is_possible_zone(zone) {
        return Err(NoPosition::ImpossibleZone);
    }
    // In 128 bits no clock error is too large to count: the image is just outside every track.
    let seconds = i128::from(local) - i128::from(zone) * 60 + i128::from(options.clock_error);
    Ok(nanos_since_1970(seconds, image.nanos))
}

/// Seconds since 1970-01-01 00:00:00 in the image's zone, or `None` for a time that does not exist.
fn local_seconds(time: &CaptureTime) -> Option<i64> {
    let (year, month, day) = (time.year.into(), time.month.into(), time.day.into());
    let exists = (1..=9999).contains(&year)
        && (1..=days_in_month(year, month)?).contains(&day)
        && time.hour <= 23
        && time.minute <= 59
        && time.second <= 59
        && time.nanos <= 999_999_999;
    exists.then(|| {
        days_since_1970(year, month, day) * 86_400
            + i64::from(time.hour) * 3_600
            + i64::from(time.minute) * 60
            + i64::from(time.second)
    })
}

fn point_nanos(time: GpxTime) -> i128 {
    nanos_since_1970(time.seconds.into(), time.nanos)
}

fn nanos_since_1970(seconds: i128, nanos: u32) -> i128 {
    seconds * 1_000_000_000 + i128::from(nanos)
}
