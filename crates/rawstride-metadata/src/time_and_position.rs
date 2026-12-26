//! An image's capture time with its fraction and time zone, and its position (ADR 0028 L7).
//!
//! [`ExifTool::read_times_and_positions`](crate::ExifTool::read_times_and_positions) gives them.
//! Values that are there but cannot be used are told apart from values that are missing, so that
//! nothing else is used in their place.

use crate::date::{IptcDate, Zone, exiftool_clock, parse_offset};
use crate::value::{Metadata, PositionOrigin, PositionSource, position_origin};

/// What one image holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeAndPosition {
    /// The capture time in use (ADR 0020 C2), `None` without a usable one.
    pub capture_time: Option<ImageTime>,
    pub position: ImagePosition,
}

/// A local capture time. The date and the time of day are valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    /// The fraction after `second`, 0 without a readable one. Digits after the ninth are dropped.
    pub nanosecond: u32,
    pub zone: ImageZone,
}

/// The time zone stored with a capture time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageZone {
    Missing,
    /// Minutes east of UTC, as stored: it can be more than any real zone (`+23:59`).
    Minutes(i16),
    /// There, but not to be understood.
    Unreadable,
}

/// The position in use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImagePosition {
    Missing,
    /// Signed decimal degrees.
    Found {
        latitude: f64,
        longitude: f64,
        origin: PositionOrigin,
    },
    /// There, but not to be used.
    Unusable,
}

impl ImageTime {
    /// `None` when `local` has no full date and time. Its own fraction and zone are not used.
    pub(crate) fn new(local: &IptcDate, nanosecond: u32, zone: ImageZone) -> Option<Self> {
        let time = local.time.as_ref()?;
        Some(Self {
            year: local.year,
            month: local.month?,
            day: local.day?,
            hour: time.hour,
            minute: time.minute,
            second: time.second.unwrap_or(0),
            nanosecond,
            zone,
        })
    }
}

impl ImageZone {
    /// Reads `Z` or `±hh:mm`. A text of only spaces, NULs and colons is a blank zone.
    pub(crate) fn parse(text: &str) -> Self {
        if is_blank_zone(text) {
            return Self::Missing;
        }
        let text = text.trim_matches([' ', '\0']);
        if text == "Z" {
            return Self::Minutes(0);
        }
        match parse_offset(text, true) {
            Some(Zone::Utc) => Self::Minutes(0),
            Some(Zone::Offset(minutes)) => Self::Minutes(minutes),
            None => Self::Unreadable,
        }
    }
}

impl ImagePosition {
    /// The position in use in `metadata`. `xmp_gps` says whether primary XMP has a GPS tag that is
    /// not blank, `other_coordinates` whether the camera's GPS or Location Created has one.
    pub(crate) fn from_metadata(
        metadata: &Metadata,
        xmp_gps: bool,
        other_coordinates: bool,
    ) -> Self {
        let found = match metadata.position() {
            None if !xmp_gps && !other_coordinates => return Self::Missing,
            // An unusable XMP position is never replaced by another one.
            Some(position) if xmp_gps && position.source != PositionSource::Xmp => None,
            position => position,
        };
        let degrees = |text: &str| text.parse::<f64>().ok().filter(|value| value.is_finite());
        found
            .and_then(|position| {
                Some(Self::Found {
                    latitude: degrees(&position.latitude)?,
                    longitude: degrees(&position.longitude)?,
                    origin: position_origin(metadata)?,
                })
            })
            .unwrap_or(Self::Unusable)
    }
}

/// XMP `exif:DateTimeOriginal`, read in parts so that a bad fraction or zone does not take the
/// time away (ADR 0028 L7-Q14).
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct XmpTimeParts {
    pub local: IptcDate,
    pub nanosecond: Option<u32>,
    pub zone: ImageZone,
}

impl XmpTimeParts {
    /// `None` when the date or the time to the second is not valid.
    pub(crate) fn parse(exiftool_text: &str) -> Option<Self> {
        let (local, rest) = exiftool_clock(exiftool_text.trim_matches([' ', '\0']))?;
        let (fraction, zone) = split_fraction(rest);
        Some(Self {
            local,
            nanosecond: fraction.and_then(nanoseconds),
            zone: ImageZone::parse(zone),
        })
    }
}

/// The digits of the fraction and the zone's text in what follows the seconds. With other
/// characters in the fraction it is ignored; they count as a zone when no other zone follows,
/// since they can be one (`.5CET`).
fn split_fraction(rest: &str) -> (Option<&str>, &str) {
    let Some(after) = rest.strip_prefix('.') else {
        return (None, rest);
    };
    let digits = after
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after.len());
    let (fraction, tail) = after.split_at(digits);
    if tail.is_empty() || tail.starts_with(['Z', '+', '-', ' ', '\0']) {
        return (Some(fraction), tail);
    }
    let zone = tail
        .find(['+', '-', ' ', '\0'])
        .and_then(|at| tail.get(at..))
        .filter(|zone| !is_blank_zone(zone))
        .unwrap_or(tail);
    (None, zone)
}

