//! What the Match GPX Track window calculates (ADR 0028 L7): which image gets which position, and
//! why the others get none. Nothing is drawn or written here.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::io;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rawstride_map::{
    CaptureTime, GpxTime, LatLon, MatchOptions, MatchedPosition, NoPosition, TrackMatcher,
};
use rawstride_metadata::edit::{Edit, PositionEdit};
use rawstride_metadata::{
    ImagePosition, ImageTime, ImageZone, TimeAndPosition, TimeAndPositionRead, supports_sidecar,
};

use crate::capture_shift::parse_zone;
use crate::computer_zone::{OffsetAt, ZoneAt, ZoneAtTime};
use crate::deletes::same_path_key;
use crate::match_gpx_files::{GpxFiles, ListedGpx, ReadGpx};
use crate::match_gpx_sidecars::{FolderLook, ListFolder};

/// The longest gap from the start (L6-Q3).
const LONGEST_GAP: Duration = Duration::from_secs(5 * 60);

/// The longest gaps that can be chosen, in minutes.
pub const LONGEST_GAP_MINUTES: RangeInclusive<u32> = 1..=1_440;

/// The largest altitude the write takes, in metres either way.
const MAX_ALTITUDE: f64 = 100_000.0;

/// An image as the shell gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GivenImage {
    /// The tab's path.
    pub path: PathBuf,
    pub absolute: PathBuf,
    pub status: ImageStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageStatus {
    Writable,
    /// On a disk that is not connected.
    NotConnected,
    /// Not on its disk any more.
    Missing,
    /// A file that Set Position for Marked skips.
    Skipped,
    /// Another RAW file has the same sidecar (L7-Q38).
    SharesSidecar,
    /// Whether another RAW file has the same sidecar is not known (L7-Q40).
    FolderUnreadable,
}

/// Which images are matched (L7-Q4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageList {
    Marked,
    Shown,
}

/// The zone of images without one of their own (L7-Q5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneChoice {
    /// The computer's, as on each image's own date.
    Computer,
    /// Minutes east of UTC. One that is impossible gives no position.
    Minutes(i16),
    /// The user has given one that cannot be understood: no position either.
    NotUnderstood,
}

impl ZoneChoice {
    /// What `text` in the zone's field means. The field is shown only for the `without_zone` images
    /// that have a capture time but no zone; while it is hidden its text changes nothing.
    pub fn from_field(text: &str, without_zone: usize) -> Self {
        if without_zone == 0 {
            return Self::Computer;
        }
        match parse_zone(text) {
            Ok(None) => Self::Computer,
            Ok(Some(minutes)) => Self::Minutes(minutes),
            Err(_) => Self::NotUnderstood,
        }
    }

    /// The offset that a file's times are shown with, in minutes east of UTC; `None` for UTC
    /// itself, when no zone is known. `computer` gives the computer's.
    pub fn offset_at(self, moment: GpxTime, computer: &OffsetAt) -> Option<i16> {
        match self {
            Self::Computer => computer(moment),
            Self::Minutes(minutes) => Some(minutes),
            Self::NotUnderstood => None,
        }
    }
}

/// The number typed for the longest gap, `None` when it is not one: egui's own reading takes "inf"
/// and "nan" for numbers too. Spaces between the digits are allowed.
pub fn typed_gap(text: &str) -> Option<f64> {
    let digits: String = text.split_whitespace().collect();
    let minutes: f64 = digits.parse().ok()?;
    minutes.is_finite().then_some(minutes)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchChoices {
    pub list: ImageList,
    pub zone: ZoneChoice,
    pub longest_gap: Duration,
    /// Images that have a position are left as they are (L7-Q7).
    pub keep_positions: bool,
    pub write_altitude: bool,
}

/// Why an image is not to be written. An image has the first that fits, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NotWritten {
    NotConnected,
    Missing,
    Skipped,
    SharesSidecar,
    FolderUnreadable,
    /// Its metadata, or its folder when that is looked in.
    NotReadYet,
    /// Its metadata could not be read.
    Unreadable,
    HasPosition,
    NoCaptureTime,
    ImpossibleZone,
    /// No usable GPX file, or its tracks are not prepared yet.
    NoTrack,
    GapTooLong,
    OutsideTracks,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageToWrite<'a> {
    /// The tab's path.
    pub path: &'a Path,
    pub absolute: &'a Path,
    pub position: LatLon,
    /// Metres.
    pub altitude: Option<f64>,
    /// The image has a position, one that cannot be used included.
    pub replaces: bool,
    /// The computer's zone is used in an hour that a clock change repeats or skips (L7-Q19).
    pub in_clock_change: bool,
    /// The capture time the window read, which the image must still have when it is written
    /// (L7-Q37).
    pub capture_time: ImageTime,
    /// The box: an image that has a position when it is written is left as it is (L7-Q7).
    pub keep_existing: bool,
}

impl ImageToWrite<'_> {
    /// The image's write: its absolute path and the edit. Degrees with six decimals, as Set
    /// Position for Marked writes them, and metres with one.
    pub fn write(&self) -> (PathBuf, Edit) {
        let edit = Edit::MatchedPosition {
            position: PositionEdit {
                latitude: decimal_text(self.position.lat, 6),
                longitude: decimal_text(self.position.lon, 6),
                altitude: self.altitude.map(|metres| decimal_text(metres, 1)),
            },
            capture_time: self.capture_time,
            keep_existing: self.keep_existing,
        };
        (self.absolute.to_path_buf(), edit)
    }
}

/// `value` with `decimals` decimals, without a minus sign when that rounds to zero.
fn decimal_text(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    match text.strip_prefix('-') {
        Some(zero) if zero.bytes().all(|digit| matches!(digit, b'0' | b'.')) => zero.to_owned(),
        _ => text,
    }
}

/// The numbers for the chosen list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchCounts {
    /// All images of the list: those to be written and those not.
    pub images: usize,
    pub to_write: usize,
    /// Those not to be written, by reason. A reason without images is not there.
    pub not_written: BTreeMap<NotWritten, usize>,
    /// Of those to be written, the ones that have a position now.
    pub replaced: usize,
    /// Of those to be written, the ones with the computer's zone in an hour that a clock change
    /// repeats or skips (L7-Q19).
    pub in_clock_change: usize,
    /// Images whose metadata has been read, also when that failed. None of them waits for its
    /// folder.
    pub read: usize,
    /// Of the images read, the ones with a capture time but no zone of their own.
    pub without_zone: usize,
}

impl MatchCounts {
    /// No image of the list waits for its metadata or its folder.
    pub fn all_read(&self) -> bool {
        !self.not_written.contains_key(&NotWritten::NotReadYet)
    }
}

/// The result for the choices, files and images as they are now.
#[derive(Clone, Copy)]
pub struct MatchResult<'a> {
    pub choices: MatchChoices,
    /// GPX files are being read or their tracks prepared: nothing is to be written yet.
    pub calculating: bool,
    /// No GPX file is there, or every one is refused.
    pub without_tracks: bool,
    pub counts: &'a MatchCounts,
    /// The GPX files as they were for this result.
    pub files: &'a [ListedGpx],
    list: &'a [usize],
    images: &'a [Image],
}

impl fmt::Debug for MatchResult<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MatchResult")
            .field("choices", &self.choices)
            .field("calculating", &self.calculating)
            .field("without_tracks", &self.without_tracks)
            .field("counts", &self.counts)
            .finish_non_exhaustive()
    }
}

impl<'a> MatchResult<'a> {
    /// In the list's order.
    pub fn to_write(&self) -> impl Iterator<Item = ImageToWrite<'a>> + use<'a> {
        let images = self.images;
        let keep_existing = self.choices.keep_positions;
        let listed = self.list.iter().filter_map(|&index| images.get(index));
        listed.filter_map(move |image| {
            let found = image.outcome.ok()?;
            Some(ImageToWrite {
                path: &image.path,
                absolute: &image.absolute,
                position: found.position,
                altitude: found.altitude,
                replaces: image.has_position(),
                in_clock_change: found.in_clock_change,
                capture_time: found.capture_time,
                keep_existing,
            })
        })
    }
}

struct Image {
    path: PathBuf,
    absolute: Arc<Path>,
    status: ImageStatus,
    /// Its folder is still to be looked in for a file that shares its sidecar.
    folder_waits: bool,
    answer: Option<Answer>,
    outcome: Result<Found, NotWritten>,
}

enum Answer {
    Unreadable,
    Read {
        held: TimeAndPosition,
        /// Asked for once, and only for a capture time without a zone.
        computer_zone: Option<ZoneAtTime>,
    },
}

