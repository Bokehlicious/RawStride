//! The inspector's Info section (ADR 0017 §2.1, U2, T110): an Exif summary of the current image,
//! read with `rawstride_raw::inspect` (no ExifTool, U2-Q1) on a thread of its own, with the rules of
//! T103: a read is asked for only while the section is shown and after the image has been the
//! current one for 200 ms; at most one read is in flight; the newest image is asked for when it
//! comes back; a result for another image is dropped. After a capture-time write of a file
//! (ADR 0020 C5, T391) the file is read again, and a read of it in flight when the write was
//! answered is out of date and dropped. The rows are made by pure functions from
//! `rawstride_raw::ImageInfo` and the XMP capture time (U2-Q2, ADR 0023 A3, ADR 0020 C1 and C2).

use rawstride::FileRequests;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use rawstride_metadata::date::capture_time_corrected;
use rawstride_raw::{ImageInfo, SUPPORTED_EXTENSIONS};

use crate::inspector_text::{ExifLabel, ExifValue, InspectorText, exif_value_text, inspector_text};

/// How long an image must have been the current one before the inspector asks for its Exif
/// summary or its metadata, so moving quickly with the arrow keys queues nothing (T103, T110).
pub(crate) const INSPECTOR_READ_DELAY: Duration = Duration::from_millis(200);
/// How often a frame is asked for while a read of the inspector is in flight or waits.
pub(crate) const INSPECTOR_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// One row of the Exif summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExifRow {
    pub label: ExifLabel,
    pub value: String,
    pub tooltip: Option<String>,
}

/// The rows of the Exif summary in display order (U2-Q2, ADR 0023 A3, ADR 0020 C1 and C2).
/// Taken prefers the XMP capture time. Empty when there are no values (`InspectorText::NoExif`).
pub(crate) fn exif_rows(info: &ImageInfo, xmp_taken: Option<&str>) -> Vec<ExifRow> {
    let mut rows = Vec::new();
    let mut push = |label, value: Option<String>| {
        if let Some(value) = value {
            rows.push(ExifRow {
                label,
                value,
                tooltip: None,
            });
        }
    };
    push(
        ExifLabel::Camera,
        camera_text(info.make.as_deref(), info.model.as_deref()),
    );
    push(
        ExifLabel::SerialNumber,
        text_value(info.serial_number.as_deref()),
    );
    push(ExifLabel::Lens, text_value(info.lens.as_deref()));
    push(
        ExifLabel::FocalLength,
        positive(info.focal_length)
            .map(|mm| exif_value_text(&ExifValue::FocalLength(one_decimal(mm)))),
    );
    push(
        ExifLabel::Aperture,
        positive(info.f_number)
            .map(|number| exif_value_text(&ExifValue::Aperture(one_decimal(number)))),
    );
    push(
        ExifLabel::ExposureTime,
        info.exposure_time
            .filter(|time| time.num != 0 && time.den != 0)
            // The rounding of `ExposureTime`'s `Display` in `rawstride-raw`, with its decimal point.
            .map(|time| time.to_string()),
    );
    push(
        ExifLabel::Iso,
        info.iso
            .filter(|iso| *iso > 0)
            .map(|iso| exif_value_text(&ExifValue::Iso(iso))),
    );
    push(
        ExifLabel::ExposureCompensation,
        info.exposure_bias
            .filter(|bias| bias.is_finite())
            .map(exposure_compensation_text),
    );
    rows.extend(taken_row(info.date_time_original.as_deref(), xmp_taken));
    if let Some((width, height)) = info.width.zip(info.height)
        && width > 0
        && height > 0
    {
        rows.push(ExifRow {
            label: ExifLabel::ImageSize,
            value: exif_value_text(&ExifValue::ImageSize { width, height }),
            tooltip: None,
        });
    }
    rows
}

/// A text value without surrounding spaces or NUL padding; `None` when nothing is left.
fn text_value(value: Option<&str>) -> Option<String> {
    let value = value?.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    (!value.is_empty()).then(|| value.to_owned())
}

/// The camera: the model alone when it already begins with the make (case-insensitive), else the
/// make and the model; either alone when the other is missing.
fn camera_text(make: Option<&str>, model: Option<&str>) -> Option<String> {
    match (text_value(make), text_value(model)) {
        (Some(make), Some(model)) => {
            if model.to_lowercase().starts_with(&make.to_lowercase()) {
                Some(model)
            } else {
                Some(exif_value_text(&ExifValue::Camera { make, model }))
            }
        }
        (Some(make), None) => Some(make),
        (None, model) => model,
    }
}

/// A finite value above zero.
fn positive(value: Option<f64>) -> Option<f64> {
    value.filter(|value| value.is_finite() && *value > 0.0)
}

/// At most one decimal, `.0` dropped, with a decimal point: 35 → "35", 24.5 → "24.5",
/// 2.8 → "2.8".
fn one_decimal(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").unwrap_or(&text).to_owned()
}

/// Exposure compensation in EV, with a sign only when the rounded magnitude is nonzero.
fn exposure_compensation_text(bias: f64) -> String {
    let mut value = one_decimal(bias.abs());
    if value != "0" {
        value.insert(0, if bias.is_sign_negative() { '-' } else { '+' });
    }
    exif_value_text(&ExifValue::ExposureCompensation(value))
}

/// Taken uses XMP when available and shows the camera time when the two differ (ADR 0020 C2).
fn taken_row(embedded: Option<&str>, xmp_taken: Option<&str>) -> Option<ExifRow> {
    if let Some(xmp) = xmp_taken
        && capture_time_corrected(xmp, embedded)
        && let Some([year, month, day, time]) = taken_parts(xmp)
        && let Some([camera_year, camera_month, camera_day, camera_time]) =
            embedded.and_then(taken_parts)
    {
        return Some(ExifRow {
            label: ExifLabel::Taken,
            value: exif_value_text(&ExifValue::TakenCorrected {
                year,
                month,
                day,
                time,
            }),
            tooltip: Some(exif_value_text(&ExifValue::CameraTime {
                year: camera_year,
                month: camera_month,
                day: camera_day,
                time: camera_time,
            })),
        });
    }
    Some(ExifRow {
        label: ExifLabel::Taken,
        value: taken_text(xmp_taken.or(embedded)?)?,
        tooltip: None,
    })
}

/// The four display parts of an Exif timestamp, ignoring surrounding padding.
fn taken_parts(stored: &str) -> Option<[String; 4]> {
    let trimmed = stored.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    let bytes = trimmed.as_bytes();
    let well_formed = bytes.len() == 19
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 | 13 | 16 => *byte == b':',
            10 => *byte == b' ',
            _ => byte.is_ascii_digit(),
        });
    if !well_formed {
        return None;
    }
    Some([
        trimmed.get(0..4)?.to_owned(),
        trimmed.get(5..7)?.to_owned(),
        trimmed.get(8..10)?.to_owned(),
        trimmed.get(11..19)?.to_owned(),
    ])
}

/// DateTimeOriginal as `2026-10-30 14:03:12`; a value that is not `YYYY:MM:DD HH:MM:SS` is shown
/// as stored. `None` when it is empty.
fn taken_text(stored: &str) -> Option<String> {
    let Some([year, month, day, time]) = taken_parts(stored) else {
        let trimmed = stored.trim_matches(|c: char| c.is_whitespace() || c == '\0');
        return (!trimmed.is_empty()).then(|| stored.to_owned());
    };
    Some(exif_value_text(&ExifValue::Taken {
        year,
        month,
        day,
        time,
    }))
}

