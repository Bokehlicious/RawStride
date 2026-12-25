//! ADR 0022 S2: the values a tab keeps for the filter.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::slice;

use crate::filter_text::camera_with_serial_text;
use crate::meta_filter::{Field, Filter, Group, ImageValues, Outcome, Value, normalized};
use crate::sort::CaptureTime;
use crate::tab_files::ChangeStamp;
use crate::{FileList, TabFiles};
pub(crate) use rawstride_core::dates::{SECONDS_PER_DAY, civil_date, day_number};
use rawstride_metadata::FilterValues;

/// The images in one IPTC read for the filter (ADR 0022 S2-Q2, as amended 2026-11-25).
pub const FILTER_READ_CHUNK: usize = 10;

/// The Exif fields of one image that the filter uses, from the sort's own read (S2-Q3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExifSummary {
    pub make: Option<String>,
    pub model: Option<String>,
    pub serial_number: Option<String>,
    pub lens: Option<String>,
    pub date_time_original: Option<String>,
    pub exposure_time: Option<(u32, u32)>,
    pub f_number: Option<f64>,
    pub focal_length: Option<f64>,
    pub iso: Option<u32>,
}

/// Keeps the filter fields from the sort's inspection of one image.
pub fn exif_summary(info: &rawstride_raw::ImageInfo) -> ExifSummary {
    ExifSummary {
        make: info.make.clone(),
        model: info.model.clone(),
        serial_number: info.serial_number.clone(),
        lens: info.lens.clone(),
        date_time_original: info.date_time_original.clone(),
        exposure_time: info.exposure_time.as_ref().map(|t| (t.num, t.den)),
        f_number: info.f_number,
        focal_length: info.focal_length,
        iso: info.iso,
    }
}

pub(crate) fn capture_seconds(stored: &str) -> Option<i64> {
    CaptureTime::parse(stored)?;
    let head = stored.trim().get(..19)?;
    let digits = |range: std::ops::Range<usize>| head.get(range)?.parse::<i64>().ok();
    let year = digits(0..4)?;
    let month = digits(5..7)?;
    let day = digits(8..10)?;
    let hour = digits(11..13)?;
    let minute = digits(14..16)?;
    let second = digits(17..19)?;
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    Some(day_number(year, month, day)? * SECONDS_PER_DAY + hour * 3600 + minute * 60 + second)
}

pub(crate) fn camera_name(make: Option<&str>, model: Option<&str>) -> String {
    let make = make.unwrap_or_default().trim();
    let model = model.unwrap_or_default().trim();
    if model.is_empty() {
        make.to_owned()
    } else if model.to_lowercase().starts_with(&make.to_lowercase()) {
        model.to_owned()
    } else {
        format!("{make} {model}")
    }
}

/// Converts available Exif fields and the file extension to filter values.
pub fn exif_values(path: &Path, summary: Option<&ExifSummary>) -> Vec<(Field, Value)> {
    exif_values_with_capture(path, summary, None)
}

pub(crate) fn exif_values_with_capture(
    path: &Path,
    summary: Option<&ExifSummary>,
    xmp: Option<&CaptureTime>,
) -> Vec<(Field, Value)> {
    let mut values = Vec::new();
    let kind = if rawstride_metadata::supports_sidecar(path) {
        Some("RAW")
    } else {
        match path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("jpg" | "jpeg") => Some("JPEG"),
            Some("tif" | "tiff") => Some("TIFF"),
            Some("dng") => Some("DNG"),
            _ => None,
        }
    };
    if let Some(kind) = kind {
        values.push((Field::FileType, Value::Text(kind.into())));
    }
    let empty = ExifSummary::default();
    let s = summary.unwrap_or(&empty);
    let camera = camera_name(s.make.as_deref(), s.model.as_deref());
    if !camera.is_empty() {
        let serial = s.serial_number.as_deref().unwrap_or_default().trim();
        let camera = if serial.is_empty() {
            camera
        } else {
            camera_with_serial_text(&camera, serial)
        };
        values.push((Field::Camera, Value::Text(camera)));
    }
    if let Some(lens) = s.lens.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        values.push((Field::Lens, Value::Text(lens.into())));
    }
    for (field, number) in [
        (Field::FocalLength, s.focal_length),
        (Field::Aperture, s.f_number),
        (Field::Iso, s.iso.map(f64::from)),
    ] {
        if let Some(n) = number.filter(|n| n.is_finite() && *n > 0.0) {
            values.push((field, Value::Number(n)));
        }
    }
    if let Some((num, den)) = s.exposure_time.filter(|(num, den)| *num != 0 && *den != 0) {
        values.push((
            Field::ExposureTime,
            Value::Number(f64::from(num) / f64::from(den)),
        ));
    }
    let capture = xmp
        .map(CaptureTime::as_str)
        .or(s.date_time_original.as_deref());
    if let Some(seconds) = capture.and_then(capture_seconds) {
        values.push((Field::CaptureDate, Value::Date(seconds)));
    }
    values
}

/// Converts the worker's reconciled IPTC fields to the filter model.
pub fn iptc_values(v: &FilterValues) -> Vec<(Field, Value)> {
    [
        (Field::Title, &v.title),
        (Field::Headline, &v.headline),
        (Field::Description, &v.description),
        (Field::Keywords, &v.keywords),
        (Field::PersonShown, &v.person_shown),
        (Field::Creator, &v.creator),
        (Field::CopyrightNotice, &v.copyright_notice),
        (Field::City, &v.city),
        (Field::Country, &v.country),
        (Field::Location, &v.location),
    ]
    .into_iter()
    .filter_map(|(field, items)| {
        let value = match items.as_slice() {
            [] => return None,
            [one] if !matches!(field, Field::Keywords | Field::PersonShown | Field::Creator) => {
                Value::Text(one.clone())
            }
            _ => Value::List(items.clone()),
        };
        Some((field, value))
    })
    .collect()
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum ReadState {
    #[default]
    NotAsked,
    InFlight {
        retry: bool,
    },
    FailedOnce,
    Unreadable,
}

/// What is known of an image's position (ADR 0028 L3-Q11, L3-Q12).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImagePosition {
    Unknown,
    None,
    At { latitude: f64, longitude: f64 },
    Unreadable,
}