#[derive(Clone, Copy)]
struct Found {
    position: LatLon,
    altitude: Option<f64>,
    in_clock_change: bool,
    /// As the image has it, with its own zone or none.
    capture_time: ImageTime,
}

impl Image {
    /// One that is there but cannot be used counts too.
    fn has_position(&self) -> bool {
        matches!(&self.answer, Some(Answer::Read { held, .. })
            if !matches!(held.position, ImagePosition::Missing))
    }

    fn is_without_zone(&self) -> bool {
        matches!(&self.answer, Some(Answer::Read { held, .. })
            if held.capture_time.is_some_and(|time| time.zone == ImageZone::Missing))
    }

    /// The time to match, always with a zone, then the image's own time as it was read, and
    /// whether a clock change makes the zone uncertain.
    fn time_to_match(
        &self,
        choices: &MatchChoices,
        read_ended: bool,
    ) -> Result<(CaptureTime, ImageTime, bool), NotWritten> {
        match self.status {
            ImageStatus::Writable => {}
            ImageStatus::NotConnected => return Err(NotWritten::NotConnected),
            ImageStatus::Missing => return Err(NotWritten::Missing),
            ImageStatus::Skipped => return Err(NotWritten::Skipped),
            ImageStatus::SharesSidecar => return Err(NotWritten::SharesSidecar),
            ImageStatus::FolderUnreadable => return Err(NotWritten::FolderUnreadable),
        }
        if self.folder_waits {
            return Err(NotWritten::NotReadYet);
        }
        let (held, computer_zone) = match &self.answer {
            Some(Answer::Read {
                held,
                computer_zone,
            }) => (held, computer_zone),
            None if !read_ended => return Err(NotWritten::NotReadYet),
            None | Some(Answer::Unreadable) => return Err(NotWritten::Unreadable),
        };
        if choices.keep_positions && self.has_position() {
            return Err(NotWritten::HasPosition);
        }
        let own_time = held.capture_time.ok_or(NotWritten::NoCaptureTime)?;
        let time = own_time;
        let (zone, in_clock_change) = match (time.zone, choices.zone) {
            (ImageZone::Minutes(own), _) => (own, false),
            (ImageZone::Missing, ZoneChoice::Minutes(chosen)) => (chosen, false),
            (ImageZone::Missing, ZoneChoice::Computer) => computer_zone
                .map(|zone| (zone.minutes, zone.in_clock_change))
                .ok_or(NotWritten::ImpossibleZone)?,
            (ImageZone::Unreadable, _) | (ImageZone::Missing, ZoneChoice::NotUnderstood) => {
                return Err(NotWritten::ImpossibleZone);
            }
        };
        let time = CaptureTime {
            year: time.year.into(),
            month: time.month.into(),
            day: time.day.into(),
            hour: time.hour.into(),
            minute: time.minute.into(),
            second: time.second.into(),
            nanos: time.nanosecond,
            zone_minutes: Some(zone),
        };
        Ok((time, own_time, in_clock_change))
    }
}

/// What the images' outcomes rest on besides the images themselves.
#[derive(Clone, PartialEq)]
struct Basis {
    choices: MatchChoices,
    read_ended: bool,
    /// The files whose tracks are used, `None` without tracks.
    files: Option<Vec<u64>>,
}

/// The window's state, from when it opens until it closes.
pub struct MatchGpx {
    files: GpxFiles,
    choices: MatchChoices,
    /// Each image once, also when it is in both lists.
    images: Vec<Image>,
    /// By the absolute path that is sent to be read.
    by_path: HashMap<Arc<Path>, usize>,
    /// The looking in the images' folders, when it was asked for.
    folders: Option<FolderLook>,
    marked: Vec<usize>,
    shown: Vec<usize>,
    zone_at: ZoneAt,
    read_ended: bool,
    /// What the outcomes of the chosen list were made with.
    basis: Option<Basis>,
    /// Images answered since the outcomes were made.
    answered: Vec<usize>,
    counts: MatchCounts,
}

impl fmt::Debug for MatchGpx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MatchGpx")
            .field("choices", &self.choices)
            .field("counts", &self.counts)
            .finish_non_exhaustive()
    }
}

impl MatchGpx {
    /// `wake` is called from other threads when there is something new to take in. `read` reads
    /// one GPX file, on a thread of its own.
    pub fn start(
        marked: Vec<GivenImage>,
        shown: Vec<GivenImage>,
        zone_at: ZoneAt,
        wake: Arc<dyn Fn() + Send + Sync>,
        read: ReadGpx,
    ) -> io::Result<Self> {
        let files = GpxFiles::start(read, wake)?;
        let (mut images, mut by_key) = (Vec::new(), HashMap::new());
        let marked = add_list(marked, &mut images, &mut by_key);
        let shown = add_list(shown, &mut images, &mut by_key);
        let numbered = images.iter().enumerate();
        let by_path = numbered.map(|(index, image)| (image.absolute.clone(), index));
        let by_path = by_path.collect();
        Ok(Self {
            files,
            choices: MatchChoices {
                list: if marked.is_empty() {
                    ImageList::Shown
                } else {
                    ImageList::Marked
                },
                zone: ZoneChoice::Computer,
                longest_gap: LONGEST_GAP,
                keep_positions: true,
                write_altitude: true,
            },
            images,
            by_path,
            folders: None,
            marked,
            shown,
            zone_at,
            read_ended: false,
            basis: None,
            answered: Vec::new(),
            counts: MatchCounts::default(),
        })
    }

    /// Looks on the disk for the RAW files that share a sidecar with an image that can be written,
    /// for a tab that need not hold all files of its folders (L7-Q40). Asked for once, right after
    /// the start. Until its folder is done an image counts as not read yet. `wake` is called from
    /// another thread at every answer.
    pub fn look_in_folders(&mut self, list: ListFolder, wake: Arc<dyn Fn() + Send + Sync>) {
        for image in &mut self.images {
            image.folder_waits =
                image.status == ImageStatus::Writable && supports_sidecar(&image.absolute);
        }
        let numbered = self.images.iter().enumerate();
        let mut waiting = numbered
            .filter(|(_, image)| image.folder_waits)
            .map(|(index, image)| (index, &*image.absolute))
            .peekable();
        if waiting.peek().is_some() {
            self.folders = Some(FolderLook::start(waiting, list, wake));
        }
    }

    /// The number of images in `list`, each counted once.
    pub fn list_len(&self, list: ImageList) -> usize {
        self.list(list).len()
    }

    /// The absolute paths of both lists whose metadata is needed, the marked first.
    pub fn images_to_read(&self) -> impl Iterator<Item = &Path> {
        let writable = |image: &&Image| image.status == ImageStatus::Writable;
        self.images
            .iter()
            .filter(writable)
            .map(|image| &*image.absolute)
    }

    /// Takes in a part of the metadata read, and what has been found in the images' folders; called
    /// before each frame is drawn, also without a part. Images not asked for are left out.
    pub fn add_read(&mut self, results: Vec<TimeAndPositionRead>) {
        // Here and not in `result`: the images stay the same while a frame is drawn.
        self.take_folders();
        for (path, result) in results {
            let Some(&index) = self.by_path.get(path.as_path()) else {
                continue;
            };
            let Some(image) = self.images.get_mut(index) else {
                continue;
            };
            if image.status != ImageStatus::Writable {
                continue;
            }
            image.answer = Some(match result {
                Err(_) => Answer::Unreadable,
                Ok(held) => Answer::Read {
                    held,
                    computer_zone: held
                        .capture_time
                        .filter(|time: &ImageTime| time.zone == ImageZone::Missing)
                        .and_then(|time| (self.zone_at)(&time)),
                },
            });
            self.answered.push(index);
        }
    }

    fn take_folders(&mut self) {
        let Some(look) = &mut self.folders else {
            return;
        };
        for (indexes, found) in look.take() {
            for index in indexes {
                let Some(image) = self.images.get_mut(index) else {
                    continue;
                };
                image.folder_waits = false;
                let left_out = match &found {
                    None => Some(ImageStatus::FolderUnreadable),
                    Some(shared) if shared.has(&image.absolute) => Some(ImageStatus::SharesSidecar),
                    Some(_) => None,
                };
                if let Some(status) = left_out {
                    image.status = status;
                    // As for the others that are not read: it counts as neither read nor waiting.
                    image.answer = None;
                }
                self.answered.push(index);
            }
        }
    }