/// Whether `rawstride-raw` reads the file kind: every kind RawStride lists (`SUPPORTED_EXTENSIONS`).
fn exif_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            SUPPORTED_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
        })
}

/// The answer of one Exif read.
#[derive(Debug)]
pub(crate) struct ExifRead {
    pub path: PathBuf,
    /// `rawstride_raw::inspect`'s error as text on failure.
    pub result: Result<ImageInfo, String>,
}

/// The reader has stopped: no read can be asked for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ReaderStopped;

/// The Exif reader as the inspector uses it, so the tests use a fake (as `MetadataSubmit`).
pub(crate) trait ExifSubmit {
    /// Asks for the Exif summary of one image.
    fn read_exif(&mut self, image: PathBuf) -> Result<(), ReaderStopped>;

    fn try_recv(&mut self) -> Result<ExifRead, TryRecvError>;
}

/// The Exif reader: one thread it owns, which reads one image at a time with `rawstride_raw::inspect`.
/// The thread ends when the reader is dropped.
pub(crate) struct ExifReader {
    requests: FileRequests<()>,
    results: Receiver<ExifRead>,
}

impl ExifReader {
    /// Starts the thread. When it cannot be started, every read fails with `ReaderStopped`
    /// (the inspector then shows `InspectorText::ReaderStopped`); RawStride still runs.
    pub fn start() -> Self {
        Self::start_with(rawstride_raw::inspect)
    }

    fn start_with(
        inspect: impl Fn(&Path) -> rawstride_raw::Result<rawstride_raw::ImageInfo> + Send + 'static,
    ) -> Self {
        let (requests, results) = FileRequests::start("pw-exif-reader", move |path, ()| {
            let result = inspect(&path).map_err(|error| error.to_string());
            ExifRead { path, result }
        });
        Self { requests, results }
    }

    /// Defer reads under this folder without waiting for a running read.
    #[allow(dead_code)] // FO4a task 4 uses this.
    pub fn hold_folder(&self, folder: &Path) {
        self.requests.hold_folder(folder);
    }

    /// Whether a read in the held folder is still running.
    #[allow(dead_code)] // FO4a task 4 uses this.
    pub fn folder_busy(&self) -> bool {
        self.requests.folder_busy()
    }

    /// Resume deferred reads.
    #[allow(dead_code)] // FO4a task 4 uses this.
    pub fn end_folder_hold(&self) {
        self.requests.end_folder_hold();
    }
}

impl ExifSubmit for ExifReader {
    fn read_exif(&mut self, image: PathBuf) -> Result<(), ReaderStopped> {
        self.requests
            .send(image, ())
            .then_some(())
            .ok_or(ReaderStopped)
    }

    fn try_recv(&mut self) -> Result<ExifRead, TryRecvError> {
        self.results.try_recv()
    }
}

