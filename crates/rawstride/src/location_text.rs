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

/// The Location section's button and the map strip's right-click item that remove an added
/// position (ADR 0028 L5, §4.13, T594).
pub fn remove_position_label() -> &'static str {
    "Remove Position"
}

/// The greyed Remove Position's hover text when its only image shows Source: Camera (L5-Q6).
pub fn remove_position_camera_hover() -> &'static str {
    "The camera's position is never changed."
}

/// The status line when none of the images read has a position to remove (L5-Q6).
pub fn no_added_position_text() -> &'static str {
    "None of these images has an added position."
}

/// The question before the position of `n` images is removed, also for one (L5-Q6).
pub fn remove_position_question(n: usize) -> String {
    if n == 1 {
        "Remove the position of 1 image?".to_owned()
    } else {
        format!("Remove the position of {n} images?")
    }
}

/// The question's line for the `k` images whose camera position is shown again (L5-Q6).
pub fn camera_shown_again_text(k: usize) -> String {
    format!("The camera's position is shown again for {k} of them.")
}

/// The Location section's button that sets an image's position by a click on the map (ADR 0028
/// L5, L5-Q5, T595), also the command's text.
pub fn set_on_map_label() -> &'static str {
    "Set on Map…"
}

/// Set on Map…'s hover text (L5-Q5).
pub fn set_on_map_hover() -> &'static str {
    "Click on the map to set the position"
}

/// The Map view's line while the position of the image named `name` is placed (L5-Q5).
pub fn place_on_map_text(name: &str) -> String {
    format!("Click on the map where {name} was taken. Press Esc to cancel.")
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

    #[test]
    fn remove_position_texts_are_english_with_singular_and_plural() {
        assert_eq!(remove_position_label(), "Remove Position");
        assert_eq!(
            remove_position_camera_hover(),
            "The camera's position is never changed."
        );
        assert_eq!(
            no_added_position_text(),
            "None of these images has an added position."
        );
        assert_eq!(
            remove_position_question(1),
            "Remove the position of 1 image?"
        );
        assert_eq!(
            remove_position_question(3),
            "Remove the position of 3 images?"
        );
        assert_eq!(
            camera_shown_again_text(1),
            "The camera's position is shown again for 1 of them."
        );
        assert_eq!(
            camera_shown_again_text(2),
            "The camera's position is shown again for 2 of them."
        );
    }

    #[test]
    fn set_on_map_texts_are_english_and_name_the_image() {
        assert_eq!(set_on_map_label(), "Set on Map…");
        assert_eq!(set_on_map_hover(), "Click on the map to set the position");
        assert_eq!(
            place_on_map_text("DSC01234.ARW"),
            "Click on the map where DSC01234.ARW was taken. Press Esc to cancel."
        );
    }
}