#[derive(Debug, Clone, PartialEq)]
struct Entry {
    image: ImageValues,
    position: ImagePosition,
    known: bool,
    written: bool,
    state: ReadState,
    reread: bool,
    embedded: Option<ExifSummary>,
    xmp: Option<Option<CaptureTime>>,
    /// `position` is the catalog's for this image (`set_known_position`), the one the map takes
    /// when the entry has none: dropping or replacing the entry leaves the map's position (T617).
    catalog_position: bool,
}

/// The position the map takes from `entry` (`Tab::image_position_at`): `None` when it takes the
/// catalog's, as for an image without an entry (T617).
fn own_position(entry: Option<&Entry>) -> Option<ImagePosition> {
    entry
        .filter(|entry| !entry.catalog_position && entry.position != ImagePosition::Unknown)
        .map(|entry| entry.position)
}

impl Entry {
    fn publish_exif(&mut self, path: &Path) {
        if !self.known
            && let (Some(embedded), Some(xmp)) = (&self.embedded, &self.xmp)
        {
            self.image
                .set_exif(exif_values_with_capture(path, Some(embedded), xmp.as_ref()));
        }
    }

    fn mark_unreadable(&mut self, path: &Path) {
        if self.reread {
            let mut image = named_image(path);
            if self.image.is_read(Group::Exif) {
                image.set_exif(
                    Field::ALL
                        .into_iter()
                        .filter(|f| f.group() == Group::Exif)
                        .filter_map(|f| Some((f, self.image.value(f)?.clone())))
                        .collect(),
                );
            }
            self.image = image;
            self.reread = false;
        }
        self.state = ReadState::Unreadable;
        self.position = ImagePosition::Unreadable;
        self.catalog_position = false;
    }
}

fn named_image(path: &Path) -> ImageValues {
    ImageValues::new(&path.file_name().unwrap_or_default().to_string_lossy())
}

/// A tab's filter values, positions and IPTC read states, by path.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TabValues {
    entries: HashMap<PathBuf, Entry>,
    /// Renewed when the position the map takes for an image changes, and by `clear` (T617).
    positions: ChangeStamp,
}

/// Progress of metadata reads for the images that pass the star and label filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchCounts {
    pub done: usize,
    pub total: usize,
    pub unreadable: usize,
}

impl TabValues {
    fn entry(&mut self, path: &Path) -> &mut Entry {
        self.entries
            .entry(path.to_owned())
            .or_insert_with(|| Entry {
                image: named_image(path),
                position: ImagePosition::Unknown,
                known: false,
                written: false,
                state: ReadState::NotAsked,
                reread: false,
                embedded: None,
                xmp: None,
                catalog_position: false,
            })
    }

    /// The number that changes when the position the map takes for an image changes (T617):
    /// read from the file, written by RawStride, unreadable, made unknown for a reread, or
    /// dropped. Taking the catalog's position (`set_known_position`) or dropping it leaves it.
    /// `clear` always changes it. A new number is never one taken before (`ChangeStamp`).
    pub(crate) fn position_change(&self) -> u64 {
        self.positions.get()
    }

    /// Runs `change` and renews `positions` when the position the map takes for `path` changed.
    fn changing_position(&mut self, path: &Path, change: impl FnOnce(&mut Self)) {
        let before = own_position(self.entries.get(path));
        change(self);
        if own_position(self.entries.get(path)) != before {
            self.positions.renew();
        }
    }

    /// Installs both groups from a catalog hit, with no reads pending.
    pub fn record_known(&mut self, path: &Path, values: ImageValues) {
        if self.entries.get(path).is_some_and(|entry| entry.written) {
            return;
        }
        self.changing_position(path, |values_of| {
            values_of.entries.insert(
                path.to_owned(),
                Entry {
                    image: values,
                    position: ImagePosition::Unknown,
                    known: true,
                    written: false,
                    state: ReadState::NotAsked,
                    reread: false,
                    embedded: None,
                    xmp: None,
                    catalog_position: false,
                },
            );
        });
    }
    pub fn catalog_written(&mut self, path: &Path) {
        self.entry(path).written = true;
        self.forget_iptc(path);
    }

    /// The kept values of an image RawStride wrote in a catalog tab, also while it is read
    /// again, as `values` gives a folder tab's (T607).
    pub fn written_values(&self, path: &Path) -> Option<&ImageValues> {
        self.entries
            .get(path)
            .filter(|entry| entry.written)
            .map(|entry| &entry.image)
    }

    pub fn written_paths(&self) -> impl Iterator<Item = &Path> {
        self.entries
            .iter()
            .filter(|(_, entry)| entry.written)
            .map(|(path, _)| path.as_path())
    }

    pub fn forget_catalog_details(&mut self, path: &Path) {
        if self.entries.get(path).is_some_and(|entry| !entry.written) {
            self.changing_position(path, |values| {
                values.entries.remove(path);
            });
        }
    }

