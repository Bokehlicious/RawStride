//! Labels, tooltips and status lines for the Map view (ADR 0028 L3).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapSwitch {
    Sheet,
    Map,
}

pub fn map_switch_text(choice: MapSwitch) -> &'static str {
    match choice {
        MapSwitch::Sheet => "Contact Sheet",
        MapSwitch::Map => "Map",
    }
}

pub fn show_all_places_text() -> &'static str {
    "Show All"
}

pub fn show_all_places_hover() -> &'static str {
    "Show all places on the map"
}

pub fn zoom_in_text() -> &'static str {
    "+"
}

pub fn zoom_out_text() -> &'static str {
    "−"
}

pub fn zoom_in_hover() -> &'static str {
    "Zoom in"
}

pub fn zoom_out_hover() -> &'static str {
    "Zoom out"
}

pub fn no_positions_text() -> &'static str {
    "No images with a position"
}

pub fn only_without_text() -> &'static str {
    "Show only images without a position"
}

pub fn position_counts_text(with: usize, without: usize) -> String {
    format!("{with} with a position · {without} without")
}

pub fn reading_positions_text(done: usize, total: usize) -> String {
    format!("Reading positions {done} of {total} …")
}

pub fn has_position_text() -> &'static str {
    "Has a position"
}

pub fn no_position_text() -> &'static str {
    "No position"
}

/// OpenStreetMap's copyright page, opened by a click on the street map's attribution while the
/// tile address is OpenStreetMap's (ADR 0028 L9-Q9).
pub const COPYRIGHT_PAGE_ADDRESS: &str = "https://www.openstreetmap.org/copyright";

/// The hover of the street map's attribution while it opens the copyright page (L9-Q9).
pub fn copyright_page_hover() -> &'static str {
    "Open OpenStreetMap's copyright page"
}

/// The Map view's line while map tiles cannot be fetched and a tile is missing (L9-Q8).
pub fn map_tiles_failed_text() -> &'static str {
    "Map tiles could not be fetched"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_controls_have_their_english_labels_and_tooltips() {
        assert_eq!(map_switch_text(MapSwitch::Sheet), "Contact Sheet");
        assert_eq!(map_switch_text(MapSwitch::Map), "Map");
        assert_eq!(show_all_places_text(), "Show All");
        assert_eq!(show_all_places_hover(), "Show all places on the map");
        assert_eq!(zoom_in_text(), "+");
        assert_eq!(zoom_out_text(), "−");
        assert_eq!(zoom_in_hover(), "Zoom in");
        assert_eq!(zoom_out_hover(), "Zoom out");
        assert_eq!(only_without_text(), "Show only images without a position");
    }

    #[test]
    fn map_status_texts_show_positions_counts_and_progress() {
        assert_eq!(no_positions_text(), "No images with a position");
        assert_eq!(
            position_counts_text(182, 88),
            "182 with a position · 88 without"
        );
        assert_eq!(
            reading_positions_text(120, 270),
            "Reading positions 120 of 270 …"
        );
        assert_eq!(has_position_text(), "Has a position");
        assert_eq!(no_position_text(), "No position");
    }

    #[test]
    fn the_street_maps_texts_and_copyright_page() {
        assert_eq!(map_tiles_failed_text(), "Map tiles could not be fetched");
        assert_eq!(
            copyright_page_hover(),
            "Open OpenStreetMap's copyright page"
        );
        assert_eq!(
            COPYRIGHT_PAGE_ADDRESS,
            "https://www.openstreetmap.org/copyright"
        );
    }
}
