//! Reads the recorded tracks of a GPX file (ADR 0028 §2.4 and §4.16).
//! A damaged file is refused whole, so that half a track is never used without anyone knowing.

use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use quick_xml::NsReader;
use quick_xml::XmlVersion;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::name::ResolveResult;

use crate::LatLon;

/// The largest GPX file that is read, in bytes (L6-Q10).
pub const MAX_GPX_FILE_SIZE: u64 = 100_000_000;

/// Real files have about ten levels. The library's namespace reader counts them in 16 bits.
const MAX_DEPTH: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub struct GpxFile {
    /// The tracks that have at least one usable point, in the file's order.
    pub tracks: Vec<GpxTrack>,
    /// Track points left out because their time or position could not be used.
    pub skipped: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GpxTrack {
    /// In the file's order, which is not always the order of time.
    pub points: Vec<GpxPoint>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpxPoint {
    pub time: GpxTime,
    pub position: LatLon,
    /// Metres.
    pub altitude: Option<f64>,
}

/// A time in UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GpxTime {
    /// Whole seconds since 1970-01-01 00:00:00, rounded down, so negative before it.
    pub seconds: i64,
    /// The fraction after `seconds`, 0 to 999,999,999. Finer digits are dropped.
    pub nanos: u32,
}

/// Why a GPX file is refused.
#[derive(Debug)]
pub enum GpxError {
    /// The file cannot be opened or read.
    Unreadable(io::Error),
    /// The file is over [`MAX_GPX_FILE_SIZE`].
    TooLarge,
    /// The file is not well-formed, ends too early, or is nested deeper than any GPX file.
    Damaged,
    /// Another XML file, another kind of file, or an empty one.
    NotGpx,
    /// The file has no recorded track.
    NoTrack,
    /// The file has a track, but no point in it can be used.
    NoUsablePoint { skipped: usize },
}

impl fmt::Display for GpxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(error) => write!(f, "The GPX file could not be read: {error}"),
            Self::TooLarge => write!(f, "The GPX file is over {MAX_GPX_FILE_SIZE} bytes"),
            Self::Damaged => f.write_str("The GPX file is damaged"),
            Self::NotGpx => f.write_str("The file is not a GPX file"),
            Self::NoTrack => f.write_str("The GPX file has no recorded track"),
            Self::NoUsablePoint { skipped } => {
                write!(
                    f,
                    "The GPX file has no usable track point ({skipped} skipped)"
                )
            }
        }
    }
}

impl std::error::Error for GpxError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable(error) => Some(error),
            _ => None,
        }
    }
}

/// Reads the recorded tracks of the GPX file at `path`. The file is opened for reading only.
pub fn read_gpx(path: &Path) -> Result<GpxFile, GpxError> {
    read_gpx_bytes(&load(path, MAX_GPX_FILE_SIZE)?)
}

pub(crate) fn load(path: &Path, limit: u64) -> Result<Vec<u8>, GpxError> {
    let file = File::open(path).map_err(GpxError::Unreadable)?;
    if file.metadata().map_err(GpxError::Unreadable)?.len() > limit {
        return Err(GpxError::TooLarge);
    }
    load_from(file, limit)
}

/// Stops one byte above `limit`: the file may have grown since its size was read.
pub(crate) fn load_from(source: impl Read, limit: u64) -> Result<Vec<u8>, GpxError> {
    let mut bytes = Vec::new();
    let read = source
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(GpxError::Unreadable)?;
    if u64::try_from(read).map_or(true, |read| read > limit) {
        return Err(GpxError::TooLarge);
    }
    Ok(bytes)
}

pub(crate) fn read_gpx_bytes(bytes: &[u8]) -> Result<GpxFile, GpxError> {
    let mut reading = Reading::default();
    match reading.read(bytes) {
        // Broken before its first element: it is a GPX file only if the element is there.
        Err(GpxError::Damaged) if !reading.root_found && !has_gpx_tag(bytes) => {
            return Err(GpxError::NotGpx);
        }
        result => result?,
    }
    if !reading.track_found {
        return Err(GpxError::NoTrack);
    }
    if reading.tracks.is_empty() {
        return Err(GpxError::NoUsablePoint {
            skipped: reading.skipped,
        });
    }
    Ok(GpxFile {
        tracks: reading.tracks,
        skipped: reading.skipped,
    })
}

