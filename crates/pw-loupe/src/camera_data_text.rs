//! Text for the All Camera Data section (ADR 0023 A2).

use pw_metadata::CameraValue;

// Used by T371.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) enum CameraDataText {
    /// The section's title.
    Section,
    /// While a read waits or runs (A2-Q4).
    Reading,
    /// The read failed; holds the reason (A2-Q4, A-Q9).
    ReadError(String),
    /// A search that matches no row (A2-Q2).
    NoMatch,
    /// The search box's hint.
    SearchHint,
    /// The Copy button (A-Q7, A2-Q3).
    Copy,
}

// Used by T371.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn camera_data_text(text: &CameraDataText) -> String {
    match text {
        CameraDataText::Section => "All Camera Data".into(),
        CameraDataText::Reading => "Reading camera data …".into(),
        CameraDataText::ReadError(reason) => format!("The camera data could not be read: {reason}"),
        CameraDataText::NoMatch => "No tags match the search.".into(),
        CameraDataText::SearchHint => "Search".into(),
        CameraDataText::Copy => "Copy".into(),
    }
}

// Used by T371.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn camera_value_text(value: &CameraValue) -> String {
    match value {
        CameraValue::Text(text) => text.clone(),
        CameraValue::List(parts) => parts.join(", "),
        CameraValue::Binary(n) => format!("(binary data, {n} bytes)"),
    }
}

// Used by T371.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn camera_group_heading(name: &str, rows: usize) -> String {
    format!("{name} ({rows})")
}

// Used by T371.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn camera_copy_line(group: &str, name: &str, value: &str) -> String {
    let value = value.replace("\r\n", " ").replace(['\n', '\r'], " ");
    format!("{group} {name}: {value}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_texts() {
        for (text, expected) in [
            (CameraDataText::Section, "All Camera Data"),
            (CameraDataText::Reading, "Reading camera data …"),
            (
                CameraDataText::ReadError("ExifTool is unavailable.".into()),
                "The camera data could not be read: ExifTool is unavailable.",
            ),
            (CameraDataText::NoMatch, "No tags match the search."),
            (CameraDataText::SearchHint, "Search"),
            (CameraDataText::Copy, "Copy"),
        ] {
            assert_eq!(camera_data_text(&text), expected);
        }
    }

    #[test]
    fn values_headings_and_copy_lines() {
        assert_eq!(
            camera_value_text(&CameraValue::Text("1/250".into())),
            "1/250"
        );
        assert_eq!(
            camera_value_text(&CameraValue::List(vec!["derived".into(), "saved".into()])),
            "derived, saved"
        );
        assert_eq!(
            camera_value_text(&CameraValue::Binary(578292)),
            "(binary data, 578292 bytes)"
        );
        assert_eq!(camera_group_heading("Sony", 110), "Sony (110)");
        assert_eq!(
            camera_copy_line("Sony", "FocusMode", "AF-C"),
            "Sony FocusMode: AF-C"
        );
    }
}