/// What the Info section shows for its image.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ExifShown<'a> {
    /// No result yet: the read waits for `INSPECTOR_READ_DELAY`, is in flight or not yet sent.
    Loading,
    /// The read failed; the reason.
    Error(&'a str),
    /// The rows; empty for a file without any of the values, or a kind `rawstride-raw` does not read.
    Rows(&'a [ExifRow]),
}

/// The text of the Info section when it shows no rows: loading, an error or no values. `None`
/// when there are rows.
pub(crate) fn exif_state_text(shown: &ExifShown<'_>) -> Option<String> {
    match shown {
        ExifShown::Loading => Some(inspector_text(&InspectorText::ExifLoading)),
        ExifShown::Error(reason) => Some(inspector_text(&InspectorText::ExifError(
            (*reason).to_owned(),
        ))),
        ExifShown::Rows([]) => Some(inspector_text(&InspectorText::NoExif)),
        ExifShown::Rows(_) => None,
    }
}

/// The one read in flight.
#[derive(Debug)]
struct InFlight {
    /// The image it was asked for (absolute).
    path: PathBuf,
    /// A write of `path` was answered after the read was sent (T391): its answer is dropped.
    out_of_date: bool,
}

/// The Exif summary of the inspector's one image (T110).
#[derive(Default)]
pub(crate) struct ExifInspector {
    /// The current image (absolute, a kind `rawstride-raw` reads) and when it became the current one.
    image: Option<(PathBuf, Instant)>,
    /// The rows of `image`, or why they could not be read, once a result has come back. After a
    /// write of `image` (`written`) they stay until the new read is back.
    result: Option<Result<Vec<ExifRow>, String>>,
    /// The successful Exif read, kept so the rows can follow the XMP capture time; `None` after a
    /// write of `image` until it has been read again, so no rows are built from the old read.
    info: Option<ImageInfo>,
    /// The XMP capture time of `image`, once the folder read has given one (ADR 0020 C2).
    xmp_taken: Option<String>,
    /// `image` must be read: it is new, or its file was written (`written`).
    needs_read: bool,
    /// The read in flight, for whichever image it was asked for, and whether it is out of date.
    in_flight: Option<InFlight>,
}

impl ExifInspector {
    fn is_image(&self, path: &Path) -> bool {
        self.image.as_ref().is_some_and(|(image, _)| image == path)
    }

    /// Called every frame with the current image (absolute path) and whether the Info section is
    /// shown (the right column and the section open). Takes the results that came back, then asks
    /// for the image's summary when it is shown, no read is in flight and the image has been the
    /// current one for `INSPECTOR_READ_DELAY`. Returns how soon a frame is needed to go on (the
    /// rest of the delay, or a read in flight), if at all; at once (`Duration::ZERO`) when the
    /// shown section changed in this call (the image's result came back, or the reader stopped),
    /// since the section was drawn earlier in the frame and would otherwise wait for the next
    /// input (found with the Histogram section, T144).
    pub fn request(
        &mut self,
        image: Option<&Path>,
        shown: bool,
        now: Instant,
        reader: &mut impl ExifSubmit,
    ) -> Option<Duration> {
        let arrived = self.drain(reader);
        let wait = self.ask(image, shown, now, reader);
        if shown && arrived {
            Some(Duration::ZERO)
        } else {
            wait
        }
    }

    /// Updates the current image's XMP capture time and tells whether the shown rows changed.
    pub fn set_xmp_taken(&mut self, value: Option<&str>) -> bool {
        if self.xmp_taken.as_deref() == value {
            return false;
        }
        self.xmp_taken = value.map(str::to_owned);
        let (Some(info), Some(Ok(rows))) = (&self.info, &mut self.result) else {
            return false;
        };
        let updated = exif_rows(info, value);
        if *rows == updated {
            return false;
        }
        *rows = updated;
        true
    }

    /// RawStride has answered a write of `path` (absolute) that may have changed its embedded
    /// capture time (ADR 0020 C5-Q8, T391). The current image is read again by the rules of
    /// [`Self::request`]; what it shows stays until that read is back. A read of `path` in flight
    /// is out of date: its answer is dropped. Any other path changes nothing.
    pub fn written(&mut self, path: &Path) {
        if self.is_image(path) {
            self.info = None;
            self.needs_read = true;
        }
        if let Some(read) = &mut self.in_flight
            && read.path == path
        {
            read.out_of_date = true;
        }
    }

    /// The part of [`Self::request`] after the results are taken: follows the image and asks
    /// for its read when it is due.
    fn ask(
        &mut self,
        image: Option<&Path>,
        shown: bool,
        now: Instant,
        reader: &mut impl ExifSubmit,
    ) -> Option<Duration> {
        let image = image.filter(|path| exif_supported(path));
        if self.image.as_ref().map(|(path, _)| path.as_path()) != image {
            self.image = image.map(|path| (path.to_path_buf(), now));
            self.result = None;
            self.info = None;
            self.xmp_taken = None;
            self.needs_read = image.is_some();
        }
        if !shown {
            return None;
        }
        if self.in_flight.is_some() {
            return Some(INSPECTOR_POLL_INTERVAL);
        }
        if !self.needs_read {
            return None;
        }
        let (path, since) = self.image.clone()?;
        let waited = now.saturating_duration_since(since);
        if waited < INSPECTOR_READ_DELAY {
            return Some(INSPECTOR_READ_DELAY - waited);
        }
        self.needs_read = false;
        match reader.read_exif(path.clone()) {
            Ok(()) => {
                self.in_flight = Some(InFlight {
                    path,
                    out_of_date: false,
                });
                Some(INSPECTOR_POLL_INTERVAL)
            }
            Err(ReaderStopped) => {
                self.result = Some(Err(inspector_text(&InspectorText::ReaderStopped)));
                Some(Duration::ZERO)
            }
        }
    }

    /// Takes every result that came back; a result for another image, or an out-of-date one (its
    /// file was written while it was read, T391), is dropped and leaves `needs_read` as it is. A
    /// stopped reader fails the read in flight, out of date or not. Returns whether the current
    /// image's section changed (its result came back, or the reader stopped while reading).
    fn drain(&mut self, reader: &mut impl ExifSubmit) -> bool {
        let mut changed = false;
        loop {
            match reader.try_recv() {
                Ok(ExifRead { path, result }) => {
                    let out_of_date = self
                        .in_flight
                        .take()
                        .is_some_and(|read| read.out_of_date && read.path == path);
                    if !out_of_date && self.is_image(&path) {
                        self.result = Some(match result {
                            Ok(info) => {
                                let rows = exif_rows(&info, self.xmp_taken.as_deref());
                                self.info = Some(info);
                                Ok(rows)
                            }
                            Err(error) => {
                                self.info = None;
                                Err(error)
                            }
                        });
                        self.needs_read = false;
                        changed = true;
                    }
                }
                Err(TryRecvError::Empty) => return changed,
                Err(TryRecvError::Disconnected) => {
                    if self.in_flight.take().is_some() && self.image.is_some() {
                        self.result = Some(Err(inspector_text(&InspectorText::ReaderStopped)));
                        self.needs_read = false;
                        changed = true;
                    }
                    return changed;
                }
            }
        }
    }

    /// A folder was loaded (`files`, absolute): another folder empties the summary; the same
    /// folder loaded again (a switch between the contact sheet and the loupe) keeps it. A read in
    /// flight stays in flight, so a second one is not sent before it is back.
    pub fn folder_loaded(&mut self, files: &[PathBuf]) {
        if !files.iter().any(|path| self.is_image(path)) {
            self.empty();
        }
    }

    /// "Reload Folder" (ADR 0026 §3.1, T241): empties the summary as `folder_loaded` does for
    /// another folder, so a file changed by another program is read anew. A read in flight stays
    /// in flight, as there.
    pub fn folder_reloaded(&mut self) {
        self.empty();
    }

    /// Empties the summary; a read in flight stays in flight, and out of date if it was.
    fn empty(&mut self) {
        *self = Self {
            in_flight: self.in_flight.take(),
            ..Self::default()
        };
    }

    /// What the Info section shows for `image` (absolute path).
    pub fn shown(&self, image: &Path) -> ExifShown<'_> {
        if !exif_supported(image) {
            return ExifShown::Rows(&[]);
        }
        if !self.is_image(image) {
            return ExifShown::Loading;
        }
        match &self.result {
            None => ExifShown::Loading,
            Some(Ok(rows)) => ExifShown::Rows(rows),
            Some(Err(error)) => ExifShown::Error(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rawstride_raw::ExposureTime;
    use std::collections::VecDeque;

    const EMBEDDED_TAKEN: &str = "2026:10:30 14:03:12";
    const CORRECTED_TAKEN: &str = "2026:10:30 15:03:12";

    fn info() -> ImageInfo {
        ImageInfo {
            make: Some("SONY".to_owned()),
            model: Some("ILCE-7RM5".to_owned()),
            serial_number: Some("1234567".to_owned()),
            lens: Some("FE 24-70mm F2.8 GM II".to_owned()),
            focal_length: Some(35.0),
            f_number: Some(2.8),
            exposure_time: Some(ExposureTime { num: 1, den: 250 }),
            iso: Some(400),
            exposure_bias: Some(0.0),
            date_time_original: Some(EMBEDDED_TAKEN.to_owned()),
            width: Some(8672),
            height: Some(5784),
            ..ImageInfo::default()
        }
    }

    fn row(label: ExifLabel, value: &str) -> ExifRow {
        ExifRow {
            label,
            value: value.to_owned(),
            tooltip: None,
        }
    }

    fn value_of(info: &ImageInfo, label: ExifLabel) -> Option<String> {
        exif_rows(info, None)
            .into_iter()
            .find(|row| row.label == label)
            .map(|row| row.value)
    }

    #[test]
    fn every_row_in_order() {
        assert_eq!(
            exif_rows(&info(), None),
            [
                row(ExifLabel::Camera, "SONY ILCE-7RM5"),
                row(ExifLabel::SerialNumber, "1234567"),
                row(ExifLabel::Lens, "FE 24-70mm F2.8 GM II"),
                row(ExifLabel::FocalLength, "35 mm"),
                row(ExifLabel::Aperture, "f/2.8"),
                row(ExifLabel::ExposureTime, "1/250 s"),
                row(ExifLabel::Iso, "ISO 400"),
                row(ExifLabel::ExposureCompensation, "0 EV"),
                row(ExifLabel::Taken, "2026-10-30 14:03:12"),
                row(ExifLabel::ImageSize, "8672 × 5784"),
            ]
        );
    }

    fn corrected_taken_row() -> ExifRow {
        ExifRow {
            label: ExifLabel::Taken,
            value: "2026-10-30 15:03:12 (corrected)".to_owned(),
            tooltip: Some("Camera time: 2026-10-30 14:03:12".to_owned()),
        }
    }

    fn taken_only() -> ImageInfo {
        ImageInfo {
            date_time_original: Some(EMBEDDED_TAKEN.to_owned()),
            ..ImageInfo::default()
        }
    }

    #[test]
    fn xmp_time_equal_to_the_embedded_second_has_no_correction() {
        let xmp = rawstride_metadata::date::XmpCaptureTime::parse("2026:10:30 14:03:12.345+01:00")
            .expect("valid XMP timestamp");
        assert_eq!(
            exif_rows(&taken_only(), Some(&xmp.local)),
            [row(ExifLabel::Taken, "2026-10-30 14:03:12")]
        );
    }

    #[test]
    fn a_different_xmp_time_corrects_only_the_taken_row() {
        let rows = exif_rows(&info(), Some(CORRECTED_TAKEN));
        let mut expected = exif_rows(&info(), None);
        let taken = expected
            .iter_mut()
            .find(|row| row.label == ExifLabel::Taken)
            .expect("embedded Taken row");
        *taken = corrected_taken_row();
        assert_eq!(rows, expected);
    }

    #[test]
    fn xmp_time_alone_shows_one_taken_row_without_a_correction() {
        assert_eq!(
            exif_rows(&ImageInfo::default(), Some(CORRECTED_TAKEN)),
            [row(ExifLabel::Taken, "2026-10-30 15:03:12")]
        );
    }

    #[test]
    fn missing_serial_number_has_no_row() {
        let image = ImageInfo {
            serial_number: None,
            ..info()
        };
        assert_eq!(value_of(&image, ExifLabel::SerialNumber), None);
    }

    #[test]
    fn exposure_compensation_sign_follows_the_rounded_value() {
        for (bias, expected) in [
            (0.7, "+0.7 EV"),
            (-1.3, "-1.3 EV"),
            (0.0, "0 EV"),
            (-0.0, "0 EV"),
            (1.0 / 3.0, "+0.3 EV"),
            (-0.04, "0 EV"),
            (0.04, "0 EV"),
            (2.0, "+2 EV"),
            (0.25, "+0.2 EV"),
            (-0.25, "-0.2 EV"),
        ] {
            let image = ImageInfo {
                exposure_bias: Some(bias),
                ..info()
            };
            assert_eq!(
                value_of(&image, ExifLabel::ExposureCompensation).as_deref(),
                Some(expected),
                "{bias:?}"
            );
        }
    }

    #[test]
    fn missing_or_non_finite_exposure_compensation_has_no_row() {
        for exposure_bias in [
            None,
            Some(f64::NAN),
            Some(f64::INFINITY),
            Some(f64::NEG_INFINITY),
        ] {
            let image = ImageInfo {
                exposure_bias,
                ..info()
            };
            assert_eq!(value_of(&image, ExifLabel::ExposureCompensation), None);
        }
    }

    #[test]
    fn image_size_requires_both_dimensions_and_ignores_orientation() {
        for (width, height, expected) in [
            (Some(9600), Some(6376), Some("9600 × 6376")),
            (None, Some(6376), None),
            (Some(9600), None, None),
            (Some(0), Some(6376), None),
            (Some(9600), Some(0), None),
        ] {
            let image = ImageInfo {
                width,
                height,
                orientation: 8,
                ..info()
            };
            assert_eq!(value_of(&image, ExifLabel::ImageSize).as_deref(), expected);
        }
    }

    #[test]
    fn the_make_is_left_out_when_the_model_begins_with_it() {
        let camera = |make: &str, model: &str| {
            value_of(
                &ImageInfo {
                    make: Some(make.to_owned()),
                    model: Some(model.to_owned()),
                    ..ImageInfo::default()
                },
                ExifLabel::Camera,
            )
        };
        // Kept when the model does not begin with it.
        assert_eq!(
            camera("SONY", "ILCE-7RM5").as_deref(),
            Some("SONY ILCE-7RM5")
        );
        assert_eq!(
            camera("Panasonic", "DC-S5M2").as_deref(),
            Some("Panasonic DC-S5M2")
        );
        // Left out, case-insensitive.
        assert_eq!(
            camera("NIKON CORPORATION", "NIKON Z 8").as_deref(),
            Some("NIKON CORPORATION NIKON Z 8"),
            "the whole make must begin the model"
        );
        assert_eq!(
            camera("Canon", "Canon EOS R5").as_deref(),
            Some("Canon EOS R5")
        );
        assert_eq!(
            camera("SONY", "Sony ILCE-7RM5").as_deref(),
            Some("Sony ILCE-7RM5")
        );
        // Either alone.
        let only_make = ImageInfo {
            make: Some("SONY".to_owned()),
            ..ImageInfo::default()
        };
        assert_eq!(
            value_of(&only_make, ExifLabel::Camera).as_deref(),
            Some("SONY")
        );
        let only_model = ImageInfo {
            model: Some("ILCE-7RM5".to_owned()),
            ..ImageInfo::default()
        };
        assert_eq!(
            value_of(&only_model, ExifLabel::Camera).as_deref(),
            Some("ILCE-7RM5")
        );
    }

    #[test]
    fn focal_length_and_aperture_have_a_decimal_point_and_at_most_one_decimal() {
        let with = |focal_length: f64, f_number: f64| ImageInfo {
            focal_length: Some(focal_length),
            f_number: Some(f_number),
            ..ImageInfo::default()
        };
        let shown = |info: &ImageInfo| {
            (
                value_of(info, ExifLabel::FocalLength),
                value_of(info, ExifLabel::Aperture),
            )
        };
        assert_eq!(
            shown(&with(35.0, 8.0)),
            (Some("35 mm".to_owned()), Some("f/8".to_owned()))
        );
        assert_eq!(
            shown(&with(24.5, 2.8)),
            (Some("24.5 mm".to_owned()), Some("f/2.8".to_owned()))
        );
        assert_eq!(
            shown(&with(70.04, 5.6)),
            (Some("70 mm".to_owned()), Some("f/5.6".to_owned()))
        );
        assert_eq!(
            shown(&with(18.66, 1.4)),
            (Some("18.7 mm".to_owned()), Some("f/1.4".to_owned()))
        );
    }

    #[test]
    fn exposure_time_follows_pw_raw_with_a_decimal_point() {
        let time = |num, den| {
            value_of(
                &ImageInfo {
                    exposure_time: Some(ExposureTime { num, den }),
                    ..ImageInfo::default()
                },
                ExifLabel::ExposureTime,
            )
        };
        assert_eq!(time(1, 250).as_deref(), Some("1/250 s"));
        assert_eq!(time(1, 2).as_deref(), Some("0.5 s"));
        assert_eq!(time(2, 1).as_deref(), Some("2 s"));
        assert_eq!(time(13, 10).as_deref(), Some("1.3 s"));
        // rawstride-raw's "?" for a zero value is no value.
        assert_eq!(time(0, 1), None);
        assert_eq!(time(1, 0), None);
    }

    /// English numbers (T117): focal length, aperture and exposure time have a decimal point and
    /// never a decimal comma.
    #[test]
    fn focal_length_aperture_and_exposure_time_have_a_decimal_point() {
        let info = ImageInfo {
            focal_length: Some(24.5),
            f_number: Some(2.8),
            exposure_time: Some(ExposureTime { num: 1, den: 2 }),
            ..ImageInfo::default()
        };
        let focal_length = value_of(&info, ExifLabel::FocalLength);
        let aperture = value_of(&info, ExifLabel::Aperture);
        let exposure_time = value_of(&info, ExifLabel::ExposureTime);
        assert_eq!(focal_length.as_deref(), Some("24.5 mm"));
        assert_eq!(aperture.as_deref(), Some("f/2.8"));
        assert_eq!(exposure_time.as_deref(), Some("0.5 s"));
        for value in [focal_length, aperture, exposure_time]
            .into_iter()
            .flatten()
        {
            assert!(!value.contains(','), "{value}");
        }
    }

    #[test]
    fn the_date_is_reformatted_and_a_malformed_date_shown_as_stored() {
        let taken = |stored: &str| {
            value_of(
                &ImageInfo {
                    date_time_original: Some(stored.to_owned()),
                    ..ImageInfo::default()
                },
                ExifLabel::Taken,
            )
        };
        assert_eq!(
            taken("2026:10:30 14:03:12").as_deref(),
            Some("2026-10-30 14:03:12")
        );
        assert_eq!(
            taken("2026-10-30T14:03:12").as_deref(),
            Some("2026-10-30T14:03:12")
        );
        assert_eq!(
            taken("    :  :     :  :  ").as_deref(),
            Some("    :  :     :  :  ")
        );
        assert_eq!(taken("2026:10:30").as_deref(), Some("2026:10:30"));
        assert_eq!(taken(""), None);
    }

    #[test]
    fn missing_values_give_no_row_and_no_values_give_none() {
        let some = ImageInfo {
            lens: Some("  ".to_owned()),
            iso: Some(100),
            f_number: Some(f64::NAN),
            focal_length: Some(0.0),
            ..ImageInfo::default()
        };
        assert_eq!(exif_rows(&some, None), [row(ExifLabel::Iso, "ISO 100")]);
        assert!(exif_rows(&ImageInfo::default(), None).is_empty());
        assert_eq!(
            exif_state_text(&ExifShown::Rows(&[])).as_deref(),
            Some("The file has no camera information.")
        );
        assert_eq!(
            exif_state_text(&ExifShown::Rows(&[row(ExifLabel::Iso, "ISO 100")])),
            None
        );
        assert_eq!(
            exif_state_text(&ExifShown::Loading).as_deref(),
            Some("Reading camera information…")
        );
        assert_eq!(
            exif_state_text(&ExifShown::Error("I/O error: gone")).as_deref(),
            Some("The camera information could not be read: I/O error: gone")
        );
    }

    // --- the reader with a fake (T103's rules) ---

    #[derive(Default)]
    struct FakeReader {
        reads: Vec<PathBuf>,
        results: VecDeque<ExifRead>,
        stopped: bool,
    }

    impl FakeReader {
        fn answer(&mut self, path: &Path, result: Result<ImageInfo, String>) {
            self.results.push_back(ExifRead {
                path: path.to_path_buf(),
                result,
            });
        }
    }

    impl ExifSubmit for FakeReader {
        fn read_exif(&mut self, image: PathBuf) -> Result<(), ReaderStopped> {
            if self.stopped {
                return Err(ReaderStopped);
            }
            self.reads.push(image);
            Ok(())
        }

        fn try_recv(&mut self) -> Result<ExifRead, TryRecvError> {
            match self.results.pop_front() {
                Some(read) => Ok(read),
                None if self.stopped => Err(TryRecvError::Disconnected),
                None => Err(TryRecvError::Empty),
            }
        }
    }

    fn image(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn xmp_time_already_present_is_used_when_exif_arrives() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-xmp-first.ARW");
        let start = Instant::now();
        let due = start + INSPECTOR_READ_DELAY;
        exif.request(Some(&path), true, start, &mut reader);
        exif.request(Some(&path), true, due, &mut reader);

        assert!(!exif.set_xmp_taken(Some(CORRECTED_TAKEN)));
        assert_eq!(exif.shown(&path), ExifShown::Loading);
        reader.answer(&path, Ok(taken_only()));
        exif.request(Some(&path), true, due, &mut reader);
        assert_eq!(exif.shown(&path), ExifShown::Rows(&[corrected_taken_row()]));
    }

    #[test]
    fn late_xmp_time_updates_the_rows_only_when_they_change() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-xmp-late.ARW");
        let start = Instant::now();
        let due = start + INSPECTOR_READ_DELAY;
        exif.request(Some(&path), true, start, &mut reader);
        exif.request(Some(&path), true, due, &mut reader);
        reader.answer(&path, Ok(taken_only()));
        exif.request(Some(&path), true, due, &mut reader);

        let embedded = [row(ExifLabel::Taken, "2026-10-30 14:03:12")];
        assert_eq!(exif.shown(&path), ExifShown::Rows(&embedded));
        assert!(!exif.set_xmp_taken(Some(EMBEDDED_TAKEN)));
        assert_eq!(exif.shown(&path), ExifShown::Rows(&embedded));
        assert!(exif.set_xmp_taken(Some(CORRECTED_TAKEN)));
        assert_eq!(exif.shown(&path), ExifShown::Rows(&[corrected_taken_row()]));
        assert!(!exif.set_xmp_taken(Some(CORRECTED_TAKEN)));
        assert!(exif.set_xmp_taken(None));
        assert_eq!(exif.shown(&path), ExifShown::Rows(&embedded));
    }

    #[test]
    fn a_new_image_forgets_the_previous_xmp_time() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let first = image("rawstride-exif-xmp-one.ARW");
        let second = image("rawstride-exif-xmp-two.ARW");
        let start = Instant::now();
        let due = start + INSPECTOR_READ_DELAY;
        exif.request(Some(&first), true, start, &mut reader);
        exif.request(Some(&first), true, due, &mut reader);
        exif.set_xmp_taken(Some(CORRECTED_TAKEN));
        reader.answer(&first, Ok(taken_only()));
        exif.request(Some(&first), true, due, &mut reader);
        assert_eq!(
            exif.shown(&first),
            ExifShown::Rows(&[corrected_taken_row()])
        );

        exif.request(Some(&second), true, due, &mut reader);
        let due = due + INSPECTOR_READ_DELAY;
        exif.request(Some(&second), true, due, &mut reader);
        reader.answer(&second, Ok(taken_only()));
        exif.request(Some(&second), true, due, &mut reader);
        let embedded = [row(ExifLabel::Taken, "2026-10-30 14:03:12")];
        assert_eq!(exif.shown(&second), ExifShown::Rows(&embedded));
        assert!(exif.set_xmp_taken(Some(CORRECTED_TAKEN)));
        assert_eq!(
            exif.shown(&second),
            ExifShown::Rows(&[corrected_taken_row()])
        );
    }

    #[test]
    fn nothing_is_read_before_200_ms_or_while_the_section_is_not_shown() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-wait.ARW");
        let start = Instant::now();

        // Not shown (column or section collapsed): nothing, however long the image is current.
        assert_eq!(exif.request(Some(&path), false, start, &mut reader), None);
        let later = start + Duration::from_secs(5);
        assert_eq!(exif.request(Some(&path), false, later, &mut reader), None);
        assert!(reader.reads.is_empty());

        // Another image, shown: nothing before 200 ms, and the rest of the wait is returned.
        let other = image("rawstride-exif-wait.jpg");
        assert_eq!(
            exif.request(Some(&other), true, later, &mut reader),
            Some(INSPECTOR_READ_DELAY)
        );
        let almost = later + Duration::from_millis(199);
        assert_eq!(
            exif.request(Some(&other), true, almost, &mut reader),
            Some(Duration::from_millis(1))
        );
        assert!(reader.reads.is_empty());
        assert_eq!(exif.shown(&other), ExifShown::Loading);

        // At 200 ms the one read is sent.
        exif.request(
            Some(&other),
            true,
            later + INSPECTOR_READ_DELAY,
            &mut reader,
        );
        assert_eq!(reader.reads, [other]);
    }

    /// The section is drawn before the results are taken in a frame, so the frame that takes the
    /// image's result (or finds the reader stopped) asks for one more frame at once; without it
    /// the result waited for the next input (found with the Histogram section, T144).
    #[test]
    fn a_frame_is_asked_for_at_once_when_the_shown_section_changes() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-repaint.ARW");
        let start = Instant::now();
        let t = start + INSPECTOR_READ_DELAY;
        exif.request(Some(&path), true, start, &mut reader);
        assert_eq!(
            exif.request(Some(&path), true, t, &mut reader),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        reader.answer(&path, Err("gone".into()));
        assert_eq!(
            exif.request(Some(&path), true, t, &mut reader),
            Some(Duration::ZERO)
        );
        assert_eq!(exif.request(Some(&path), true, t, &mut reader), None);

        // hidden: no frame is asked for
        let hidden = image("rawstride-exif-repaint-hidden.ARW");
        exif.request(Some(&hidden), true, t, &mut reader);
        let t = t + INSPECTOR_READ_DELAY;
        exif.request(Some(&hidden), true, t, &mut reader);
        reader.answer(&hidden, Err("gone".into()));
        assert_eq!(exif.request(Some(&hidden), false, t, &mut reader), None);

        // the reader stops while reading, and a read asked of a stopped reader
        let stopped = image("rawstride-exif-repaint-stopped.ARW");
        exif.request(Some(&stopped), true, t, &mut reader);
        let t = t + INSPECTOR_READ_DELAY;
        exif.request(Some(&stopped), true, t, &mut reader);
        reader.stopped = true;
        assert_eq!(
            exif.request(Some(&stopped), true, t, &mut reader),
            Some(Duration::ZERO)
        );
        let last = image("rawstride-exif-repaint-last.ARW");
        exif.request(Some(&last), true, t, &mut reader);
        assert_eq!(
            exif.request(Some(&last), true, t + INSPECTOR_READ_DELAY, &mut reader),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn moving_quickly_reads_nothing() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let start = Instant::now();
        for step in 0..5u32 {
            let path = image(&format!("rawstride-exif-step-{step}.DNG"));
            exif.request(
                Some(&path),
                true,
                start + Duration::from_millis(100) * step,
                &mut reader,
            );
        }
        assert!(reader.reads.is_empty());
        // No image: nothing.
        assert_eq!(
            exif.request(None, true, start + Duration::from_secs(9), &mut reader),
            None
        );
        assert!(reader.reads.is_empty());
    }

    #[test]
    fn one_read_in_flight_then_the_newest_image_and_a_stale_result_is_dropped() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let first = image("rawstride-exif-first.ARW");
        let second = image("rawstride-exif-second.RW2");
        let third = image("rawstride-exif-third.tif");
        let start = Instant::now();
        exif.request(Some(&first), true, start, &mut reader);
        exif.request(
            Some(&first),
            true,
            start + INSPECTOR_READ_DELAY,
            &mut reader,
        );
        assert_eq!(reader.reads, std::slice::from_ref(&first));

        // The image changes twice while the read runs: nothing more is sent.
        let t = start + Duration::from_millis(300);
        exif.request(Some(&second), true, t, &mut reader);
        let t = t + Duration::from_millis(300);
        assert_eq!(
            exif.request(Some(&third), true, t, &mut reader),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        let t = t + Duration::from_secs(1);
        exif.request(Some(&third), true, t, &mut reader);
        assert_eq!(reader.reads.len(), 1, "one read in flight");

        // The first image's result comes back: it is dropped, and the newest image is asked for.
        reader.answer(&first, Ok(info()));
        exif.request(Some(&third), true, t, &mut reader);
        assert_eq!(reader.reads, [first.clone(), third.clone()]);
        assert_eq!(exif.shown(&third), ExifShown::Loading);
        assert_eq!(exif.shown(&first), ExifShown::Loading);

        // Its result is kept until the image changes (one more frame at once, so it is drawn),
        // and not read again.
        reader.answer(&third, Ok(info()));
        assert_eq!(
            exif.request(Some(&third), true, t, &mut reader),
            Some(Duration::ZERO)
        );
        assert_eq!(
            exif.shown(&third),
            ExifShown::Rows(&exif_rows(&info(), None))
        );
        assert_eq!(exif.request(Some(&third), true, t, &mut reader), None);
        assert_eq!(reader.reads.len(), 2, "a read image is not read again");
        exif.request(Some(&second), true, t, &mut reader);
        assert_eq!(exif.shown(&third), ExifShown::Loading);
    }

    #[test]
    fn folder_hold_defers_only_matching_reads_and_counts_only_the_running_one() {
        let (started, entered) = std::sync::mpsc::channel();
        let (resume, gate) = std::sync::mpsc::channel();
        let timeout = Duration::from_secs(10);
        let mut reader = ExifReader::start_with(move |path| {
            if path.ends_with("running.ARW") {
                started.send(()).unwrap();
                gate.recv_timeout(timeout)
                    .expect("running read still waiting for resume");
            }
            Ok(rawstride_raw::ImageInfo {
                orientation: 6,
                ..Default::default()
            })
        });
        reader.read_exif("summer/running.ARW".into()).unwrap();
        entered
            .recv_timeout(timeout)
            .expect("running.ARW did not enter the read function");
        reader.hold_folder(Path::new("Summer"));
        assert!(reader.folder_busy());
        for path in [
            "Summer/sub/a.ARW",
            "SUMMER/b.ARW",
            "Summer 2/c.ARW",
            "Winter/d.ARW",
        ] {
            reader.read_exif(path.into()).unwrap();
        }
        resume.send(()).unwrap();
        let receive = |expected: &str| {
            let answer = reader
                .results
                .recv_timeout(timeout)
                .unwrap_or_else(|error| {
                    panic!(
                        "waiting for {expected}, busy={}: {error}",
                        reader.folder_busy()
                    )
                });
            assert_eq!(answer.path, Path::new(expected));
            assert_eq!(answer.result.unwrap().orientation, 6);
        };
        receive("summer/running.ARW");
        receive("Summer 2/c.ARW");
        receive("Winter/d.ARW");
        assert!(!reader.folder_busy());
        reader.end_folder_hold();
        receive("Summer/sub/a.ARW");
        receive("SUMMER/b.ARW");
    }

    #[test]
    fn an_error_is_shown_and_a_stopped_reader_fails_the_read() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-error.jpg");
        let start = Instant::now();
        exif.request(Some(&path), true, start, &mut reader);
        exif.request(Some(&path), true, start + INSPECTOR_READ_DELAY, &mut reader);
        reader.answer(&path, Err("format error: not a JPEG".to_owned()));
        exif.request(Some(&path), true, start + INSPECTOR_READ_DELAY, &mut reader);
        assert_eq!(
            exif.shown(&path),
            ExifShown::Error("format error: not a JPEG")
        );

        // The reader stops while a read is in flight.
        let other = image("rawstride-exif-stopped.jpg");
        let t = start + Duration::from_secs(1);
        exif.request(Some(&other), true, t, &mut reader);
        exif.request(Some(&other), true, t + INSPECTOR_READ_DELAY, &mut reader);
        reader.stopped = true;
        exif.request(Some(&other), true, t + INSPECTOR_READ_DELAY, &mut reader);
        assert_eq!(
            exif.shown(&other),
            ExifShown::Error("Exif reading has stopped")
        );

        // A read asked of a stopped reader.
        let last = image("rawstride-exif-last.jpg");
        let t = t + Duration::from_secs(1);
        exif.request(Some(&last), true, t, &mut reader);
        exif.request(Some(&last), true, t + INSPECTOR_READ_DELAY, &mut reader);
        assert_eq!(
            exif.shown(&last),
            ExifShown::Error("Exif reading has stopped")
        );
    }

    #[test]
    fn a_folder_change_empties_the_summary_and_the_same_folder_keeps_it() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-folder.ARW");
        let start = Instant::now();
        exif.request(Some(&path), true, start, &mut reader);
        let t = start + INSPECTOR_READ_DELAY;
        exif.request(Some(&path), true, t, &mut reader);
        reader.answer(&path, Ok(info()));
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(
            exif.shown(&path),
            ExifShown::Rows(&exif_rows(&info(), None))
        );

        // The same folder loaded again (contact sheet ↔ loupe) keeps it.
        exif.folder_loaded(std::slice::from_ref(&path));
        assert_eq!(
            exif.shown(&path),
            ExifShown::Rows(&exif_rows(&info(), None))
        );

        // Another folder empties it.
        exif.folder_loaded(&[image("rawstride-exif-elsewhere.ARW")]);
        assert_eq!(exif.shown(&path), ExifShown::Loading);
    }

    /// "Reload Folder" (ADR 0026 §3.1, T241): `folder_loaded` of the same files keeps the
    /// summary, `folder_reloaded` empties it, and a read in flight is still in flight afterwards
    /// (no second read is sent before it is back).
    #[test]
    fn a_reload_empties_the_summary_and_keeps_a_read_in_flight() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-reload.ARW");
        let start = Instant::now();
        exif.request(Some(&path), true, start, &mut reader);
        let t = start + INSPECTOR_READ_DELAY;
        exif.request(Some(&path), true, t, &mut reader);
        reader.answer(&path, Ok(info()));
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(
            exif.shown(&path),
            ExifShown::Rows(&exif_rows(&info(), None))
        );

        exif.folder_loaded(std::slice::from_ref(&path));
        assert_eq!(
            exif.shown(&path),
            ExifShown::Rows(&exif_rows(&info(), None))
        );

        exif.folder_reloaded();
        assert_eq!(exif.shown(&path), ExifShown::Loading);

        // The image read again; the reload comes while that read is in flight.
        exif.request(Some(&path), true, t, &mut reader);
        let t = t + INSPECTOR_READ_DELAY;
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(reader.reads.len(), 2);
        assert!(exif.in_flight.is_some());
        exif.folder_reloaded();
        assert!(
            exif.in_flight.is_some(),
            "the read in flight stays in flight"
        );
        assert_eq!(exif.shown(&path), ExifShown::Loading);
        exif.request(Some(&path), true, t + INSPECTOR_READ_DELAY, &mut reader);
        assert_eq!(
            reader.reads.len(),
            2,
            "no second read while one is in flight"
        );
    }

    #[test]
    fn a_kind_pw_raw_does_not_read_is_never_read_and_has_no_values() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let text = image("rawstride-exif-notes.txt");
        let start = Instant::now();
        exif.request(Some(&text), true, start, &mut reader);
        exif.request(
            Some(&text),
            true,
            start + Duration::from_secs(1),
            &mut reader,
        );
        assert!(reader.reads.is_empty());
        assert_eq!(exif.shown(&text), ExifShown::Rows(&[]));
        // Every listed kind is read, in either case.
        for name in [
            "a.ARW", "a.rw2", "a.DNG", "a.nef", "a.CR2", "a.orf", "a.PEF", "a.RAF", "a.CR3",
        ] {
            assert!(exif_supported(Path::new(name)), "{name}");
        }
        for name in ["a.srw", "a.JPG", "a.jpeg", "a.TIF", "a.tiff"] {
            assert!(exif_supported(Path::new(name)), "{name}");
        }
    }

    // --- read again after a capture-time write (ADR 0020 C5-Q8, T391) ---

    fn new_taken_only() -> ImageInfo {
        ImageInfo {
            date_time_original: Some(CORRECTED_TAKEN.to_owned()),
            ..ImageInfo::default()
        }
    }

    fn old_rows() -> [ExifRow; 1] {
        [row(ExifLabel::Taken, "2026-10-30 14:03:12")]
    }

    fn new_rows() -> [ExifRow; 1] {
        [row(ExifLabel::Taken, "2026-10-30 15:03:12")]
    }

    /// `path` made current at `start`, read with the old embedded time and the XMP time equal to
    /// it, as before a write; returns when the read was sent.
    fn read_old(
        exif: &mut ExifInspector,
        reader: &mut FakeReader,
        path: &Path,
        start: Instant,
    ) -> Instant {
        let due = start + INSPECTOR_READ_DELAY;
        exif.request(Some(path), true, start, reader);
        exif.request(Some(path), true, due, reader);
        exif.set_xmp_taken(Some(EMBEDDED_TAKEN));
        reader.answer(path, Ok(taken_only()));
        exif.request(Some(path), true, due, reader);
        exif.set_xmp_taken(Some(EMBEDDED_TAKEN));
        assert_eq!(exif.shown(path), ExifShown::Rows(&old_rows()));
        due
    }

    #[test]
    fn a_written_image_is_read_again_and_shows_the_new_time_without_a_correction() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-written.jpg");
        let t = read_old(&mut exif, &mut reader, &path, Instant::now());

        // A frame: `written`, `request`, `set_xmp_taken`.
        exif.written(&path);
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(reader.reads, [path.clone(), path.clone()], "one new read");
        assert!(!exif.set_xmp_taken(Some(CORRECTED_TAKEN)));
        assert_eq!(exif.shown(&path), ExifShown::Rows(&old_rows()));

        reader.answer(&path, Ok(new_taken_only()));
        assert_eq!(
            exif.request(Some(&path), true, t, &mut reader),
            Some(Duration::ZERO)
        );
        assert!(!exif.set_xmp_taken(Some(CORRECTED_TAKEN)));
        assert_eq!(exif.shown(&path), ExifShown::Rows(&new_rows()));
        assert_eq!(exif.request(Some(&path), true, t, &mut reader), None);
        assert_eq!(reader.reads.len(), 2, "nothing more is sent");
    }

    #[test]
    fn a_written_image_whose_file_kept_the_old_time_shows_the_correction_once_read() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-written-kept.tif");
        let t = read_old(&mut exif, &mut reader, &path, Instant::now());

        exif.written(&path);
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(reader.reads.len(), 2, "one new read");
        exif.set_xmp_taken(Some(CORRECTED_TAKEN));
        assert_eq!(exif.shown(&path), ExifShown::Rows(&old_rows()));

        reader.answer(&path, Ok(taken_only()));
        exif.request(Some(&path), true, t, &mut reader);
        exif.set_xmp_taken(Some(CORRECTED_TAKEN));
        assert_eq!(exif.shown(&path), ExifShown::Rows(&[corrected_taken_row()]));
        assert_eq!(reader.reads.len(), 2);
    }

    #[test]
    fn a_read_in_flight_when_its_file_is_written_is_dropped_and_sent_again() {
        // (a) The first read in flight.
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-written-first.DNG");
        let start = Instant::now();
        let t = start + INSPECTOR_READ_DELAY;
        exif.request(Some(&path), true, start, &mut reader);
        exif.request(Some(&path), true, t, &mut reader);
        exif.written(&path);
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(reader.reads.len(), 1, "nothing before the answer");
        assert_eq!(exif.shown(&path), ExifShown::Loading);

        reader.answer(&path, Ok(taken_only()));
        assert_eq!(
            exif.request(Some(&path), true, t, &mut reader),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        assert_eq!(exif.shown(&path), ExifShown::Loading);
        assert_eq!(reader.reads.len(), 2, "sent again in the same request");
        reader.answer(&path, Ok(new_taken_only()));
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(exif.shown(&path), ExifShown::Rows(&new_rows()));

        // (b) A second write while the reread is in flight.
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-written-twice.jpg");
        let t = read_old(&mut exif, &mut reader, &path, Instant::now());
        exif.written(&path);
        exif.request(Some(&path), true, t, &mut reader);
        exif.set_xmp_taken(Some(CORRECTED_TAKEN));
        assert_eq!(reader.reads.len(), 2);
        exif.written(&path);
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(reader.reads.len(), 2);

        reader.answer(&path, Ok(taken_only()));
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(exif.shown(&path), ExifShown::Rows(&old_rows()));
        assert_eq!(reader.reads.len(), 3, "the last write's read");
        reader.answer(&path, Ok(new_taken_only()));
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(exif.shown(&path), ExifShown::Rows(&new_rows()));
    }

    #[test]
    fn an_out_of_date_answer_is_dropped_after_its_image_was_left_and_made_current_again() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let first = image("rawstride-exif-written-away.jpg");
        let second = image("rawstride-exif-written-other.jpg");
        let start = Instant::now();
        exif.request(Some(&first), true, start, &mut reader);
        exif.request(
            Some(&first),
            true,
            start + INSPECTOR_READ_DELAY,
            &mut reader,
        );
        let t = start + Duration::from_secs(1);
        exif.request(Some(&second), true, t, &mut reader);
        exif.written(&first);
        let t = t + Duration::from_secs(1);
        exif.request(Some(&first), true, t, &mut reader);

        reader.answer(&first, Ok(taken_only()));
        let almost = t + Duration::from_millis(199);
        exif.request(Some(&first), true, almost, &mut reader);
        assert_eq!(exif.shown(&first), ExifShown::Loading);
        assert_eq!(reader.reads.len(), 1, "not before its 200 ms");
        exif.request(Some(&first), true, t + INSPECTOR_READ_DELAY, &mut reader);
        assert_eq!(reader.reads, [first.clone(), first]);
    }

    #[test]
    fn a_write_of_another_path_changes_nothing() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let name = "rawstride-exif-written-same.jpg";
        let path = image(name);
        let t = read_old(&mut exif, &mut reader, &path, Instant::now());
        exif.written(&image("rawstride-exif-written-else.jpg"));
        exif.written(&std::env::temp_dir().join("elsewhere").join(name));
        assert_eq!(exif.request(Some(&path), true, t, &mut reader), None);
        assert_eq!(reader.reads.len(), 1);
        assert!(!exif.set_xmp_taken(Some(EMBEDDED_TAKEN)));
        assert_eq!(exif.shown(&path), ExifShown::Rows(&old_rows()));

        // The current image's read in flight: its answer is taken.
        let next = image("rawstride-exif-written-next.jpg");
        exif.request(Some(&next), true, t, &mut reader);
        let t = t + INSPECTOR_READ_DELAY;
        exif.request(Some(&next), true, t, &mut reader);
        exif.written(&path);
        reader.answer(&next, Ok(taken_only()));
        exif.request(Some(&next), true, t, &mut reader);
        assert_eq!(exif.shown(&next), ExifShown::Rows(&old_rows()));
        assert_eq!(reader.reads.len(), 2);
    }

    #[test]
    fn a_write_while_info_is_hidden_is_read_when_info_is_shown() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-written-hidden.jpg");
        let t = read_old(&mut exif, &mut reader, &path, Instant::now());
        exif.written(&path);
        assert_eq!(exif.request(Some(&path), false, t, &mut reader), None);
        exif.set_xmp_taken(Some(CORRECTED_TAKEN));
        assert_eq!(reader.reads.len(), 1);
        assert_eq!(exif.shown(&path), ExifShown::Rows(&old_rows()));
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(reader.reads.len(), 2);

        // An out-of-date answer that comes while hidden is dropped.
        exif.written(&path);
        reader.answer(&path, Ok(taken_only()));
        assert_eq!(exif.request(Some(&path), false, t, &mut reader), None);
        assert_eq!(reader.reads.len(), 2);
        assert_eq!(exif.shown(&path), ExifShown::Rows(&old_rows()));
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(reader.reads.len(), 3);
        reader.answer(&path, Ok(new_taken_only()));
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(exif.shown(&path), ExifShown::Rows(&new_rows()));
    }

    #[test]
    fn a_write_after_a_failed_read_keeps_the_error_until_the_new_read() {
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-written-error.jpg");
        let start = Instant::now();
        let t = start + INSPECTOR_READ_DELAY;
        exif.request(Some(&path), true, start, &mut reader);
        exif.request(Some(&path), true, t, &mut reader);
        reader.answer(&path, Err("gone".to_owned()));
        exif.request(Some(&path), true, t, &mut reader);

        exif.written(&path);
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(reader.reads.len(), 2);
        assert_eq!(exif.shown(&path), ExifShown::Error("gone"));
        reader.answer(&path, Ok(new_taken_only()));
        exif.request(Some(&path), true, t, &mut reader);
        assert_eq!(exif.shown(&path), ExifShown::Rows(&new_rows()));
    }

    #[test]
    fn an_out_of_date_read_stays_out_of_date_through_a_folder_load_or_reload() {
        for reload in [true, false] {
            let mut reader = FakeReader::default();
            let mut exif = ExifInspector::default();
            let path = image("rawstride-exif-written-reload.jpg");
            let start = Instant::now();
            exif.request(Some(&path), true, start, &mut reader);
            exif.request(Some(&path), true, start + INSPECTOR_READ_DELAY, &mut reader);
            exif.written(&path);
            if reload {
                exif.folder_reloaded();
            } else {
                exif.folder_loaded(&[image("rawstride-exif-written-folder.jpg")]);
            }
            let t = start + Duration::from_secs(1);
            exif.request(Some(&path), true, t, &mut reader);
            reader.answer(&path, Ok(taken_only()));
            exif.request(Some(&path), true, t, &mut reader);
            assert_eq!(exif.shown(&path), ExifShown::Loading, "reload: {reload}");
            assert_eq!(reader.reads.len(), 1, "reload: {reload}");
            exif.request(Some(&path), true, t + INSPECTOR_READ_DELAY, &mut reader);
            assert_eq!(reader.reads.len(), 2, "one new read, reload: {reload}");
        }
    }

    #[test]
    fn a_write_with_a_stopped_reader_shows_the_reader_stopped_once() {
        let stopped = ExifShown::Error("Exif reading has stopped");

        // A read in flight, the write, then the reader stops.
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let path = image("rawstride-exif-written-stopped.jpg");
        let start = Instant::now();
        let t = start + INSPECTOR_READ_DELAY;
        exif.request(Some(&path), true, start, &mut reader);
        exif.request(Some(&path), true, t, &mut reader);
        exif.written(&path);
        reader.stopped = true;
        assert_eq!(
            exif.request(Some(&path), true, t, &mut reader),
            Some(Duration::ZERO)
        );
        assert_eq!(exif.shown(&path), stopped);
        assert_eq!(exif.request(Some(&path), true, t, &mut reader), None);
        assert_eq!(reader.reads.len(), 1);

        // Rows shown, the reader already stopped, the write.
        let mut reader = FakeReader::default();
        let mut exif = ExifInspector::default();
        let t = read_old(&mut exif, &mut reader, &path, Instant::now());
        reader.stopped = true;
        exif.written(&path);
        assert_eq!(
            exif.request(Some(&path), true, t, &mut reader),
            Some(Duration::ZERO)
        );
        assert_eq!(exif.shown(&path), stopped);
        assert_eq!(
            exif.request(Some(&path), true, t, &mut reader),
            None,
            "asked once"
        );
    }
}