    /// No more parts come: the read is done, was stopped, or could not start. Images without an
    /// answer could not be read.
    pub fn end_read(&mut self) {
        self.read_ended = true;
    }

    /// Starts reading a GPX file. False when it is there already.
    pub fn add_file(&mut self, path: PathBuf) -> bool {
        self.files.add(path)
    }

    /// False when the file is not there.
    pub fn remove_file(&mut self, path: &Path) -> bool {
        self.files.remove(path)
    }

    /// The GPX files in the order they were added, as far as they are read.
    pub fn files(&mut self) -> &[ListedGpx] {
        self.files.poll();
        self.files.listed()
    }

    pub fn choices(&self) -> MatchChoices {
        self.choices
    }

    pub fn set_choices(&mut self, choices: MatchChoices) {
        self.choices = choices;
    }

    /// The result as it is now. Only what has changed since the last call is calculated.
    pub fn result(&mut self) -> MatchResult<'_> {
        self.files.poll();
        self.refresh();
        MatchResult {
            choices: self.choices,
            calculating: self.files.calculating(),
            without_tracks: self.files.without_tracks(),
            counts: &self.counts,
            files: self.files.listed(),
            list: self.list(self.choices.list),
            images: &self.images,
        }
    }

    fn list(&self, list: ImageList) -> &[usize] {
        match list {
            ImageList::Marked => &self.marked,
            ImageList::Shown => &self.shown,
        }
    }

    fn refresh(&mut self) {
        let ready = self.files.matcher();
        let basis = Basis {
            choices: self.choices,
            read_ended: self.read_ended,
            files: ready.map(|(files, _)| files.to_vec()),
        };
        let answered = std::mem::take(&mut self.answered);
        let list = match self.choices.list {
            ImageList::Marked => &self.marked,
            ImageList::Shown => &self.shown,
        };
        let changed = if self.basis.as_ref() != Some(&basis) {
            list
        } else if answered.is_empty() {
            return;
        } else {
            &answered
        };
        match_images(
            &mut self.images,
            changed,
            &basis,
            ready.map(|(_, matcher)| matcher),
        );
        self.basis = Some(basis);
        self.counts = count(&self.images, list);
    }
}

/// Adds the images not there yet, and gives the list's images, each once. Two spellings of a path
/// are one image, as for the run that writes them; it has the first one.
fn add_list(
    given: Vec<GivenImage>,
    images: &mut Vec<Image>,
    by_key: &mut HashMap<Vec<String>, usize>,
) -> Vec<usize> {
    let mut list = Vec::with_capacity(given.len());
    let mut listed = HashSet::with_capacity(given.len());
    for GivenImage {
        path,
        absolute,
        status,
    } in given
    {
        let index = *by_key.entry(same_path_key(&absolute)).or_insert_with(|| {
            images.push(Image {
                path,
                absolute: absolute.into(),
                status,
                folder_waits: false,
                answer: None,
                outcome: Err(NotWritten::NotReadYet),
            });
            images.len() - 1
        });
        // Given twice with different answers: it is written only if both say that it can be.
        if let Some(image) = images.get_mut(index)
            && image.status == ImageStatus::Writable
        {
            image.status = status;
        }
        if listed.insert(index) {
            list.push(index);
        }
    }
    list
}

/// Gives each of the images `changed` its outcome. Without a matcher none is to be written.
fn match_images(
    images: &mut [Image],
    changed: &[usize],
    basis: &Basis,
    matcher: Option<&TrackMatcher>,
) {
    let mut times = Vec::with_capacity(changed.len());
    let mut matched = Vec::with_capacity(changed.len());
    for &index in changed {
        let Some(image) = images.get_mut(index) else {
            continue;
        };
        match image.time_to_match(&basis.choices, basis.read_ended) {
            Ok((time, own_time, in_clock_change)) => {
                image.outcome = Err(NotWritten::NoTrack);
                times.push(Some(time));
                matched.push((index, own_time, in_clock_change));
            }
            Err(reason) => image.outcome = Err(reason),
        }
    }

    let options = MatchOptions {
        // Never used, since every time above has a zone; the matcher asks for a possible one.
        zone_minutes: 0,
        clock_error: 0,
        longest_gap: basis.choices.longest_gap,
    };
    // Also without tracks the matcher tells which times and zones are impossible.
    let no_tracks = TrackMatcher::new(&[]);
    let results = matcher
        .unwrap_or(&no_tracks)
        .match_images(&times, &options)
        .unwrap_or_default();
    for ((index, capture_time, in_clock_change), result) in matched.into_iter().zip(results) {
        let Some(image) = images.get_mut(index) else {
            continue;
        };
        image.outcome = match result {
            Ok(MatchedPosition { position, altitude }) => Ok(Found {
                position,
                altitude: altitude.filter(|altitude| {
                    basis.choices.write_altitude && altitude.abs() <= MAX_ALTITUDE
                }),
                in_clock_change,
                capture_time,
            }),
            Err(NoPosition::NoCaptureTime) => Err(NotWritten::NoCaptureTime),
            Err(NoPosition::ImpossibleZone) => Err(NotWritten::ImpossibleZone),
            Err(_) if matcher.is_none() => Err(NotWritten::NoTrack),
            Err(NoPosition::GapTooLong) => Err(NotWritten::GapTooLong),
            Err(NoPosition::OutsideTracks) => Err(NotWritten::OutsideTracks),
        };
    }
}