fn has_gpx_tag(bytes: &[u8]) -> bool {
    bytes
        .windows(4)
        .any(|part| matches!(part, [b'<' | b':', b'g', b'p', b'x']))
}

/// What an open element is to the reading.
#[derive(Clone, Copy, PartialEq)]
enum Element {
    Gpx,
    Track,
    Segment,
    Point,
    Time,
    Elevation,
    Other,
}

/// The text of a point's `time` or `ele`, joined from its pieces.
#[derive(Default)]
struct Value {
    text: Vec<u8>,
    found: bool,
    unreadable: bool,
}

impl Value {
    fn reset(&mut self) {
        self.text.clear();
        self.found = false;
        self.unreadable = false;
    }

    fn start(&mut self) {
        // Given twice: neither of the two can be trusted.
        self.unreadable |= self.found;
        self.found = true;
    }

    fn get(&self) -> Option<&str> {
        if !self.found || self.unreadable {
            return None;
        }
        std::str::from_utf8(&self.text).ok().map(str::trim)
    }
}

#[derive(Default)]
struct Reading {
    root_found: bool,
    /// The namespace of the file's `gpx` element.
    namespace: Option<Vec<u8>>,
    open: Vec<Element>,
    track_found: bool,
    tracks: Vec<GpxTrack>,
    skipped: usize,
    /// The usable points so far of the open track.
    points: Vec<GpxPoint>,
    /// The open point.
    position: Option<LatLon>,
    time: Value,
    elevation: Value,
}

impl Reading {
    fn read(&mut self, bytes: &[u8]) -> Result<(), GpxError> {
        let mut reader = NsReader::from_reader(bytes);
        let config = reader.config_mut();
        config.expand_empty_elements = true;
        config.check_comments = true;

        let mut first = true;
        let mut doctype_found = false;
        loop {
            let (namespace, event) = reader
                .read_resolved_event()
                .map_err(|_| GpxError::Damaged)?;
            match event {
                Event::Start(tag) => self.start(bytes, &namespace, &tag)?,
                Event::End(_) => self.end(),
                Event::Text(text) => {
                    if self.open.is_empty() && !text.iter().copied().all(is_space) {
                        return Err(GpxError::Damaged);
                    }
                    self.text(&text);
                }
                Event::CData(text) => {
                    if self.open.is_empty() {
                        return Err(GpxError::Damaged);
                    }
                    self.text(&text);
                }
                Event::GeneralRef(reference) => self.reference(&reference)?,
                Event::Decl(declaration) => {
                    if !first || declaration.version().is_err() {
                        return Err(GpxError::Damaged);
                    }
                }
                // Its entities are never looked up, so nothing is opened or expanded.
                Event::DocType(_) => {
                    if self.root_found || doctype_found {
                        return Err(GpxError::Damaged);
                    }
                    doctype_found = true;
                }
                Event::Empty(_) | Event::Comment(_) | Event::PI(_) => {}
                Event::Eof => break,
            }
            first = false;
        }
        if !self.root_found || !self.open.is_empty() {
            return Err(GpxError::Damaged);
        }
        Ok(())
    }

