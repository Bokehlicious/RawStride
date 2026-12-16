//! Texts of the Location section (ADR 0028 L4, §2.2, §4.8).

use rawstride_metadata::PositionOrigin;

/// The section's title.
pub fn location_section_text() -> &'static str {
    "Location"
}

/// A position's coordinates with five decimals, latitude first ("59.32930, 18.06860").
pub fn location_coordinates(latitude: f64, longitude: f64) -> String {
    format!("{latitude:.5}, {longitude:.5}")
}

/// The section's line: the coordinates and, when the image holds one, the altitude rounded to
/// whole metres, negative below sea level ("59.32930, 18.06860 · 12 m").
pub fn location_line(latitude: f64, longitude: f64, altitude: Option<f64>) -> String {
    match altitude {
        // Adding zero turns a rounded -0 into 0.
        Some(altitude) => format!(
            "{latitude:.5}, {longitude:.5} · {:.0} m",
            altitude.round() + 0.0
        ),
        None => location_coordinates(latitude, longitude),
    }
}

/// Whether the position is the camera's or was added (L4-Q3).
pub fn location_source_text(origin: PositionOrigin) -> &'static str {
    match origin {
        PositionOrigin::Camera => "Source: Camera",
        PositionOrigin::Added => "Source: Added",
    }
}

/// A position that was there but could not be read, or a read that failed.
pub fn position_unreadable_text() -> &'static str {
    "Position could not be read"
}

pub fn copy_position_label() -> &'static str {
    "Copy"
}

pub fn copy_position_hover() -> &'static str {
    "Copy the position"
}

pub fn show_on_map_label() -> &'static str {
    "Show on Map"
}

pub fn show_on_map_hover() -> &'static str {
    "Show the image on the map"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn location_line_shows_five_decimals_and_the_altitude_in_whole_metres() {
        assert_eq!(
            location_line(59.3293, 18.0686, Some(12.0)),
            "59.32930, 18.06860 · 12 m"
        );
        assert_eq!(location_line(59.3293, 18.0686, None), "59.32930, 18.06860");
        assert_eq!(
            location_line(59.123_456_789, 18.987_654_321, None),
            "59.12346, 18.98765"
        );
    }

    #[test]
    fn location_line_rounds_the_altitude_and_keeps_its_sign() {
        assert_eq!(
            location_line(1.0, 2.0, Some(12.4)),
            "1.00000, 2.00000 · 12 m"
        );
        assert_eq!(
            location_line(1.0, 2.0, Some(12.5)),
            "1.00000, 2.00000 · 13 m"
        );
        assert_eq!(
            location_line(1.0, 2.0, Some(-27.6)),
            "1.00000, 2.00000 · -28 m"
        );
        assert_eq!(
            location_line(1.0, 2.0, Some(-0.4)),
            "1.00000, 2.00000 · 0 m"
        );
        assert_eq!(location_line(1.0, 2.0, Some(0.0)), "1.00000, 2.00000 · 0 m");
    }

    #[test]
    fn location_line_shows_negative_coordinates_and_zero_zero_as_they_are() {
        assert_eq!(
            location_line(-33.8688, -151.2093, Some(3.0)),
            "-33.86880, -151.20930 · 3 m"
        );
        assert_eq!(location_line(0.0, 0.0, None), "0.00000, 0.00000");
    }

    #[test]
    fn location_coordinates_are_the_line_without_the_altitude() {
        assert_eq!(location_coordinates(59.3293, 18.0686), "59.32930, 18.06860");
        assert_eq!(
            location_coordinates(-0.5, 179.999_999),
            "-0.50000, 180.00000"
        );
    }

    #[test]
    fn the_sections_other_texts_are_english() {
        assert_eq!(location_section_text(), "Location");
        assert_eq!(
            location_source_text(PositionOrigin::Camera),
            "Source: Camera"
        );
        assert_eq!(location_source_text(PositionOrigin::Added), "Source: Added");
        assert_eq!(position_unreadable_text(), "Position could not be read");
    }

    #[test]
    fn location_button_texts_are_english() {
        assert_eq!(copy_position_label(), "Copy");
        assert_eq!(copy_position_hover(), "Copy the position");
        assert_eq!(show_on_map_label(), "Show on Map");
        assert_eq!(show_on_map_hover(), "Show the image on the map");
    }
}
