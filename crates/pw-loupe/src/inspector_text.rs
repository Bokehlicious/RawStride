//! The texts of the inspector (ADR 0017 §2.1, U2, T110; rule 13): its section headings, its
//! states and the Exif summary's labels and value templates. Each text is made here, whole; the
//! drawing code in `main.rs` holds none of them. The Exif labels are not IPTC properties, so they
//! do not come from `property_label` (U2-Q4).

/// A text of the inspector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum InspectorText {
    /// The heading of the Exif summary section.
    Info,
    /// The heading of the metadata section.
    Metadata,
    /// No current image (an empty tab, or no tab).
    NoImage,
    /// The file has none of the summary's values.
    NoExif,
    /// The Exif read failed; holds the reason.
    ExifError(String),
    /// The Exif read is not back yet.
    ExifLoading,
    /// The Exif reader's thread has stopped (the reason of `ExifError`).
    ReaderStopped,
}

/// The text of `text`.
pub(crate) fn inspector_text(text: &InspectorText) -> String {
    match text {
        InspectorText::Info => "Info".to_owned(),
        InspectorText::Metadata => "Metadata".to_owned(),
        InspectorText::NoImage => "No image selected.".to_owned(),
        InspectorText::NoExif => "The file has no camera information.".to_owned(),
        InspectorText::ExifError(reason) => {
            format!("The camera information could not be read: {reason}")
        }
        InspectorText::ExifLoading => "Reading camera information…".to_owned(),
        InspectorText::ReaderStopped => "Exif reading has stopped".to_owned(),
    }
}

/// A row of the Exif summary, in the order they are shown (U2-Q2, ADR 0023 A3, ADR 0020 C1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExifLabel {
    Camera,
    SerialNumber,
    Lens,
    FocalLength,
    Aperture,
    ExposureTime,
    Iso,
    ExposureCompensation,
    Taken,
    ImageSize,
}

/// The label of an Exif row.
pub(crate) fn exif_label(label: ExifLabel) -> &'static str {
    match label {
        ExifLabel::Camera => "Camera",
        ExifLabel::SerialNumber => "Serial Number",
        ExifLabel::Lens => "Lens",
        ExifLabel::FocalLength => "Focal Length",
        ExifLabel::Aperture => "Aperture",
        ExifLabel::ExposureTime => "Exposure Time",
        ExifLabel::Iso => "ISO",
        ExifLabel::ExposureCompensation => "Exposure Compensation",
        ExifLabel::Taken => "Taken",
        ExifLabel::ImageSize => "Image Size",
    }
}

/// An Exif value with its unit or form; the numbers are already written with a decimal point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ExifValue {
    /// The make and the model, when the model does not begin with the make.
    Camera {
        make: String,
        model: String,
    },
    /// The focal length in millimeters ("24.5").
    FocalLength(String),
    /// The f-number ("2.8").
    Aperture(String),
    Iso(u32),
    /// Exposure compensation rounded and signed ("+0.7").
    ExposureCompensation(String),
    /// DateTimeOriginal's parts ("2026", "10", "30", "14:03:12").
    Taken {
        year: String,
        month: String,
        day: String,
        time: String,
    },
    TakenCorrected {
        year: String,
        month: String,
        day: String,
        time: String,
    },
    CameraTime {
        year: String,
        month: String,
        day: String,
        time: String,
    },
    /// The file's dimensions as stored.
    ImageSize {
        width: u32,
        height: u32,
    },
}

/// The text of an Exif value.
pub(crate) fn exif_value_text(value: &ExifValue) -> String {
    match value {
        ExifValue::Camera { make, model } => format!("{make} {model}"),
        ExifValue::FocalLength(mm) => format!("{mm} mm"),
        ExifValue::Aperture(number) => format!("f/{number}"),
        ExifValue::Iso(iso) => format!("ISO {iso}"),
        ExifValue::ExposureCompensation(value) => format!("{value} EV"),
        ExifValue::Taken {
            year,
            month,
            day,
            time,
        } => format!("{year}-{month}-{day} {time}"),
        ExifValue::TakenCorrected {
            year,
            month,
            day,
            time,
        } => format!("{year}-{month}-{day} {time} (corrected)"),
        ExifValue::CameraTime {
            year,
            month,
            day,
            time,
        } => format!("Camera time: {year}-{month}-{day} {time}"),
        ExifValue::ImageSize { width, height } => format!("{width} × {height}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_of_the_inspector() {
        let texts = [
            (InspectorText::Info, "Info"),
            (InspectorText::Metadata, "Metadata"),
            (InspectorText::NoImage, "No image selected."),
            (InspectorText::NoExif, "The file has no camera information."),
            (
                InspectorText::ExifError("format error: not a TIFF file".to_owned()),
                "The camera information could not be read: format error: not a TIFF file",
            ),
            (InspectorText::ExifLoading, "Reading camera information…"),
            (InspectorText::ReaderStopped, "Exif reading has stopped"),
        ];
        for (text, expected) in texts {
            assert_eq!(inspector_text(&text), expected, "{text:?}");
        }
    }

    #[test]
    fn every_exif_label() {
        let labels = [
            (ExifLabel::Camera, "Camera"),
            (ExifLabel::SerialNumber, "Serial Number"),
            (ExifLabel::Lens, "Lens"),
            (ExifLabel::FocalLength, "Focal Length"),
            (ExifLabel::Aperture, "Aperture"),
            (ExifLabel::ExposureTime, "Exposure Time"),
            (ExifLabel::Iso, "ISO"),
            (ExifLabel::ExposureCompensation, "Exposure Compensation"),
            (ExifLabel::Taken, "Taken"),
            (ExifLabel::ImageSize, "Image Size"),
        ];
        for (label, expected) in labels {
            assert_eq!(exif_label(label), expected, "{label:?}");
        }
    }

    #[test]
    fn every_exif_value_template() {
        let values = [
            (
                ExifValue::Camera {
                    make: "Panasonic".to_owned(),
                    model: "DC-S5M2".to_owned(),
                },
                "Panasonic DC-S5M2",
            ),
            (ExifValue::FocalLength("24,5".to_owned()), "24,5 mm"),
            (ExifValue::Aperture("2,8".to_owned()), "f/2,8"),
            (ExifValue::Iso(400), "ISO 400"),
            (
                ExifValue::ExposureCompensation("+0.7".to_owned()),
                "+0.7 EV",
            ),
            (
                ExifValue::Taken {
                    year: "2026".to_owned(),
                    month: "10".to_owned(),
                    day: "30".to_owned(),
                    time: "14:03:12".to_owned(),
                },
                "2026-10-30 14:03:12",
            ),
            (
                ExifValue::TakenCorrected {
                    year: "2026".to_owned(),
                    month: "10".to_owned(),
                    day: "30".to_owned(),
                    time: "15:03:12".to_owned(),
                },
                "2026-10-30 15:03:12 (corrected)",
            ),
            (
                ExifValue::CameraTime {
                    year: "2026".to_owned(),
                    month: "10".to_owned(),
                    day: "30".to_owned(),
                    time: "14:03:12".to_owned(),
                },
                "Camera time: 2026-10-30 14:03:12",
            ),
            (
                ExifValue::ImageSize {
                    width: 8672,
                    height: 5784,
                },
                "8672 × 5784",
            ),
        ];
        for (value, expected) in values {
            assert_eq!(exif_value_text(&value), expected, "{value:?}");
        }
    }
}