    fn start(
        &mut self,
        bytes: &[u8],
        namespace: &ResolveResult<'_>,
        tag: &BytesStart<'_>,
    ) -> Result<(), GpxError> {
        let name = tag.local_name();
        let element = match self.open.last() {
            None => {
                if self.root_found || !is_name(tag.name().as_ref()) {
                    return Err(GpxError::Damaged);
                }
                if name.as_ref() != b"gpx" {
                    return Err(GpxError::NotGpx);
                }
                self.root_found = true;
                if bytes.iter().copied().any(is_forbidden) {
                    return Err(GpxError::Damaged);
                }
                self.namespace = match namespace {
                    ResolveResult::Bound(uri) => Some(uri.as_ref().to_vec()),
                    ResolveResult::Unbound => None,
                    ResolveResult::Unknown(_) => return Err(GpxError::Damaged),
                };
                Element::Gpx
            }
            Some(&parent) => {
                let own = match namespace {
                    ResolveResult::Bound(uri) => self.namespace.as_deref() == Some(uri.as_ref()),
                    ResolveResult::Unbound => self.namespace.is_none(),
                    ResolveResult::Unknown(_) => false,
                };
                match (parent, name.as_ref()) {
                    (Element::Gpx, b"trk") if own => Element::Track,
                    (Element::Track, b"trkseg") if own => Element::Segment,
                    (Element::Segment, b"trkpt") if own => Element::Point,
                    (Element::Point, b"time") if own => Element::Time,
                    (Element::Point, b"ele") if own => Element::Elevation,
                    _ => Element::Other,
                }
            }
        };
        if self.open.len() >= MAX_DEPTH || !is_well_formed(tag) {
            return Err(GpxError::Damaged);
        }
        // An element inside a value: the text around it is not one value.
        if let Some(value) = self.open_value() {
            value.unreadable = true;
        }
        match element {
            Element::Track => self.track_found = true,
            Element::Point => {
                self.position = position(tag);
                self.time.reset();
                self.elevation.reset();
            }
            Element::Time => self.time.start(),
            Element::Elevation => self.elevation.start(),
            Element::Gpx | Element::Segment | Element::Other => {}
        }
        self.open.push(element);
        Ok(())
    }

    fn end(&mut self) {
        match self.open.pop() {
            Some(Element::Point) => {
                let time = self.time.get().and_then(parse_time);
                match (time, self.position) {
                    (Some(time), Some(position)) => self.points.push(GpxPoint {
                        time,
                        position,
                        altitude: self.elevation.get().and_then(parse_number),
                    }),
                    _ => self.skipped += 1,
                }
            }
            Some(Element::Track) if !self.points.is_empty() => self.tracks.push(GpxTrack {
                points: std::mem::take(&mut self.points),
            }),
            _ => {}
        }
    }

    fn text(&mut self, text: &[u8]) {
        if let Some(value) = self.open_value() {
            value.text.extend_from_slice(text);
        }
    }

    fn reference(&mut self, reference: &BytesRef<'_>) -> Result<(), GpxError> {
        let character = reference.resolve_char_ref().ok().flatten();
        if let Some(value) = self.open_value() {
            match character {
                Some(character) => {
                    let mut buffer = [0; 4];
                    let encoded = character.encode_utf8(&mut buffer);
                    value.text.extend_from_slice(encoded.as_bytes());
                }
                None => value.unreadable = true,
            }
            return Ok(());
        }
        match self.open.last() {
            None => Err(GpxError::Damaged),
            // An unknown entity here can stand for whole points or tracks.
            Some(Element::Gpx | Element::Track | Element::Segment | Element::Point)
                if character.is_none()
                    && reference
                        .decode()
                        .ok()
                        .and_then(|name| resolve_predefined_entity(&name))
                        .is_none() =>
            {
                Err(GpxError::Damaged)
            }
            Some(_) => Ok(()),
        }
    }

    fn open_value(&mut self) -> Option<&mut Value> {
        match self.open.last() {
            Some(Element::Time) => Some(&mut self.time),
            Some(Element::Elevation) => Some(&mut self.elevation),
            _ => None,
        }
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

/// NUL and the other control characters that XML does not allow anywhere.
fn is_forbidden(byte: u8) -> bool {
    byte < b' ' && !is_space(byte)
}

/// Checks what the library does not check in a start tag.
fn is_well_formed(tag: &BytesStart<'_>) -> bool {
    if !is_name(tag.name().as_ref()) || tag.contains(&b'<') {
        return false;
    }
    let mut quote = None;
    let mut closed = false;
    for &byte in tag.attributes_raw() {
        // Two attributes without a space between them.
        if closed && !is_space(byte) {
            return false;
        }
        closed = quote == Some(byte);
        if closed {
            quote = None;
        } else if quote.is_none() && matches!(byte, b'"' | b'\'') {
            quote = Some(byte);
        }
    }
    tag.attributes()
        .all(|attribute| attribute.is_ok_and(|attribute| is_name(attribute.key.as_ref())))
}

/// Characters outside ASCII are not looked at, since the file may be in another encoding.
fn is_name(name: &[u8]) -> bool {
    let starts = |byte: u8| byte.is_ascii_alphabetic() || matches!(byte, b'_' | b':' | 0x80..);
    name.first().copied().is_some_and(starts)
        && name
            .iter()
            .all(|&byte| starts(byte) || byte.is_ascii_digit() || matches!(byte, b'-' | b'.'))
}

fn position(tag: &BytesStart<'_>) -> Option<LatLon> {
    let mut lat = None;
    let mut lon = None;
    for attribute in tag.attributes() {
        let attribute = attribute.ok()?;
        let target = match attribute.key.as_ref() {
            b"lat" => &mut lat,
            b"lon" => &mut lon,
            _ => continue,
        };
        let value = attribute.normalized_value(XmlVersion::Implicit1_0).ok()?;
        *target = parse_number(value.trim());
    }
    let (lat, lon) = (lat?, lon?);
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon))
        .then_some(LatLon { lat, lon })
}