/// The digits after the decimal point as nanoseconds, `None` for anything else.
pub(crate) fn nanoseconds(fraction: &str) -> Option<u32> {
    let digits = fraction.trim_matches([' ', '\0']);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(
        digits
            .bytes()
            .chain(std::iter::repeat(b'0'))
            .take(9)
            .fold(0, |value, digit| value * 10 + u32::from(digit - b'0')),
    )
}

fn is_blank_zone(text: &str) -> bool {
    text.chars().all(|c| matches!(c, ' ' | ':' | '\0'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_are_minutes_missing_or_unreadable() {
        for (text, zone) in [
            ("Z", ImageZone::Minutes(0)),
            ("+00:00", ImageZone::Minutes(0)),
            ("+01:00", ImageZone::Minutes(60)),
            ("-05:30", ImageZone::Minutes(-330)),
            ("+23:59", ImageZone::Minutes(1439)),
            ("-23:59", ImageZone::Minutes(-1439)),
            (" +02:00\0", ImageZone::Minutes(120)),
            ("", ImageZone::Missing),
            ("   ", ImageZone::Missing),
            ("\0\0", ImageZone::Missing),
            ("   :  ", ImageZone::Missing),
            ("   :  \0", ImageZone::Missing),
            ("-00:00", ImageZone::Unreadable),
            ("+1:00", ImageZone::Unreadable),
            ("+0100", ImageZone::Unreadable),
            ("+24:00", ImageZone::Unreadable),
            ("+01:60", ImageZone::Unreadable),
            ("01:00", ImageZone::Unreadable),
            ("CET", ImageZone::Unreadable),
            ("z", ImageZone::Unreadable),
            ("\u{2212}01:00", ImageZone::Unreadable),
        ] {
            assert_eq!(ImageZone::parse(text), zone, "{text:?}");
        }
    }

    #[test]
    fn fractions_become_nanoseconds() {
        for (text, value) in [
            ("5", Some(500_000_000)),
            ("050", Some(50_000_000)),
            ("0", Some(0)),
            (" 25 \0", Some(250_000_000)),
            ("1234567899", Some(123_456_789)),
            ("", None),
            ("  ", None),
            ("2x", None),
            ("-5", None),
        ] {
            assert_eq!(nanoseconds(text), value, "{text:?}");
        }
    }

    #[test]
    fn xmp_time_fraction_and_zone_are_read_separately() {
        const HALF: Option<u32> = Some(500_000_000);
        for (rest, nanosecond, zone) in [
            ("", None, ImageZone::Missing),
            (".5", HALF, ImageZone::Missing),
            (".5Z", HALF, ImageZone::Minutes(0)),
            (".5+02:00", HALF, ImageZone::Minutes(120)),
            (".5 +02:00", HALF, ImageZone::Minutes(120)),
            ("-02:00", None, ImageZone::Minutes(-120)),
            (".5   :  ", HALF, ImageZone::Missing),
            (".5+2:00", HALF, ImageZone::Unreadable),
            ("-00:00", None, ImageZone::Unreadable),
            ("CET", None, ImageZone::Unreadable),
            (" +02:00 CEST", None, ImageZone::Unreadable),
            (",5+02:00", None, ImageZone::Unreadable),
            // An unreadable fraction.
            (".", None, ImageZone::Missing),
            (".+02:00", None, ImageZone::Minutes(120)),
            (".x+02:00", None, ImageZone::Minutes(120)),
            (".5x+02:00", None, ImageZone::Minutes(120)),
            (".5CET", None, ImageZone::Unreadable),
        ] {
            let text = format!("2026:10:27 15:28:37{rest}");
            let parts = XmpTimeParts::parse(&text).unwrap();
            assert_eq!(parts.local.exif_local().unwrap(), "2026:10:27 15:28:37");
            assert_eq!((parts.nanosecond, parts.zone), (nanosecond, zone), "{rest}");
        }
    }

    #[test]
    fn xmp_dates_and_times_must_be_valid() {
        for (text, local) in [
            (" 2026:10:27 15:28:37\0", Some("2026:10:27 15:28:37")),
            ("2026:10:27 15:28", Some("2026:10:27 15:28:00")),
            ("2026:10:27 15:28+1:00", Some("2026:10:27 15:28:00")),
            // ExifTool leaves the `T` in a value it does not know.
            (
                "2026:10:27T15:28:37 local time",
                Some("2026:10:27 15:28:37"),
            ),
            (
                "2026-10-27T15:28:37 local time",
                Some("2026:10:27 15:28:37"),
            ),
            ("", None),
            ("2026:10:27", None),
            ("2026:10:27 ", None),
            ("2026:10-27 15:28:37", None),
            ("2026:02:29 15:28:37", None),
            ("2026:10:27 24:28:37", None),
            ("2026:10:27 15:28:60", None),
            ("2026:10:27 15:28:3", None),
            ("2026:10:27 15:28:377", None),
            ("2026:10:27 15:283", None),
            ("2026:10:27 15:28.5", None),
            ("0000:00:00 00:00:00", None),
            ("2026:10:2å 15:28:37", None),
        ] {
            let parsed = XmpTimeParts::parse(text).and_then(|parts| parts.local.exif_local());
            assert_eq!(parsed.as_deref(), local, "{text:?}");
        }
    }
}