fn count(images: &[Image], list: &[usize]) -> MatchCounts {
    let mut counts = MatchCounts::default();
    for image in list.iter().filter_map(|&index| images.get(index)) {
        counts.images += 1;
        if !image.folder_waits {
            counts.read += usize::from(image.answer.is_some());
            counts.without_zone += usize::from(image.is_without_zone());
        }
        match image.outcome {
            Ok(found) => {
                counts.to_write += 1;
                counts.replaced += usize::from(image.has_position());
                counts.in_clock_change += usize::from(found.in_clock_change);
            }
            Err(reason) => *counts.not_written.entry(reason).or_default() += 1,
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use std::io::{BufWriter, Write};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    use std::sync::mpsc;
    use std::time::Instant;

    use rawstride_map::{GpxError, GpxFile, MAX_GPX_FILE_SIZE, read_gpx};
    use rawstride_metadata::PositionOrigin;

    use super::*;
    use crate::match_gpx_files::GpxState;
    use crate::match_gpx_files::tests::{DEADLINE, Threads, gpx, point, threads};

    /// 2026-07-15 00:00:00 UTC, in seconds since 1970.
    const DAY: i64 = 1_784_073_600;

    /// A time of the day, in seconds after `DAY` when the zone is UTC.
    fn clock(hour: u8, minute: u8, zone: ImageZone) -> ImageTime {
        ImageTime {
            year: 2026,
            month: 7,
            day: 15,
            hour,
            minute,
            second: 0,
            nanosecond: 0,
            zone,
        }
    }

    fn holds(capture_time: Option<ImageTime>, position: ImagePosition) -> TimeAndPosition {
        TimeAndPosition {
            capture_time,
            position,
        }
    }

    fn at(hour: u8, minute: u8, zone: ImageZone) -> TimeAndPosition {
        holds(Some(clock(hour, minute, zone)), ImagePosition::Missing)
    }

    const UTC: ImageZone = ImageZone::Minutes(0);
    const CAMERA: ImagePosition = ImagePosition::Found {
        latitude: 1.0,
        longitude: 2.0,
        origin: PositionOrigin::Camera,
    };

    fn absolute(name: &str) -> PathBuf {
        Path::new("/disk").join(name)
    }

    fn given(name: &str, status: ImageStatus) -> GivenImage {
        GivenImage {
            path: name.into(),
            absolute: absolute(name),
            status,
        }
    }

    fn writable(names: &[&str]) -> Vec<GivenImage> {
        let given = |name: &&str| given(name, ImageStatus::Writable);
        names.iter().map(given).collect()
    }

    /// Summer time (+02:00) from April to October, otherwise +01:00; the hour 02 of the 15th is
    /// in a clock change. The year 1999 has no zone.
    fn test_zone(time: &ImageTime) -> Option<ZoneAtTime> {
        (time.year != 1999).then_some(ZoneAtTime {
            minutes: if (4..=10).contains(&time.month) {
                120
            } else {
                60
            },
            in_clock_change: time.day == 15 && time.hour == 2,
        })
    }

    struct Window {
        state: MatchGpx,
        threads: Threads,
    }

    impl Window {
        fn new(marked: Vec<GivenImage>, shown: Vec<GivenImage>) -> Self {
            Self::with_zone(marked, shown, Box::new(test_zone))
        }

        fn with_zone(marked: Vec<GivenImage>, shown: Vec<GivenImage>, zone: ZoneAt) -> Self {
            let (read, wake, threads) = threads();
            let state = MatchGpx::start(marked, shown, zone, wake, read).unwrap();
            Self { state, threads }
        }

        /// A window with these images, all read, and the box ticked.
        fn holding(images: &[(&str, TimeAndPosition)]) -> Self {
            let names: Vec<_> = images.iter().map(|(name, _)| *name).collect();
            let mut window = Self::new(Vec::new(), writable(&names));
            for (name, held) in images {
                window.read(name, Ok(*held));
            }
            window
        }

        fn read(&mut self, name: &str, result: Result<TimeAndPosition, String>) {
            self.state.add_read(vec![(absolute(name), result)]);
        }

        fn choose(&mut self, change: impl FnOnce(&mut MatchChoices)) {
            let mut choices = self.state.choices();
            change(&mut choices);
            self.state.set_choices(choices);
        }

        /// Adds a file and waits until its tracks are used.
        fn use_file(&mut self, name: &str, file: GpxFile) {
            assert!(self.state.add_file(name.into()));
            self.threads.next_read().answer(Ok(file));
            self.wait_for_tracks();
        }

        fn wait_for_tracks(&mut self) {
            loop {
                // One result for both: the next call can take in the tracks.
                let result = self.state.result();
                if !result.calculating {
                    return;
                }
                assert_eq!(result.counts.to_write, 0, "{result:?}");
                assert_eq!(result.to_write().count(), 0);
                let what = format!("the tracks, with these files: {:?}", self.state.files());
                self.threads.wait(&what);
            }
        }

        fn assert_nothing_to_write(&mut self) {
            let result = self.state.result();
            assert_eq!(result.counts.to_write, 0, "{result:?}");
            assert_eq!(result.to_write().count(), 0);
        }

        /// The tab's paths of the images to be written, with their latitudes.
        fn written(&mut self) -> Vec<(String, f64)> {
            let result = self.state.result();
            let written: Vec<_> = result
                .to_write()
                .map(|image| {
                    let name = image.path.to_str().unwrap().to_owned();
                    assert_eq!(image.absolute, absolute(&name));
                    (name, image.position.lat)
                })
                .collect();
            assert_eq!(written.len(), result.counts.to_write);
            written
        }

        fn not_written(&mut self) -> Vec<(NotWritten, usize)> {
            let result = self.state.result();
            let counts = result.counts;
            let none: usize = counts.not_written.values().sum();
            assert_eq!(none + counts.to_write, counts.images, "{result:?}");
            counts.not_written.clone().into_iter().collect()
        }
    }

    /// A point each minute all of `DAY`, whose latitude is the hour of the day in UTC.
    fn all_day() -> GpxFile {
        gpx((0..=24 * 60)
            .map(|minute| point(DAY + minute * 60, minute as f64 / 60.0, Some(10.0)))
            .collect())
    }

    #[test]
    fn every_image_is_in_exactly_one_group() {
        use NotWritten::*;
        let names = [
            "offline", "missing", "skipped", "waiting", "broken", "placed", "timeless", "zone",
            "gap", "outside", "good",
        ];
        let mut images = writable(&names);
        images[0].status = ImageStatus::NotConnected;
        images[1].status = ImageStatus::Missing;
        images[2].status = ImageStatus::Skipped;
        let mut window = Window::new(Vec::new(), images);
        window.read("broken", Err("damaged".into()));
        window.read("placed", Ok(holds(Some(clock(12, 0, UTC)), CAMERA)));
        window.read("timeless", Ok(holds(None, ImagePosition::Missing)));
        window.read("zone", Ok(at(12, 0, ImageZone::Unreadable)));
        window.read("gap", Ok(at(13, 0, UTC)));
        window.read("outside", Ok(at(20, 0, UTC)));
        window.read("good", Ok(at(12, 0, UTC)));

        let before = [
            (NotConnected, 1),
            (Missing, 1),
            (Skipped, 1),
            (NotReadYet, 1),
            (Unreadable, 1),
            (HasPosition, 1),
            (NoCaptureTime, 1),
            (ImpossibleZone, 1),
        ];
        let mut without_track = before.to_vec();
        without_track.push((NoTrack, 3));
        assert!(!window.state.result().calculating);
        assert_eq!(window.not_written(), without_track);

        let noon = DAY + 12 * 3600;
        window.use_file(
            "a.gpx",
            gpx(vec![
                point(noon, 59.0, None),
                point(noon + 60, 60.0, None),
                point(noon + 7200, 61.0, None),
            ]),
        );
        let mut with_track = before.to_vec();
        with_track.extend([(GapTooLong, 1), (OutsideTracks, 1)]);
        assert_eq!(window.not_written(), with_track);
        assert_eq!(window.written(), [("good".to_owned(), 59.0)]);
        let counts = window.state.result().counts.clone();
        assert_eq!((counts.images, counts.to_write, counts.read), (11, 1, 7));
    }

    #[test]
    fn an_image_that_fits_several_groups_is_in_the_first() {
        use NotWritten::*;
        // The image fits every later group too: from the top, one reason at a time is taken away.
        let bad_zone = Some(clock(12, 0, ImageZone::Unreadable));
        for (status, expected) in [
            (ImageStatus::NotConnected, NotConnected),
            (ImageStatus::Missing, Missing),
            (ImageStatus::Skipped, Skipped),
            (ImageStatus::Writable, NotReadYet),
        ] {
            let mut window = Window::new(Vec::new(), vec![given("a", status)]);
            assert_eq!(window.not_written(), [(expected, 1)]);
            window.state.end_read();
            let ended = if expected == NotReadYet {
                Unreadable
            } else {
                expected
            };
            assert_eq!(window.not_written(), [(ended, 1)]);
        }
        for (held, expected) in [
            (holds(None, CAMERA), HasPosition),
            (holds(bad_zone, CAMERA), HasPosition),
            (holds(None, ImagePosition::Missing), NoCaptureTime),
            (holds(bad_zone, ImagePosition::Missing), ImpossibleZone),
            (at(12, 0, ImageZone::Minutes(841)), ImpossibleZone),
            (at(12, 0, UTC), NoTrack),
        ] {
            assert_eq!(
                Window::holding(&[("a", held)]).not_written(),
                [(expected, 1)]
            );
        }
        // A day that does not exist comes before its impossible zone.
        let mut time = clock(12, 0, ImageZone::Minutes(841));
        time.day = 32;
        let held = holds(Some(time), ImagePosition::Missing);
        assert_eq!(
            Window::holding(&[("a", held)]).not_written(),
            [(NoCaptureTime, 1)]
        );
    }

    #[test]
    fn the_box_leaves_images_with_a_position_and_unticked_counts_the_replaced() {
        let time = Some(clock(12, 0, UTC));
        let mut window = Window::holding(&[
            ("camera", holds(time, CAMERA)),
            ("unusable", holds(time, ImagePosition::Unusable)),
            ("none", holds(time, ImagePosition::Missing)),
            ("camera, late", holds(None, CAMERA)),
        ]);
        window.read("broken", Err("damaged".into()));
        window.use_file("a.gpx", all_day());
        assert!(window.state.choices().keep_positions);
        assert_eq!(window.written(), [("none".to_owned(), 12.0)]);
        assert_eq!(window.not_written(), [(NotWritten::HasPosition, 3)]);
        assert_eq!(window.state.result().counts.replaced, 0);

        window.choose(|choices| choices.keep_positions = false);
        let result = window.state.result();
        let replaces: Vec<_> = result.to_write().map(|image| image.replaces).collect();
        assert_eq!(replaces, [true, true, false]);
        assert_eq!(result.counts.replaced, 2);
        assert_eq!(window.not_written(), [(NotWritten::NoCaptureTime, 1)]);

        window.choose(|choices| choices.keep_positions = true);
        assert_eq!(window.written(), [("none".to_owned(), 12.0)]);
    }

    #[test]
    fn an_unreadable_image_is_never_written_whatever_the_box_says() {
        let mut window = Window::new(Vec::new(), writable(&["a"]));
        window.read("a", Err("damaged".into()));
        window.use_file("a.gpx", all_day());
        for keep in [true, false] {
            window.choose(|choices| choices.keep_positions = keep);
            window.assert_nothing_to_write();
            assert_eq!(window.not_written(), [(NotWritten::Unreadable, 1)]);
        }
    }

    #[test]
    fn the_marked_images_come_first_and_the_lists_can_be_switched() {
        let mut window = Window::new(writable(&["b"]), writable(&["a", "b", "c"]));
        for (name, hour) in [("a", 1), ("b", 2), ("c", 3)] {
            window.read(name, Ok(at(hour, 0, UTC)));
        }
        window.use_file("a.gpx", all_day());
        assert_eq!(window.state.choices().list, ImageList::Marked);
        assert_eq!(window.written(), [("b".to_owned(), 2.0)]);
        window.choose(|choices| choices.list = ImageList::Shown);
        let all = [("a", 1.0), ("b", 2.0), ("c", 3.0)].map(|(name, lat)| (name.to_owned(), lat));
        assert_eq!(window.written(), all);
        assert_eq!(window.state.result().choices.list, ImageList::Shown);

        // A choice made while the other list is shown holds for both.
        window.choose(|choices| choices.longest_gap = Duration::ZERO);
        window.choose(|choices| choices.list = ImageList::Marked);
        assert_eq!(window.written(), [("b".to_owned(), 2.0)]);

        let none_marked = Window::new(Vec::new(), writable(&["a"]));
        assert_eq!(none_marked.state.choices().list, ImageList::Shown);
        assert_eq!(none_marked.state.list_len(ImageList::Marked), 0);
    }

    #[test]
    fn an_image_given_twice_counts_once_and_only_written_if_both_allow_it() {
        let mut shown = writable(&["a", "a", "b"]);
        shown.push(given("b", ImageStatus::Skipped));
        let mut window = Window::new(writable(&["b"]), shown);
        assert_eq!(window.state.list_len(ImageList::Shown), 2);
        let to_read: Vec<_> = window.state.images_to_read().collect();
        assert_eq!(to_read, [absolute("a")]);
        window.read("a", Ok(at(12, 0, UTC)));
        window.read("b", Ok(at(12, 0, UTC)));
        window.use_file("a.gpx", all_day());
        assert_eq!(window.not_written(), [(NotWritten::Skipped, 1)]);
        window.choose(|choices| choices.list = ImageList::Shown);
        assert_eq!(window.written(), [("a".to_owned(), 12.0)]);
        assert_eq!(window.state.result().counts.images, 2);
    }

    // ---------- RAW files that share a sidecar (T686) ----------

    /// The test's side of the looking in the folders: each waits for the test's answer.
    struct Folders {
        answers: mpsc::Sender<io::Result<Vec<PathBuf>>>,
        woken: mpsc::Receiver<()>,
    }

    impl Folders {
        fn of(window: &mut Window) -> Self {
            let (answers, given) = mpsc::channel();
            let given = std::sync::Mutex::new(given);
            let list = move |_: &Path| {
                let answer = given.lock().unwrap().recv();
                answer.unwrap_or_else(|_| Err(io::Error::other("the test has ended")))
            };
            let (wake, woken) = mpsc::channel();
            let wake = move || {
                let _ = wake.send(());
            };
            window.state.look_in_folders(Arc::new(list), Arc::new(wake));
            Self { answers, woken }
        }

        /// Answers for the next folder, and draws as the window does when it is woken.
        fn answer(&self, window: &mut Window, files: io::Result<Vec<&str>>) {
            let files = files.map(|names| names.into_iter().map(absolute).collect());
            self.answers.send(files).unwrap();
            let woken = self.woken.recv_timeout(DEADLINE);
            woken.expect("the window was not woken by a folder's answer");
            window.state.add_read(Vec::new());
        }
    }

    #[test]
    fn an_image_counts_as_not_read_until_its_folder_is_done() {
        use NotWritten::{FolderUnreadable, NotReadYet, SharesSidecar};
        // The metadata comes before the folder's answer, or after it.
        for read_first in [true, false] {
            for readable in [true, false] {
                let names = ["TN1.ARW", "TN2.ARW", "b.jpg"];
                let mut window = Window::new(writable(&names[..1]), writable(&names));
                let folders = Folders::of(&mut window);
                let to_read: Vec<_> = window.state.images_to_read().collect();
                assert_eq!(to_read, names.map(absolute));
                window.use_file("a.gpx", all_day());
                window.choose(|choices| choices.list = ImageList::Shown);
                let read = |window: &mut Window| {
                    window.read("TN1.ARW", Ok(at(12, 0, ImageZone::Missing)));
                    window.read("TN2.ARW", Ok(at(12, 0, ImageZone::Missing)));
                    window.read("b.jpg", Ok(at(13, 0, UTC)));
                };
                if read_first {
                    read(&mut window);
                    window.state.end_read();
                    // Read, but not counted so before the folder's answer.
                    assert_eq!(window.not_written(), [(NotReadYet, 2)]);
                    assert_eq!(window.written(), [("b.jpg".to_owned(), 13.0)]);
                    let counts = window.state.result().counts.clone();
                    assert_eq!((counts.read, counts.without_zone), (1, 0));
                    assert!(!counts.all_read());
                }
                let listed = ["TN1.ARW", "TN1.NEF", "TN2.ARW", "b.jpg"];
                let answer = if readable {
                    Ok(listed.to_vec())
                } else {
                    Err(io::Error::other("no access"))
                };
                folders.answer(&mut window, answer);
                if !read_first {
                    read(&mut window);
                }
                let written = window.written();
                let counts = window.state.result().counts.clone();
                assert!(counts.all_read());
                if readable {
                    assert_eq!(window.not_written(), [(SharesSidecar, 1)]);
                    let both = [("TN2.ARW".to_owned(), 10.0), ("b.jpg".to_owned(), 13.0)];
                    assert_eq!(written, both);
                    assert_eq!((counts.read, counts.without_zone), (2, 1));
                } else {
                    assert_eq!(window.not_written(), [(FolderUnreadable, 2)]);
                    assert_eq!(written, [("b.jpg".to_owned(), 13.0)]);
                    assert_eq!((counts.read, counts.without_zone), (1, 0));
                }
                window.choose(|choices| choices.list = ImageList::Marked);
                window.assert_nothing_to_write();
                assert!(window.state.result().counts.all_read());
            }
        }
    }

    #[test]
    fn a_folder_is_looked_in_only_for_an_image_that_can_be_written_and_has_a_sidecar() {
        let shown = vec![
            given("a.jpg", ImageStatus::Writable),
            given("b.DNG", ImageStatus::Writable),
            given("c.ARW", ImageStatus::Skipped),
            given("d.ARW", ImageStatus::NotConnected),
            given("e.ARW", ImageStatus::Missing),
            given("f.ARW", ImageStatus::SharesSidecar),
        ];
        let mut window = Window::new(Vec::new(), shown);
        let folders = Folders::of(&mut window);
        // No thread was started: the test's reader is gone, and nothing waits for a folder.
        assert!(folders.answers.send(Ok(Vec::new())).is_err());
        window.read("a.jpg", Ok(at(12, 0, UTC)));
        window.read("b.DNG", Ok(at(12, 0, UTC)));
        assert!(window.state.result().counts.all_read());
        let others = [
            (NotWritten::NotConnected, 1),
            (NotWritten::Missing, 1),
            (NotWritten::Skipped, 1),
            (NotWritten::SharesSidecar, 1),
            (NotWritten::NoTrack, 2),
        ];
        assert_eq!(window.not_written(), others);
    }

    #[test]
    fn one_image_in_two_spellings_is_one_and_is_read_by_the_path_that_was_sent() {
        let marked = writable(&["Å1.jpg"]);
        let mut window = Window::new(marked, writable(&["å1.JPG", "B.jpg", "b.jpg"]));
        assert_eq!(window.state.list_len(ImageList::Marked), 1);
        assert_eq!(window.state.list_len(ImageList::Shown), 2);
        let sent = ["Å1.jpg", "B.jpg"];
        let to_read: Vec<_> = window.state.images_to_read().collect();
        assert_eq!(to_read, sent.map(absolute));
        window.use_file("a.gpx", all_day());
        window.choose(|choices| choices.list = ImageList::Shown);
        for name in sent {
            window.read(name, Ok(at(12, 0, UTC)));
        }
        let result = window.state.result();
        let writes: Vec<_> = result.to_write().map(|image| image.write().0).collect();
        assert_eq!(writes, sent.map(absolute));
        assert_eq!(result.counts.images, 2);

        // Both spellings must allow the write.
        let mut shown = writable(&["a.jpg"]);
        shown.push(given("A.JPG", ImageStatus::Skipped));
        let mut window = Window::new(Vec::new(), shown);
        assert_eq!(window.not_written(), [(NotWritten::Skipped, 1)]);
    }

    #[test]
    fn nothing_is_to_be_written_between_a_change_of_the_files_and_the_new_tracks() {
        let mut window = Window::holding(&[("a", at(12, 0, UTC))]);
        window.use_file("a.gpx", all_day());
        assert_eq!(window.written().len(), 1);

        // Another file is being read.
        window.state.add_file("b.gpx".into());
        assert!(window.state.result().calculating);
        window.assert_nothing_to_write();
        assert_eq!(window.not_written(), [(NotWritten::NoTrack, 1)]);
        // A changed choice and a new answer bring nothing back.
        window.choose(|choices| choices.longest_gap = Duration::from_secs(3600));
        window.read("a", Ok(at(12, 0, UTC)));
        window.assert_nothing_to_write();

        let noon = DAY + 12 * 3600;
        let nearer = gpx(vec![point(noon, 77.0, None)]);
        window.threads.next_read().answer(Ok(nearer));
        window.wait_for_tracks();
        // Both are at noon exactly, and the first file added decides.
        assert_eq!(window.written(), [("a".to_owned(), 12.0)]);

        // The old tracks still hold the file taken away: until the new ones nothing is written.
        window.state.remove_file(Path::new("a.gpx"));
        window.wait_for_tracks();
        assert_eq!(window.written(), [("a".to_owned(), 77.0)]);

        window.state.remove_file(Path::new("b.gpx"));
        assert!(!window.state.result().calculating);
        window.assert_nothing_to_write();
    }

    #[test]
    fn the_first_file_added_decides_between_equally_near_tracks_whichever_is_read_first() {
        let mut window = Window::holding(&[("a", at(12, 0, UTC))]);
        window.state.add_file("first.gpx".into());
        window.state.add_file("second.gpx".into());
        let [first, second] = window.threads.reads(["first.gpx", "second.gpx"]);
        let around = |lat| {
            let noon = DAY + 12 * 3600;
            gpx(vec![
                point(noon - 60, lat, None),
                point(noon + 60, lat, None),
            ])
        };
        second.answer(Ok(around(2.0)));
        window.threads.wait("the second file");
        assert!(matches!(window.state.files()[1].state, GpxState::Usable(_)));
        assert!(window.state.result().calculating);
        window.assert_nothing_to_write();
        first.answer(Ok(around(1.0)));
        window.wait_for_tracks();
        assert_eq!(window.written(), [("a".to_owned(), 1.0)]);
    }

    #[test]
    fn a_damaged_file_does_not_hold_up_the_good_one() {
        let mut window = Window::holding(&[("a", at(12, 0, UTC))]);
        window.use_file("good.gpx", all_day());
        window.state.add_file("bad.gpx".into());
        window.threads.next_read().answer(Err(GpxError::Damaged));
        window.wait_for_tracks();
        assert!(matches!(
            window.state.files()[1].state,
            GpxState::Refused(GpxError::Damaged)
        ));
        assert_eq!(window.written(), [("a".to_owned(), 12.0)]);
    }

    #[test]
    fn the_zone_is_the_images_own_then_the_chosen_then_the_computers() {
        let mut window = Window::holding(&[
            ("own", at(12, 0, ImageZone::Minutes(-300))),
            ("none", at(12, 0, ImageZone::Missing)),
        ]);
        window.use_file("a.gpx", all_day());
        let expected = |own, none| [("own".to_owned(), own), ("none".to_owned(), none)];
        assert_eq!(window.state.choices().zone, ZoneChoice::Computer);
        assert_eq!(window.written(), expected(17.0, 10.0));
        window.choose(|choices| choices.zone = ZoneChoice::Minutes(330));
        assert_eq!(window.written(), expected(17.0, 6.5));
        window.choose(|choices| choices.zone = ZoneChoice::Computer);
        assert_eq!(window.written(), expected(17.0, 10.0));
        assert_eq!(window.state.result().counts.without_zone, 1);
    }

    #[test]
    fn the_fields_text_is_the_zone_only_while_some_image_has_none() {
        for (text, zone) in [
            ("", ZoneChoice::Computer),
            ("  ", ZoneChoice::Computer),
            ("+05:45", ZoneChoice::Minutes(345)),
            ("-03:30", ZoneChoice::Minutes(-210)),
            ("+5", ZoneChoice::NotUnderstood),
            ("+14:01", ZoneChoice::NotUnderstood),
        ] {
            assert_eq!(ZoneChoice::from_field(text, 1), zone, "{text}");
            assert_eq!(ZoneChoice::from_field(text, 0), ZoneChoice::Computer);
        }
    }

    #[test]
    fn the_files_times_have_the_offset_of_the_zone_in_use() {
        let computer: OffsetAt = Box::new(|moment| {
            (moment.seconds >= DAY).then_some(if moment.seconds == DAY { 120 } else { 60 })
        });
        let at =
            |zone: ZoneChoice, seconds| zone.offset_at(GpxTime { seconds, nanos: 0 }, &computer);
        assert_eq!(at(ZoneChoice::Computer, DAY), Some(120));
        assert_eq!(at(ZoneChoice::Computer, DAY + 1), Some(60));
        assert_eq!(at(ZoneChoice::Computer, 0), None);
        assert_eq!(at(ZoneChoice::Minutes(345), DAY), Some(345));
        assert_eq!(at(ZoneChoice::Minutes(345), 0), Some(345));
        assert_eq!(at(ZoneChoice::NotUnderstood, DAY), None);
    }

    #[test]
    fn a_typed_gap_is_a_number_or_nothing() {
        for (text, gap) in [
            ("5", Some(5.0)),
            (" 1 440 ", Some(1_440.0)),
            ("0", Some(0.0)),
            ("-3", Some(-3.0)),
            ("2.5", Some(2.5)),
            ("", None),
            ("5 min", None),
            ("nan", None),
            ("inf", None),
        ] {
            assert_eq!(typed_gap(text), gap, "{text:?}");
        }
    }

    #[test]
    fn all_are_read_when_none_of_the_chosen_list_waits() {
        let mut window = Window::new(writable(&["a"]), writable(&["a", "b"]));
        assert!(!window.state.result().counts.all_read());
        window.read("a", Ok(at(12, 0, UTC)));
        assert!(window.state.result().counts.all_read());
        window.choose(|choices| choices.list = ImageList::Shown);
        assert!(!window.state.result().counts.all_read());
        window.state.end_read();
        assert!(window.state.result().counts.all_read());
    }

    #[test]
    fn a_zone_not_understood_gives_no_position_and_no_other_is_used() {
        let mut window = Window::holding(&[
            ("bad", at(12, 0, ImageZone::Unreadable)),
            ("own", at(12, 0, UTC)),
            ("none", at(12, 0, ImageZone::Missing)),
        ]);
        window.use_file("a.gpx", all_day());
        for zone in [ZoneChoice::Computer, ZoneChoice::Minutes(0)] {
            window.choose(|choices| choices.zone = zone);
            assert_eq!(window.not_written(), [(NotWritten::ImpossibleZone, 1)]);
            assert_eq!(window.written().len(), 2);
        }
        // One not understood is not an image without a zone.
        assert_eq!(window.state.result().counts.without_zone, 1);

        // The same when it is the chosen one: it concerns only the image without its own.
        window.choose(|choices| choices.zone = ZoneChoice::NotUnderstood);
        assert_eq!(window.not_written(), [(NotWritten::ImpossibleZone, 2)]);
        assert_eq!(window.written(), [("own".to_owned(), 12.0)]);
    }

    #[test]
    fn a_zone_is_at_most_14_hours_from_utc_the_images_and_the_chosen() {
        // The tracks cover the day before and after too.
        let track = gpx((-48 * 60..72 * 60)
            .map(|minute| point(DAY + minute * 60, minute as f64 / 60.0, None))
            .collect());
        let mut window = Window::holding(&[
            ("+14:00", at(12, 0, ImageZone::Minutes(840))),
            ("+14:01", at(12, 0, ImageZone::Minutes(841))),
            ("-14:00", at(12, 0, ImageZone::Minutes(-840))),
            ("-14:01", at(12, 0, ImageZone::Minutes(-841))),
            ("none", at(12, 0, ImageZone::Missing)),
        ]);
        window.use_file("a.gpx", track);
        let own = [("+14:00".to_owned(), -2.0), ("-14:00".to_owned(), 26.0)];
        for (chosen, lat) in [(840, -2.0), (-840, 26.0)] {
            window.choose(|choices| choices.zone = ZoneChoice::Minutes(chosen));
            assert_eq!(window.not_written(), [(NotWritten::ImpossibleZone, 2)]);
            let mut expected = own.to_vec();
            expected.push(("none".to_owned(), lat));
            assert_eq!(window.written(), expected);
        }
        for chosen in [841, -841, i16::MAX, i16::MIN] {
            window.choose(|choices| choices.zone = ZoneChoice::Minutes(chosen));
            assert_eq!(window.not_written(), [(NotWritten::ImpossibleZone, 3)]);
            assert_eq!(window.written(), own);
        }
    }

    #[test]
    fn the_computers_zone_is_the_one_on_each_images_own_date() {
        let mut winter = clock(12, 0, ImageZone::Missing);
        winter.month = 1;
        let mut window = Window::holding(&[
            ("summer", at(12, 0, ImageZone::Missing)),
            ("winter", holds(Some(winter), ImagePosition::Missing)),
        ]);
        // 181 days from 15 January to 15 July.
        let mut file = all_day();
        let january = file.tracks[0].points.iter().map(|point| {
            let mut point = *point;
            point.time.seconds -= 181 * 86_400;
            point
        });
        file.tracks.push(rawstride_map::GpxTrack {
            points: january.collect(),
        });
        window.use_file("a.gpx", file);
        assert_eq!(
            window.written(),
            [("summer".to_owned(), 10.0), ("winter".to_owned(), 11.0)]
        );
    }

    #[test]
    fn without_the_computers_zone_there_is_no_position() {
        let images = writable(&["none", "own"]);
        let mut window = Window::with_zone(Vec::new(), images, Box::new(|_| None));
        window.read("none", Ok(at(12, 0, ImageZone::Missing)));
        window.read("own", Ok(at(12, 0, UTC)));
        window.use_file("a.gpx", all_day());
        assert_eq!(window.not_written(), [(NotWritten::ImpossibleZone, 1)]);
        assert_eq!(window.written(), [("own".to_owned(), 12.0)]);
        // A chosen zone does not need the computer's.
        window.choose(|choices| choices.zone = ZoneChoice::Minutes(60));
        assert_eq!(window.written().len(), 2);
    }

    #[test]
    fn only_images_to_be_written_with_the_computers_zone_count_in_a_clock_change() {
        let missing = Some(clock(2, 30, ImageZone::Missing));
        let mut window = Window::holding(&[
            ("in it", holds(missing, ImagePosition::Missing)),
            ("own zone", at(2, 30, UTC)),
            ("another hour", at(12, 0, ImageZone::Missing)),
            ("placed", holds(missing, CAMERA)),
        ]);
        let in_change = |window: &mut Window| {
            let result = window.state.result();
            let images = result.to_write().filter(|image| image.in_clock_change);
            let names: Vec<_> = images
                .map(|i| i.path.to_str().unwrap().to_owned())
                .collect();
            assert_eq!(result.counts.in_clock_change, names.len());
            names
        };
        assert_eq!(in_change(&mut window), [""; 0]);
        window.use_file("a.gpx", all_day());
        assert_eq!(in_change(&mut window), ["in it"]);
        window.choose(|choices| choices.keep_positions = false);
        assert_eq!(in_change(&mut window), ["in it", "placed"]);
        window.choose(|choices| choices.zone = ZoneChoice::Minutes(120));
        assert_eq!(in_change(&mut window), [""; 0]);
    }

    #[test]
    fn an_altitude_the_write_refuses_counts_as_none() {
        let mut window = Window::holding(&[
            ("a", at(1, 0, UTC)),
            ("b", at(2, 0, UTC)),
            ("c", at(3, 0, UTC)),
            ("d", at(4, 0, UTC)),
        ]);
        let altitudes = [100_000.0, 100_000.1, -100_000.0, -100_000.1];
        let points = (1..).zip(altitudes);
        let points = points.map(|(hour, altitude)| point(DAY + hour * 3600, 5.0, Some(altitude)));
        window.use_file("a.gpx", gpx(points.collect()));
        let altitudes = |window: &mut Window| {
            let result = window.state.result();
            let altitudes = result.to_write().map(|image| image.altitude);
            altitudes.collect::<Vec<_>>()
        };
        assert_eq!(
            altitudes(&mut window),
            [Some(100_000.0), None, Some(-100_000.0), None]
        );
        window.choose(|choices| choices.write_altitude = false);
        assert_eq!(altitudes(&mut window), [None; 4]);
        assert!(!window.state.result().choices.write_altitude);
    }

    #[test]
    fn the_write_has_the_time_that_was_read_and_what_the_box_says() {
        let own = ImageTime {
            nanosecond: 250_000_000,
            ..clock(6, 0, ImageZone::Minutes(120))
        };
        let without_zone = clock(8, 0, ImageZone::Missing);
        let mut window = Window::holding(&[
            ("own zone", holds(Some(own), ImagePosition::Missing)),
            ("no zone", holds(Some(without_zone), ImagePosition::Missing)),
        ]);
        window.use_file("a.gpx", all_day());
        for (keep, altitude) in [(true, true), (false, false)] {
            window.choose(|choices| {
                choices.keep_positions = keep;
                choices.write_altitude = altitude;
            });
            let result = window.state.result();
            let writes: Vec<_> = result.to_write().map(|image| image.write()).collect();
            // The computer's zone (+02:00) decides where the second is, but is not in its write.
            let expected = [
                ("own zone", "4.000069", own),
                ("no zone", "6.000000", without_zone),
            ];
            let expected = expected.map(|(name, latitude, capture_time)| {
                let edit = Edit::MatchedPosition {
                    position: PositionEdit {
                        latitude: latitude.into(),
                        longitude: "18.000000".into(),
                        altitude: altitude.then(|| "10.0".into()),
                    },
                    capture_time,
                    keep_existing: keep,
                };
                (absolute(name), edit)
            });
            assert_eq!(writes, expected);
        }
    }

    #[test]
    fn a_written_number_has_its_decimals_and_no_minus_sign_on_zero() {
        for (value, decimals, expected) in [
            (59.123_456_7, 6, "59.123457"),
            (-18.5, 6, "-18.500000"),
            (-0.000_000_1, 6, "0.000000"),
            (-0.0, 6, "0.000000"),
            (-0.000_000_6, 6, "-0.000001"),
            (-180.0, 6, "-180.000000"),
            (-0.04, 1, "0.0"),
            (-0.06, 1, "-0.1"),
            (-10.0, 1, "-10.0"),
            (123.45, 1, "123.5"),
        ] {
            assert_eq!(decimal_text(value, decimals), expected, "{value}");
        }
        let path = Path::new("a.jpg");
        let image = ImageToWrite {
            path,
            absolute: path,
            position: LatLon {
                lat: -0.000_000_1,
                lon: -0.000_000_1,
            },
            altitude: Some(-0.04),
            replaces: false,
            in_clock_change: false,
            capture_time: clock(12, 0, UTC),
            keep_existing: true,
        };
        let position = |image: ImageToWrite<'_>| match image.write().1 {
            Edit::MatchedPosition { position, .. } => position,
            other => panic!("{other:?}"),
        };
        let mut expected = PositionEdit {
            latitude: "0.000000".into(),
            longitude: "0.000000".into(),
            altitude: Some("0.0".into()),
        };
        assert_eq!(position(image), expected);
        expected.altitude = None;
        let altitude = None;
        assert_eq!(position(ImageToWrite { altitude, ..image }), expected);
    }

    #[test]
    fn the_longest_gap_is_five_minutes_until_changed() {
        let noon = DAY + 12 * 3600;
        let mut window = Window::holding(&[("short", at(12, 1, UTC)), ("long", at(13, 1, UTC))]);
        window.use_file(
            "a.gpx",
            gpx(vec![
                point(noon, 1.0, None),
                point(noon + 300, 1.0, None),
                point(noon + 3600, 2.0, None),
                point(noon + 3901, 2.0, None),
            ]),
        );
        assert_eq!(window.written(), [("short".to_owned(), 1.0)]);
        assert_eq!(window.not_written(), [(NotWritten::GapTooLong, 1)]);
        window.choose(|choices| choices.longest_gap = Duration::from_secs(301));
        assert_eq!(window.written().len(), 2);
    }

    #[test]
    fn metadata_comes_in_parts_and_a_read_that_ends_early_leaves_the_rest_unreadable() {
        let mut window = Window::new(Vec::new(), writable(&["a", "b", "c"]));
        window.use_file("a.gpx", all_day());
        assert_eq!(window.not_written(), [(NotWritten::NotReadYet, 3)]);
        window.state.add_read(vec![
            (absolute("b"), Ok(at(2, 0, UTC))),
            (absolute("not asked for"), Ok(at(3, 0, UTC))),
        ]);
        assert_eq!(window.written(), [("b".to_owned(), 2.0)]);
        assert_eq!(window.state.result().counts.read, 1);
        window.read("a", Ok(at(1, 0, UTC)));
        assert_eq!(window.not_written(), [(NotWritten::NotReadYet, 1)]);
        assert_eq!(window.state.result().counts.read, 2);

        window.state.end_read();
        assert_eq!(window.not_written(), [(NotWritten::Unreadable, 1)]);
        assert_eq!(window.state.result().counts.read, 2);
        assert_eq!(window.written().len(), 2);
    }

    #[test]
    fn a_read_that_never_starts_leaves_every_image_unreadable() {
        let mut window = Window::new(Vec::new(), writable(&["a", "b"]));
        window.state.end_read();
        window.use_file("a.gpx", all_day());
        assert_eq!(window.not_written(), [(NotWritten::Unreadable, 2)]);
        window.assert_nothing_to_write();
    }

    #[test]
    fn a_changed_choice_reads_no_file_and_does_not_ask_for_the_zone_again() {
        let asked = Arc::new(AtomicUsize::new(0));
        let counter = asked.clone();
        let zone = move |time: &ImageTime| {
            counter.fetch_add(1, Relaxed);
            test_zone(time)
        };
        let images = writable(&["none", "own"]);
        let mut window = Window::with_zone(Vec::new(), images, Box::new(zone));
        window.read("none", Ok(at(12, 0, ImageZone::Missing)));
        window.read("own", Ok(at(12, 0, UTC)));
        window.use_file("a.gpx", all_day());
        for zone in [ZoneChoice::Minutes(60), ZoneChoice::Computer] {
            window.choose(|choices| {
                choices.zone = zone;
                choices.longest_gap += Duration::from_secs(1);
                choices.keep_positions = !choices.keep_positions;
            });
            // The tracks stay prepared, or the result would be calculating.
            assert!(!window.state.result().calculating);
            assert_eq!(window.written().len(), 2);
        }
        assert_eq!(asked.load(Relaxed), 1);
    }

    #[test]
    fn a_real_file_is_read_and_a_missing_one_refused() {
        let path = std::env::temp_dir().join(format!("rawstride-t678-{}.gpx", std::process::id()));
        std::fs::write(
            &path,
            "<gpx><trk><trkseg><trkpt lat=\"59.5\" lon=\"18.25\">\
             <time>2026-07-15T12:00:00Z</time></trkpt></trkseg></trk></gpx>",
        )
        .unwrap();
        let (wake, woken) = mpsc::channel();
        let mut state = MatchGpx::start(
            Vec::new(),
            writable(&["a"]),
            Box::new(test_zone),
            Arc::new(move || {
                let _ = wake.send(());
            }),
            Arc::new(read_gpx),
        )
        .unwrap();
        state.add_read(vec![(absolute("a"), Ok(at(12, 0, UTC)))]);
        state.add_file(path.clone());
        state.add_file(path.with_extension("missing.gpx"));
        while state.result().calculating {
            woken.recv_timeout(DEADLINE).expect("the files were read");
        }
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(
            state.files()[1].state,
            GpxState::Refused(GpxError::Unreadable(_))
        ));
        let result = state.result();
        let written: Vec<_> = result.to_write().map(|image| image.position).collect();
        assert_eq!(
            written,
            [LatLon {
                lat: 59.5,
                lon: 18.25
            }]
        );
    }

    /// A GPX file just under the limit, one point a second; its path and number of points.
    fn write_large_gpx(name: &str) -> (PathBuf, i64) {
        let path = std::env::temp_dir().join(format!("rawstride-{name}-{}", std::process::id()));
        let mut file = BufWriter::new(std::fs::File::create(&path).unwrap());
        let head = "<?xml version=\"1.0\"?>\n<gpx version=\"1.1\" \
                    xmlns=\"http://www.topografix.com/GPX/1/1\"><trk><trkseg>\n";
        let tail = "</trkseg></trk></gpx>\n";
        file.write_all(head.as_bytes()).unwrap();
        let mut size = (head.len() + tail.len()) as u64;
        let mut points = 0;
        loop {
            let (day, second) = (1 + points / 86_400, points % 86_400);
            let point = format!(
                "<trkpt lat=\"{:.6}\" lon=\"{:.6}\"><ele>{}.5</ele>\
                 <time>2026-07-{day:02}T{:02}:{:02}:{:02}Z</time></trkpt>\n",
                59.0 + points as f64 * 1e-6,
                18.0 + points as f64 * 1e-6,
                points % 100,
                second / 3600,
                second / 60 % 60,
                second % 60,
            );
            size += point.len() as u64;
            if size > MAX_GPX_FILE_SIZE {
                break;
            }
            file.write_all(point.as_bytes()).unwrap();
            points += 1;
        }
        file.write_all(tail.as_bytes()).unwrap();
        file.flush().unwrap();
        (path, points)
    }

    fn timed_state(images: Vec<GivenImage>) -> (MatchGpx, mpsc::Receiver<()>) {
        let (wake, woken) = mpsc::channel();
        let wake = Arc::new(move || {
            let _ = wake.send(());
        });
        let zone = Box::new(test_zone);
        let state = MatchGpx::start(Vec::new(), images, zone, wake, Arc::new(read_gpx)).unwrap();
        (state, woken)
    }

    fn wait_for(state: &mut MatchGpx, woken: &mpsc::Receiver<()>) {
        while state.result().calculating {
            woken
                .recv_timeout(Duration::from_secs(300))
                .expect("the large file was read");
        }
    }

    /// The process's peak memory (Linux only). Run the test alone for a number that means anything.
    fn peak_memory() -> String {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|status| {
                let line = status.lines().find(|line| line.starts_with("VmHWM"))?;
                Some(line.split_whitespace().collect::<Vec<_>>().join(" "))
            })
            .unwrap_or_else(|| "peak memory not known here".to_owned())
    }

    #[test]
    #[ignore = "measurement"]
    fn timing_of_a_gpx_file_near_the_size_limit() {
        let (path, points) = write_large_gpx("t678-read.gpx");
        let size = std::fs::metadata(&path).unwrap().len();
        let (mut state, woken) = timed_state(Vec::new());
        println!("before: {}", peak_memory());
        let start = Instant::now();
        state.add_file(path.clone());
        while matches!(state.files()[0].state, GpxState::Reading) {
            woken.recv_timeout(Duration::from_secs(300)).unwrap();
        }
        let read = start.elapsed();
        println!("after the read: {}", peak_memory());
        wait_for(&mut state, &woken);
        let ready = start.elapsed();
        std::fs::remove_file(&path).unwrap();
        println!("{size} bytes, {points} points: read in {read:.2?}, prepared in {ready:.2?}");
        println!("after the preparing: {}", peak_memory());
        assert!(matches!(state.files()[0].state, GpxState::Usable(_)));
    }

    #[test]
    #[ignore = "measurement"]
    fn timing_of_a_changed_gap_for_10000_and_500000_images() {
        let (path, points) = write_large_gpx("t678-gap.gpx");
        for number in [10_000, 500_000] {
            let names: Vec<_> = (0..number).map(|index| format!("{index}.arw")).collect();
            let names: Vec<_> = names.iter().map(String::as_str).collect();
            let (mut state, woken) = timed_state(writable(&names));
            let results = names.iter().zip(0_i64..).map(|(name, index)| {
                // Spread over the whole track, not in the order of time.
                let second = index * 7_919 % points;
                let time = ImageTime {
                    day: (1 + second / 86_400) as u8,
                    second: (second % 60) as u8,
                    nanosecond: 500_000_000,
                    ..clock((second / 3600 % 24) as u8, (second / 60 % 60) as u8, UTC)
                };
                (
                    absolute(name),
                    Ok(holds(Some(time), ImagePosition::Missing)),
                )
            });
            state.add_read(results.collect());
            state.add_file(path.clone());
            wait_for(&mut state, &woken);
            let written = state.result().counts.to_write;
            assert!(written * 10 > number * 9, "{written} of {number}");
            for seconds in [60, 0, 600] {
                let mut choices = state.choices();
                choices.longest_gap = Duration::from_secs(seconds);
                state.set_choices(choices);
                let start = Instant::now();
                let written = state.result().counts.to_write;
                let elapsed = start.elapsed();
                println!("{number} images, gap {seconds} s: {elapsed:.2?}, {written} to write");
            }
        }
        std::fs::remove_file(&path).unwrap();
    }
}