    /// Drops all groups and pending reads on a fresh listing; the positions count as changed.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.positions.renew();
    }

    /// After a follow answer gave the catalog positions anew (`Tab::follow_catalog`, T617): an
    /// entry that holds the catalog's position no longer counts as the catalog's when the
    /// catalog now gives another, so dropping it later changes `position_change`.
    pub(crate) fn follow_catalog_positions(&mut self, files: &TabFiles) {
        if !self.entries.values().any(|entry| entry.catalog_position) {
            return;
        }
        for (index, path) in files.iter().enumerate() {
            if let Some(entry) = self.entries.get_mut(&path)
                && entry.catalog_position
                && files.catalog_entry(index).map(|entry| entry.position) != Some(entry.position)
            {
                entry.catalog_position = false;
            }
        }
    }
    /// Keeps only paths still listed in the tab.
    pub fn retain(&mut self, files: &impl FileList) {
        if self.entries.is_empty() {
            return;
        }
        let listed: HashSet<_> = files.paths().collect();
        self.entries.retain(|p, _| listed.contains(p));
    }
    /// Returns the groups kept for a listed image.
    pub fn values(&self, path: &Path) -> Option<&ImageValues> {
        self.entries.get(path).map(|e| &e.image)
    }
    /// How a listed image passes `filter`. One that nothing has been read from has its name all
    /// the same: a filter on File Name alone asks for no read (T696).
    pub fn outcome(&self, filter: &Filter, path: &Path) -> Outcome {
        match self.values(path) {
            Some(values) => filter.outcome(values),
            None => filter.outcome(&named_image(path)),
        }
    }
    pub fn position(&self, path: &Path) -> ImagePosition {
        self.entries
            .get(path)
            .map_or(ImagePosition::Unknown, |entry| entry.position)
    }

    /// Sets the position supplied by a catalog hit: `position` is the tab's catalog entry's for
    /// `path`, the one the map takes without it, so the map's position stays (T617).
    pub fn set_known_position(&mut self, path: &Path, position: ImagePosition) {
        self.changing_position(path, |values| {
            if let Some(entry) = values
                .entries
                .get_mut(path)
                .filter(|entry| entry.known && !entry.written)
            {
                entry.position = position;
                entry.catalog_position = true;
            }
        });
    }

    /// Sets the position of a listed image, from a folder or a catalog, that RawStride's own
    /// write gave it (ADR 0028 L5-Q9, T593), until the next read shows what the file holds. An
    /// image not read yet gets an entry whose reads are still to be asked for.
    pub fn set_written_position(&mut self, path: &Path, position: ImagePosition) {
        self.changing_position(path, |values| {
            let entry = values.entry(path);
            entry.position = position;
            entry.catalog_position = false;
        });
    }
    /// The make, model and serial number from the embedded read; `None` without a summary. A
    /// failed read is a summary without values.
    pub fn camera(&self, path: &Path) -> Option<(Option<&str>, Option<&str>, Option<&str>)> {
        self.entries
            .get(path)
            .and_then(|entry| entry.embedded.as_ref())
            .map(|exif| {
                (
                    exif.make.as_deref(),
                    exif.model.as_deref(),
                    exif.serial_number.as_deref(),
                )
            })
    }
    /// Records an inspection, including a failed one. Exif is published after both reads
    /// (ADR 0020 C2).
    pub fn record_exif(&mut self, path: &Path, summary: Option<&ExifSummary>) {
        let entry = self.entry(path);
        entry.embedded = Some(summary.cloned().unwrap_or_default());
        entry.publish_exif(path);
    }

    /// Records or replaces the XMP read, which takes precedence for Capture Date (ADR 0020 C2).
    pub fn record_xmp_capture(&mut self, path: &Path, time: Option<CaptureTime>) {
        let entry = self.entry(path);
        entry.xmp = Some(time);
        entry.publish_exif(path);
    }

    /// Updates the catalog hit's Capture Date from RawStride's own write.
    pub fn set_known_capture(&mut self, path: &Path, time: &CaptureTime) {
        if let Some(entry) = self.entries.get_mut(path).filter(|entry| entry.known)
            && let Some(seconds) = capture_seconds(time.as_str())
        {
            entry
                .image
                .set_value(Field::CaptureDate, Some(Value::Date(seconds)));
        }
    }

    fn iptc_read_state(&self, path: &Path) -> Option<ReadState> {
        let entry = self.entries.get(path);
        if entry.is_some_and(|e| !e.reread && e.image.is_read(Group::Iptc)) {
            return None;
        }
        Some(entry.map(|e| e.state).unwrap_or_default())
    }

    /// Whether a single image is eligible for the next IPTC read.
    pub fn wants_iptc(&self, path: &Path, write_pending: &dyn Fn(&Path) -> bool) -> bool {
        matches!(
            self.iptc_read_state(path),
            Some(ReadState::NotAsked | ReadState::FailedOnce)
        ) && !write_pending(path)
    }

    /// Selects the next eligible paths in the given order, including rereads with old IPTC
    /// values still present. Pending writes are held back and a retry travels alone.
    pub fn iptc_chunk(
        &self,
        order: &impl FileList,
        write_pending: &dyn Fn(&Path) -> bool,
    ) -> Vec<PathBuf> {
        let mut chunk = Vec::new();
        for path in order.paths() {
            match self.iptc_read_state(&path) {
                Some(ReadState::FailedOnce) if chunk.is_empty() && !write_pending(&path) => {
                    return vec![path];
                }
                Some(ReadState::NotAsked) if !write_pending(&path) => chunk.push(path),
                _ => continue,
            }
            if chunk.len() == FILTER_READ_CHUNK {
                break;
            }
        }
        chunk
    }
    /// Marks a submitted chunk, remembering whether this request is a retry.
    pub fn mark_in_flight(&mut self, paths: &impl FileList) {
        for path in paths.paths() {
            let e = self.entry(&path);
            e.state = ReadState::InFlight {
                retry: e.state == ReadState::FailedOnce,
            };
        }
    }
    /// Ends attempts for paths refused by a stopped worker.
    pub fn mark_unreadable(&mut self, paths: &[PathBuf]) {
        for path in paths {
            self.changing_position(path, |values| values.entry(path).mark_unreadable(path));
        }
    }
    /// Releases unanswered paths when a chunk finishes.
    pub fn end_in_flight(&mut self, paths: &[PathBuf]) {
        for path in paths {
            if let Some(e) = self.entries.get_mut(path)
                && let ReadState::InFlight { retry } = e.state
            {
                e.state = if retry {
                    ReadState::FailedOnce
                } else {
                    ReadState::NotAsked
                };
            }
        }
    }
    /// Accepts only outstanding reads. A successful reread replaces the old IPTC values.
    /// A failed reread keeps them until its retry also fails.
    pub fn record_iptc(&mut self, path: &Path, result: Result<&FilterValues, &str>) {
        self.changing_position(path, |values| values.record_iptc_entry(path, result));
    }

    fn record_iptc_entry(&mut self, path: &Path, result: Result<&FilterValues, &str>) {
        let Some(e) = self.entries.get_mut(path) else {
            return;
        };
        let ReadState::InFlight { retry } = e.state else {
            return;
        };
        match result {
            Ok(values) => {
                e.image.set_iptc(iptc_values(values));
                e.position = match values.position {
                    Some((latitude, longitude))
                        if (-90.0..=90.0).contains(&latitude)
                            && (-180.0..=180.0).contains(&longitude) =>
                    {
                        ImagePosition::At {
                            latitude,
                            longitude,
                        }
                    }
                    _ => ImagePosition::None,
                };
                e.catalog_position = false;
                e.reread = false;
                e.state = ReadState::NotAsked;
            }
            Err(_) if retry => e.mark_unreadable(path),
            Err(_) => e.state = ReadState::FailedOnce,
        }
    }
    /// Schedules a fresh IPTC read after a write. Keeps the image name, Exif and any old IPTC
    /// values available while the fresh read is pending.
    pub fn forget_iptc(&mut self, path: &Path) {
        self.changing_position(path, |values| {
            let Some(e) = values.entries.get_mut(path) else {
                return;
            };
            e.reread = e.written || e.image.is_read(Group::Iptc);
            e.state = ReadState::NotAsked;
            if e.position == ImagePosition::Unreadable {
                e.position = ImagePosition::Unknown;
            }
        });
    }
    /// Lists images awaiting inspection in the caller's order.
    pub fn exif_wanted(&self, order: &[PathBuf]) -> Vec<PathBuf> {
        order
            .iter()
            .filter(|p| {
                !self
                    .entries
                    .get(*p)
                    .is_some_and(|e| e.known || e.embedded.is_some())
            })
            .cloned()
            .collect()
    }
    /// Counts read, listed and unreadable images for one group.
    pub fn counts(&self, group: Group, files: &impl FileList) -> (usize, usize, usize) {
        let (read, unreadable) = files
            .paths()
            .filter_map(|path| self.entries.get(&path))
            .fold((0, 0), |(read, unreadable), entry| {
                (
                    read + usize::from(entry.image.is_read(group)),
                    unreadable
                        + usize::from(group == Group::Iptc && entry.state == ReadState::Unreadable),
                )
            });
        (read, files.len(), unreadable)
    }

    /// Catalog hits were evaluated by the query worker.
    pub fn catalog_counts(total: usize) -> SearchCounts {
        SearchCounts {
            done: total,
            total,
            unreadable: 0,
        }
    }

    /// Counts images with usable IPTC values (including during a reread) or a final read failure.
    pub fn search_counts(&self, files: &impl FileList) -> SearchCounts {
        let (read, total, unreadable) = self.counts(Group::Iptc, files);
        SearchCounts {
            done: read + unreadable,
            total,
            unreadable,
        }
    }

    /// Counts the images with each distinct text value, in case-blind order.
    pub fn value_counts(&self, field: Field, files: &impl FileList) -> Vec<(String, usize)> {
        let mut counts = BTreeMap::new();
        for value in files
            .paths()
            .filter_map(|path| self.values(&path)?.value(field))
        {
            let texts = match value {
                Value::Text(text) => slice::from_ref(text),
                Value::List(texts) => texts.as_slice(),
                Value::Number(_) | Value::Date(_) => continue,
            };
            let mut seen = HashSet::new();
            for text in texts {
                let key = normalized(text);
                if !key.is_empty() && seen.insert(key.clone()) {
                    counts
                        .entry(key)
                        .or_insert_with(|| (text.trim().to_owned(), 0))
                        .1 += 1;
                }
            }
        }
        counts.into_values().collect()
    }

    /// Counts images whose required groups have finished and final IPTC failures.
    pub fn filter_counts(&self, filter: &Filter, files: &[PathBuf]) -> SearchCounts {
        let needs_exif = filter.needs(Group::Exif);
        let needs_iptc = filter.needs(Group::Iptc);
        let mut counts = SearchCounts {
            done: 0,
            total: files.len(),
            unreadable: 0,
        };
        for path in files {
            let entry = self.entries.get(path);
            let unreadable = needs_iptc && entry.is_some_and(|e| e.state == ReadState::Unreadable);
            let exif_done = !needs_exif || entry.is_some_and(|e| e.image.is_read(Group::Exif));
            let iptc_done =
                !needs_iptc || unreadable || entry.is_some_and(|e| e.image.is_read(Group::Iptc));
            counts.done += usize::from(exif_done && iptc_done);
            counts.unreadable += usize::from(unreadable);
        }
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_counts_are_complete_without_values() {
        let values = TabValues::default();
        assert!(values.entries.is_empty());
        assert_eq!(
            TabValues::catalog_counts(3_000),
            SearchCounts {
                done: 3_000,
                total: 3_000,
                unreadable: 0,
            }
        );
    }

    #[test]
    fn camera_name_uses_trimmed_make_and_model() {
        assert_eq!(camera_name(Some(" Sony "), Some(" A1 ")), "Sony A1");
        assert_eq!(camera_name(Some("Nikon"), Some("NIKON Z9")), "NIKON Z9");
        assert_eq!(camera_name(Some("Sony"), None), "Sony");
        assert_eq!(camera_name(Some(" "), Some("Z9")), "Z9");
        assert_eq!(camera_name(None, Some(" ")), "");
    }
    use crate::meta_filter::{Condition, Row};

    #[test]
    fn value_counts_deduplicate_per_image_and_keep_the_first_trimmed_spelling() {
        let files = ["first.jpg", "second.jpg", "unread.jpg", "blank.jpg"]
            .map(PathBuf::from)
            .to_vec();
        let mut tab = TabValues::default();
        for (path, model, keywords) in [
            (&files[0], " Canon ", vec!["Zoo", "Bird", " bird ", ""]),
            (&files[1], "canon ", vec!["bird", "  ant  ", " "]),
            (&files[3], " ", vec![" "]),
        ] {
            tab.record_exif(
                path,
                Some(&ExifSummary {
                    model: Some(model.into()),
                    iso: Some(1600),
                    ..Default::default()
                }),
            );
            tab.record_xmp_capture(path, None);
            tab.mark_in_flight(&vec![path.clone()]);
            tab.record_iptc(
                path,
                Ok(&FilterValues {
                    keywords: keywords.into_iter().map(String::from).collect(),
                    ..Default::default()
                }),
            );
        }
        assert_eq!(
            tab.value_counts(Field::Camera, &files),
            [("Canon".into(), 2)]
        );
        assert_eq!(
            tab.value_counts(Field::Keywords, &files),
            [("ant".into(), 1), ("Bird".into(), 2), ("Zoo".into(), 1)]
        );
        assert!(tab.value_counts(Field::Iso, &files).is_empty());
        assert!(tab.value_counts(Field::FileName, &files).is_empty());
    }

    #[test]
    fn filter_counts_wait_for_all_needed_groups() {
        let files = [
            "read.jpg",
            "exif.jpg",
            "iptc.jpg",
            "failed.jpg",
            "exif-failed-iptc.jpg",
            "pending.jpg",
        ]
        .map(PathBuf::from);
        let mut tab = TabValues::default();
        for path in [&files[0], &files[1], &files[4]] {
            tab.record_exif(path, None);
            tab.record_xmp_capture(path, None);
        }
        for path in [&files[0], &files[2]] {
            record_title(&mut tab, path, "a title");
        }
        tab.mark_unreadable(&files[3..5]);

        let mut filter = Filter::default();
        filter.push(Row::new(Field::Camera, Condition::Is("Canon".into())).unwrap());
        assert_eq!(
            tab.filter_counts(&filter, &files),
            SearchCounts {
                done: 3,
                total: 6,
                unreadable: 0
            }
        );
        filter.push(Row::new(Field::Title, Condition::HasNo).unwrap());
        assert_eq!(
            tab.filter_counts(&filter, &files),
            SearchCounts {
                done: 2,
                total: 6,
                unreadable: 2
            }
        );

        filter.set_rows(vec![
            Row::new(Field::FileName, Condition::Contains("jpg".into())).unwrap(),
        ]);
        assert_eq!(
            tab.filter_counts(&filter, &files),
            SearchCounts {
                done: 6,
                total: 6,
                unreadable: 0
            }
        );

        filter.set_rows(Vec::new());
        filter.set_search("a title");
        assert_eq!(
            tab.filter_counts(&filter, &files),
            tab.search_counts(&files.to_vec())
        );
    }

    #[test]
    fn file_type_survives_a_failed_inspection() {
        for (path, kind) in [
            ("a.ARW", "RAW"),
            ("a.dng", "DNG"),
            ("a.JPG", "JPEG"),
            ("a.jpeg", "JPEG"),
            ("a.tif", "TIFF"),
            ("a.TIFF", "TIFF"),
        ] {
            assert_eq!(
                exif_values(Path::new(path), None),
                [(Field::FileType, Value::Text(kind.into()))]
            );
        }
        assert!(exif_values(Path::new("a.png"), None).is_empty());
    }

    #[test]
    fn camera_combines_trimmed_make_and_model() {
        for (make, model, want) in [
            (Some("Canon"), Some("Canon EOS R5"), Some("Canon EOS R5")),
            (Some(" Canon "), Some(" canon EOS "), Some("canon EOS")),
            (Some("SONY"), Some("ILCE-7RM5"), Some("SONY ILCE-7RM5")),
            (Some("  "), Some("X100V"), Some("X100V")),
            (Some("Fuji"), None, Some("Fuji")),
            (None, None, None),
        ] {
            let s = ExifSummary {
                make: make.map(String::from),
                model: model.map(String::from),
                ..Default::default()
            };
            let values = exif_values(Path::new("a"), Some(&s));
            assert_eq!(
                values,
                want.map(|v| (Field::Camera, Value::Text(v.into())))
                    .into_iter()
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn camera_includes_a_nonblank_serial_number_when_named() {
        for (make, model, serial, expected) in [
            (
                Some("FUJIFILM"),
                Some("X-T30"),
                "9BQ04387",
                Some("FUJIFILM X-T30 (9BQ04387)"),
            ),
            (
                Some("Canon"),
                Some("Canon EOS R5"),
                " 123 ",
                Some("Canon EOS R5 (123)"),
            ),
            (
                Some("Canon"),
                Some("Canon EOS R5"),
                "  ",
                Some("Canon EOS R5"),
            ),
            (None, None, "123", None),
        ] {
            let summary = ExifSummary {
                make: make.map(String::from),
                model: model.map(String::from),
                serial_number: Some(serial.to_owned()),
                ..Default::default()
            };
            assert_eq!(
                exif_values(Path::new("a"), Some(&summary)),
                expected
                    .map(|value| (Field::Camera, Value::Text(value.into())))
                    .into_iter()
                    .collect::<Vec<_>>(),
            );
        }
    }

    #[test]
    fn exif_summary_keeps_the_serial_number() {
        let info = rawstride_raw::ImageInfo {
            serial_number: Some("9BQ04387".to_owned()),
            ..Default::default()
        };
        assert_eq!(exif_summary(&info).serial_number, info.serial_number);
    }

    #[test]
    fn measurements_require_positive_finite_values() {
        let mut info = rawstride_raw::ImageInfo {
            lens: Some("  Zoom ".into()),
            f_number: Some(2.8),
            exposure_time: Some(rawstride_raw::ExposureTime { num: 1, den: 250 }),
            focal_length: Some(35.0),
            iso: Some(0),
            ..Default::default()
        };
        let values: HashMap<_, _> = exif_values(Path::new("a"), Some(&exif_summary(&info)))
            .into_iter()
            .collect();
        assert_eq!(values[&Field::Aperture], Value::Number(2.8));
        assert_eq!(values[&Field::FocalLength], Value::Number(35.0));
        assert_eq!(values[&Field::ExposureTime], Value::Number(0.004));
        assert_eq!(values[&Field::Lens], Value::Text("Zoom".into()));
        assert!(!values.contains_key(&Field::Iso));
        info.f_number = Some(f64::NAN);
        info.focal_length = Some(f64::INFINITY);
        info.lens = Some(" ".into());
        for (num, den) in [(0, 250), (1, 0)] {
            info.exposure_time = Some(rawstride_raw::ExposureTime { num, den });
            assert!(exif_values(Path::new("a"), Some(&exif_summary(&info))).is_empty());
        }
    }

    #[test]
    fn capture_dates_validate_calendar_and_clock() {
        let date = |text: &str| {
            let s = ExifSummary {
                date_time_original: Some(text.into()),
                ..Default::default()
            };
            exif_values(Path::new("a"), Some(&s))
                .into_iter()
                .find(|(f, _)| *f == Field::CaptureDate)
                .map(|(_, v)| v)
        };
        assert_eq!(
            date("2024:03:01 12:00:00"),
            Some(Value::Date(1_709_294_400))
        );
        assert_eq!(
            date("2024:03:01 12:01:00"),
            Some(Value::Date(1_709_294_460))
        );
        assert_eq!(date("1970:01:01 00:00:00"), Some(Value::Date(0)));
        assert_eq!(date("1969:12:31 23:59:59"), Some(Value::Date(-1)));
        for bad in [
            "2024:02:30 12:00:00",
            "0000:00:00 00:00:00",
            "1900:02:29 00:00:00",
            "2024:13:01 00:00:00",
            "2024:01:01 24:00:00",
            "2024:01:01 00:60:00",
            "2024:01:01 00:00:60",
        ] {
            assert_eq!(date(bad), None);
        }
    }

    #[test]
    fn iptc_preserves_list_fields_and_multiple_text_values() {
        let mut v = FilterValues {
            title: vec!["Title".into()],
            keywords: vec!["keyword".into()],
            ..Default::default()
        };
        assert_eq!(
            iptc_values(&v),
            [
                (Field::Title, Value::Text("Title".into())),
                (Field::Keywords, Value::List(v.keywords.clone()))
            ]
        );
        v.title.push("Other".into());
        assert!(iptc_values(&v).contains(&(Field::Title, Value::List(v.title.clone()))));
    }

    #[test]
    fn chunks_skip_ineligible_files_and_retry_failures_alone() {
        let paths: Vec<_> = (0..18)
            .rev()
            .map(|i| PathBuf::from(i.to_string()))
            .collect();
        let mut tab = TabValues::default();
        assert_eq!(tab.counts(Group::Iptc, &paths), (0, 18, 0));
        tab.mark_in_flight(&paths[..3].to_vec());
        assert!(tab.values(&paths[0]).is_some());
        tab.record_iptc(&paths[1], Ok(&FilterValues::default()));
        tab.record_iptc(&paths[2], Err("failed"));
        tab.mark_unreadable(&paths[3..4]);
        let pending = |path: &Path| path == paths[4];
        assert_eq!(tab.iptc_chunk(&paths, &pending), paths[2..3]);
        tab.mark_in_flight(&paths[2..3].to_vec());
        tab.record_iptc(&paths[2], Err("failed again"));
        assert_eq!(
            tab.iptc_chunk(&paths, &pending),
            paths[5..5 + FILTER_READ_CHUNK]
        );
        assert_eq!(tab.counts(Group::Iptc, &paths), (1, 18, 2));
        assert_eq!(tab.counts(Group::Exif, &paths), (0, 18, 0));
        tab.end_in_flight(&paths);
        tab.mark_in_flight(&paths[6..7].to_vec());
        tab.record_iptc(&paths[6], Err("failed"));
        let next = tab.iptc_chunk(&paths, &pending);
        assert_eq!(next.first(), paths.first());
        assert!(!next.contains(&paths[6]));
    }

    #[test]
    fn positions_keep_the_last_success_until_the_next_read_answers() {
        let paths = [PathBuf::from("a.jpg")].to_vec();
        let path = &paths[0];
        let mut tab = TabValues::default();
        assert_eq!(tab.position(path), ImagePosition::Unknown);
        tab.mark_in_flight(&paths);
        assert_eq!(tab.position(path), ImagePosition::Unknown);
        tab.forget_iptc(path);
        assert_eq!(tab.position(path), ImagePosition::Unknown);

        let position = |latitude, longitude| FilterValues {
            position: Some((latitude, longitude)),
            ..Default::default()
        };
        let at = ImagePosition::At {
            latitude: -90.0,
            longitude: 180.0,
        };
        tab.mark_in_flight(&paths);
        tab.record_iptc(path, Ok(&position(-90.0, 180.0)));
        assert_eq!(tab.position(path), at);
        tab.forget_iptc(path);
        assert_eq!(tab.position(path), at);
        tab.mark_in_flight(&paths);
        tab.record_iptc(path, Ok(&FilterValues::default()));
        assert_eq!(tab.position(path), ImagePosition::None);
        tab.forget_iptc(path);
        assert_eq!(tab.position(path), ImagePosition::None);
        let new = position(-33.5, 151.25);
        let new_at = ImagePosition::At {
            latitude: -33.5,
            longitude: 151.25,
        };
        tab.mark_in_flight(&paths);
        tab.record_iptc(path, Ok(&new));
        assert_eq!(tab.position(path), new_at);

        for (latitude, longitude) in [
            (90.1, 0.0),
            (0.0, -180.1),
            (f64::NAN, 0.0),
            (0.0, f64::INFINITY),
        ] {
            tab.forget_iptc(path);
            tab.mark_in_flight(&paths);
            tab.record_iptc(path, Ok(&new));
            assert_eq!(tab.position(path), new_at);
            tab.forget_iptc(path);
            tab.mark_in_flight(&paths);
            tab.record_iptc(path, Ok(&position(latitude, longitude)));
            assert_eq!(tab.position(path), ImagePosition::None);
        }
    }

    #[test]
    fn position_becomes_unreadable_on_the_second_failure_and_resets_after_forget() {
        let paths = [PathBuf::from("a.jpg")].to_vec();
        let path = &paths[0];
        let mut tab = TabValues::default();
        tab.mark_in_flight(&paths);
        tab.record_iptc(path, Err("failed"));
        assert_eq!(tab.position(path), ImagePosition::Unknown);
        tab.mark_in_flight(&paths);
        tab.record_iptc(path, Err("failed again"));
        assert_eq!(tab.position(path), ImagePosition::Unreadable);
        tab.forget_iptc(path);
        assert_eq!(tab.position(path), ImagePosition::Unknown);
    }

    #[test]
    fn only_known_entries_accept_catalog_positions_and_unreadable_resets_after_forget() {
        let path = Path::new("a.jpg");
        let mut tab = TabValues::default();
        let at = ImagePosition::At {
            latitude: -33.5,
            longitude: 151.25,
        };
        tab.set_known_position(path, at);
        assert!(tab.values(path).is_none());
        tab.record_exif(path, None);
        tab.set_known_position(path, at);
        assert_eq!(tab.position(path), ImagePosition::Unknown);

        tab.record_known(path, named_image(path));
        assert_eq!(tab.position(path), ImagePosition::Unknown);
        tab.set_known_position(path, at);
        assert_eq!(tab.position(path), at);
        tab.set_known_position(path, ImagePosition::Unreadable);
        assert_eq!(tab.position(path), ImagePosition::Unreadable);
        tab.forget_iptc(path);
        assert_eq!(tab.position(path), ImagePosition::Unknown);
    }

    fn record_title(tab: &mut TabValues, path: &Path, title: &str) {
        tab.mark_in_flight(&vec![path.to_path_buf()]);
        tab.record_iptc(
            path,
            Ok(&FilterValues {
                title: vec![title.into()],
                ..Default::default()
            }),
        );
    }

    #[test]
    fn successful_reread_replaces_the_kept_iptc() {
        let paths = [PathBuf::from("a.jpg")].to_vec();
        let path = &paths[0];
        let mut tab = TabValues::default();
        record_title(&mut tab, path, "old");
        tab.forget_iptc(path);
        assert_eq!(
            tab.values(path).unwrap().value(Field::Title),
            Some(&Value::Text("old".into()))
        );
        assert!(tab.iptc_chunk(&paths, &|_| true).is_empty());
        assert_eq!(tab.iptc_chunk(&paths, &|_| false), paths);
        record_title(&mut tab, path, "new");
        assert_eq!(
            tab.values(path).unwrap().value(Field::Title),
            Some(&Value::Text("new".into()))
        );
        assert!(tab.iptc_chunk(&paths, &|_| false).is_empty());
    }

    #[test]
    fn failed_reread_keeps_iptc_until_the_retry_fails() {
        let paths = [PathBuf::from("a.jpg"), PathBuf::from("b.jpg")].to_vec();
        let path = &paths[0];
        let mut tab = TabValues::default();
        record_title(&mut tab, path, "old");
        tab.forget_iptc(path);
        tab.mark_in_flight(&paths[..1].to_vec());
        tab.end_in_flight(&paths[..1]);
        assert_eq!(tab.iptc_chunk(&paths, &|_| false), paths);
        tab.mark_in_flight(&paths[..1].to_vec());
        tab.record_iptc(path, Err("failed"));
        assert_eq!(tab.entries[path].state, ReadState::FailedOnce);
        assert_eq!(
            tab.values(path).unwrap().value(Field::Title),
            Some(&Value::Text("old".into()))
        );
        assert_eq!(tab.iptc_chunk(&paths, &|_| false), paths[..1]);
        tab.mark_in_flight(&paths[..1].to_vec());
        tab.record_iptc(path, Err("failed again"));
        assert!(!tab.values(path).unwrap().is_read(Group::Iptc));
        assert_eq!(tab.values(path).unwrap().value(Field::Title), None);
        assert_eq!(tab.entries[path].state, ReadState::Unreadable);
        assert!(!tab.entries[path].reread);
        assert_eq!(tab.iptc_chunk(&paths, &|_| false), paths[1..]);
    }

    #[test]
    fn stopped_worker_drops_kept_iptc_and_preserves_exif() {
        let paths = [PathBuf::from("a.jpg")].to_vec();
        let path = &paths[0];
        let mut tab = TabValues::default();
        tab.record_exif(path, None);
        tab.record_xmp_capture(path, None);
        record_title(&mut tab, path, "old");
        tab.forget_iptc(path);
        tab.mark_unreadable(&paths);
        let image = tab.values(path).unwrap();
        assert!(!image.is_read(Group::Iptc));
        assert_eq!(
            image.value(Field::FileType),
            Some(&Value::Text("JPEG".into()))
        );
        assert_eq!(tab.entries[path].state, ReadState::Unreadable);
        assert!(!tab.entries[path].reread);
    }

    #[test]
    fn forgetting_unread_iptc_leaves_it_unread_and_eligible() {
        let paths = [PathBuf::from("a.jpg")].to_vec();
        let path = &paths[0];
        let mut tab = TabValues::default();
        tab.mark_in_flight(&paths);
        tab.forget_iptc(path);
        assert!(!tab.values(path).unwrap().is_read(Group::Iptc));
        assert!(!tab.entries[path].reread);
        assert_eq!(tab.iptc_chunk(&paths, &|_| false), paths);
    }

    #[test]
    fn search_counts_include_reads_rereads_and_final_failures() {
        let paths = ["a.jpg", "b.jpg", "c.jpg", "d.jpg", "e.jpg"]
            .map(PathBuf::from)
            .to_vec();
        let mut tab = TabValues::default();
        record_title(&mut tab, &paths[0], "read");
        record_title(&mut tab, &paths[2], "reread");
        tab.forget_iptc(&paths[2]);
        tab.mark_in_flight(&paths[3..4].to_vec());
        tab.record_iptc(&paths[3], Err("failed"));
        tab.mark_unreadable(&paths[4..]);
        assert_eq!(
            tab.search_counts(&paths),
            SearchCounts {
                done: 3,
                total: 5,
                unreadable: 1
            }
        );
    }

    #[test]
    fn stale_answers_and_listing_changes_preserve_group_state() {
        let paths = [PathBuf::from("first.jpg"), PathBuf::from("second.jpg")].to_vec();
        let mut tab = TabValues::default();
        tab.mark_in_flight(&paths);
        tab.clear();
        tab.record_iptc(&paths[0], Ok(&FilterValues::default()));
        assert!(tab.values(&paths[0]).is_none());
        tab.record_exif(&paths[0], None);
        tab.record_xmp_capture(&paths[0], None);
        tab.mark_in_flight(&paths);
        tab.record_iptc(
            &paths[0],
            Ok(&FilterValues {
                title: vec!["old".into()],
                ..Default::default()
            }),
        );
        assert_eq!(tab.counts(Group::Iptc, &paths), (1, 2, 0));
        tab.forget_iptc(&paths[0]);
        assert_eq!(tab.iptc_chunk(&paths, &|_| false), paths[..1]);
        let image = tab.values(&paths[0]).unwrap();
        assert_eq!(
            image.value(Field::FileType),
            Some(&Value::Text("JPEG".into()))
        );
        assert!(image.is_read(Group::Iptc));
        assert_eq!(image.value(Field::Title), Some(&Value::Text("old".into())));
        assert_eq!(tab.exif_wanted(&paths), paths[1..]);
        tab.retain(&paths[..1].to_vec());
        assert!(tab.values(&paths[1]).is_none());
        tab.clear();
        assert_eq!(tab, TabValues::default());
    }

    #[test]
    fn exif_waits_for_both_reads_in_either_order() {
        let files = [PathBuf::from("a.jpg")];
        let path = &files[0];
        let embedded = "2026:11:30 10:00:00";
        let corrected = "2026:11:29 11:00:00";
        let summary = ExifSummary {
            model: Some("Camera".into()),
            lens: Some("Lens".into()),
            focal_length: Some(35.0),
            f_number: Some(2.8),
            iso: Some(400),
            exposure_time: Some((1, 125)),
            date_time_original: Some(embedded.into()),
            ..Default::default()
        };
        for xmp_first in [false, true] {
            let mut tab = TabValues::default();
            if xmp_first {
                tab.record_xmp_capture(path, CaptureTime::parse(corrected));
                assert_eq!(tab.exif_wanted(&files), files);
            } else {
                tab.record_exif(path, Some(&summary));
                assert!(tab.exif_wanted(&files).is_empty());
            }
            assert!(!tab.values(path).unwrap().is_read(Group::Exif));
            assert_eq!(tab.values(path).unwrap().value(Field::CaptureDate), None);
            let expected = if xmp_first {
                tab.record_exif(path, Some(&summary));
                corrected
            } else {
                tab.record_xmp_capture(path, None);
                embedded
            };
            let image = tab.values(path).unwrap();
            assert!(image.is_read(Group::Exif));
            assert_eq!(
                image.value(Field::CaptureDate),
                Some(&Value::Date(capture_seconds(expected).unwrap()))
            );
            assert_eq!(
                image.value(Field::Camera),
                Some(&Value::Text("Camera".into()))
            );
            assert_eq!(image.value(Field::Iso), Some(&Value::Number(400.0)));
            assert_eq!(image.value(Field::Lens), Some(&Value::Text("Lens".into())));
            assert_eq!(image.value(Field::FocalLength), Some(&Value::Number(35.0)));
            assert_eq!(image.value(Field::Aperture), Some(&Value::Number(2.8)));
            assert_eq!(
                image.value(Field::ExposureTime),
                Some(&Value::Number(1.0 / 125.0))
            );
            assert_eq!(
                image.value(Field::FileType),
                Some(&Value::Text("JPEG".into()))
            );
        }
    }

    #[test]
    fn a_capture_write_updates_only_the_capture_date_of_known_entries_with_exif() {
        let dated = Path::new("dated.jpg");
        let undated = Path::new("undated.jpg");
        let unread = Path::new("unread.jpg");
        let folder_file = Path::new("folder.jpg");
        let mut tab = TabValues::default();
        let make_values = |path: &Path, date| {
            let mut image = named_image(path);
            let mut exif = vec![
                (Field::Camera, Value::Text("Camera".into())),
                (Field::Lens, Value::Text("Lens".into())),
            ];
            if let Some(date) = date {
                exif.push((Field::CaptureDate, Value::Date(date)));
            }
            image.set_exif(exif);
            image.set_iptc(vec![(Field::Title, Value::Text("Title".into()))]);
            image
        };
        tab.record_known(dated, make_values(dated, Some(10)));
        tab.record_known(undated, make_values(undated, None));
        tab.record_known(unread, named_image(unread));
        tab.record_exif(folder_file, None);
        tab.record_xmp_capture(folder_file, None);
        let folder_before = tab.values(folder_file).unwrap().clone();

        let time = CaptureTime::parse("2024:04:15 10:00:00").unwrap();
        let seconds = capture_seconds(time.as_str()).unwrap();
        for path in [dated, undated, unread, folder_file] {
            tab.set_known_capture(path, &time);
        }

        for path in [dated, undated] {
            assert_eq!(tab.values(path), Some(&make_values(path, Some(seconds))));
        }
        assert_eq!(tab.values(unread), Some(&named_image(unread)));
        assert_eq!(tab.values(folder_file), Some(&folder_before));
    }

    #[test]
    fn a_later_xmp_read_updates_capture_date_immediately() {
        let path = Path::new("a.jpg");
        let mut tab = TabValues::default();
        let embedded = "2026:11:30 10:00:00";
        let corrected = "2026:11:29 11:00:00";
        let summary = ExifSummary {
            date_time_original: Some(embedded.into()),
            ..Default::default()
        };
        tab.record_exif(path, Some(&summary));
        for (xmp, expected) in [
            (None, embedded),
            (CaptureTime::parse(corrected), corrected),
            (None, embedded),
        ] {
            tab.record_xmp_capture(path, xmp);
            let image = tab.values(path).unwrap();
            assert!(image.is_read(Group::Exif));
            assert_eq!(
                image.value(Field::CaptureDate),
                Some(&Value::Date(capture_seconds(expected).unwrap()))
            );
        }
    }
}