fn parse_number(text: &str) -> Option<f64> {
    text.parse().ok().filter(|number: &f64| number.is_finite())
}

/// Reads `2026-05-01T12:30:45.5+02:00`. A time without a zone is UTC, as GPX says.
fn parse_time(text: &str) -> Option<GpxTime> {
    let (date, rest) = text.split_once('T')?;
    let (clock, offset) = if let Some(clock) = rest.strip_suffix('Z') {
        (clock, 0)
    } else if let Some((clock, offset)) = rest.split_once('+') {
        (clock, parse_offset(offset)?)
    } else if let Some((clock, offset)) = rest.split_once('-') {
        (clock, -parse_offset(offset)?)
    } else {
        (rest, 0)
    };

    let mut parts = date.split('-');
    let year = digits(parts.next()?, 4)?;
    let month = digits(parts.next()?, 2)?;
    let day = digits(parts.next()?, 2)?;
    if parts.next().is_some() || day < 1 || day > days_in_month(year, month)? {
        return None;
    }

    let mut parts = clock.split(':');
    let hour = digits(parts.next()?, 2)?;
    let minute = digits(parts.next()?, 2)?;
    let second = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let (second, nanos) = match second.split_once(['.', ',']) {
        Some((second, fraction)) => (second, parse_fraction(fraction)?),
        None => (second, 0),
    };
    let second = digits(second, 2)?;
    // 24:00:00 is the midnight that ends the day.
    let end_of_day = hour == 24 && minute == 0 && second == 0 && nanos == 0;
    if (hour > 23 && !end_of_day) || minute > 59 || second > 59 {
        return None;
    }

    let days = days_since_1970(year, month, day);
    Some(GpxTime {
        seconds: days * 86_400 + hour * 3_600 + minute * 60 + second - offset,
        nanos,
    })
}

/// `02:00`, `0200` or `02`, in seconds. No zone is more than 14 hours from UTC.
fn parse_offset(text: &str) -> Option<i64> {
    let (hours, minutes) = match text.split_once(':') {
        Some(parts) => parts,
        None if text.len() == 2 => (text, "00"),
        None => text.split_at_checked(2)?,
    };
    let (hours, minutes) = (digits(hours, 2)?, digits(minutes, 2)?);
    let seconds = hours * 3_600 + minutes * 60;
    (minutes <= 59 && seconds <= 14 * 3_600).then_some(seconds)
}

fn parse_fraction(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(
        text.bytes()
            .chain(std::iter::repeat(b'0'))
            .take(9)
            .fold(0, |nanos, byte| nanos * 10 + u32::from(byte - b'0')),
    )
}

/// Exactly `count` digits, without a sign.
fn digits(text: &str, count: usize) -> Option<i64> {
    if text.len() != count || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub(crate) fn days_in_month(year: i64, month: i64) -> Option<i64> {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 if is_leap_year(year) => Some(29),
        2 => Some(28),
        _ => None,
    }
}

/// Counts in years that start in March, so that a leap day is the last day of its year.
pub(crate) fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    let year = if month < 3 { year - 1 } else { year };
    let months = (month + 9) % 12;
    let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    let day_of_year = (153 * months + 2) / 5 + day - 1;
    // 719,468 days lie between 0000-03-01 and 1970-01-01.
    year * 365 + leap_days + day_of_year - 719_468
}
