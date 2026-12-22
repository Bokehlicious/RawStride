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

/// The check box that leaves only the images seen on the map in its filmstrip (ADR 0028 L3-Q19,
/// T661).
pub fn only_in_area_text() -> &'static str {
    "Show only images in the map area"
}

/// In the filmstrip's place while that box is ticked and no image is seen on the map (L3-Q19).
pub fn no_images_in_area_text() -> &'static str {
    "No images in the map area"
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

/// The item of the map's right-click menus that gives the right-clicked place to the marked
/// images, or to the current one when none is marked (ADR 0028 L5-Q4, T660).
pub fn set_position_for_marked_text() -> &'static str {
    "Set Position for Marked"
}

/// The item of the map's short right-click menu that marks the images of the right-clicked pin
/// or cluster (ADR 0028 L5-Q4, T660).
pub fn mark_images_here_text() -> &'static str {
    "Mark Images Here"
}

/// The question before the position of `n` images is set (L5-Q3).
pub fn set_position_question(n: usize) -> String {
    if n == 1 {
        "Set the position of 1 image?".to_owned()
    } else {
        format!("Set the position of {n} images?")
    }
}

/// The question before the position of one image with another position is replaced (L5-Q3).
pub fn replace_position_question(name: &str) -> String {
    format!("{name} already has a position. Replace it?")
}

/// The question's line for the `k` of the `n` images that already have another position (L5-Q3).
pub fn others_have_position_text(k: usize, n: usize) -> String {
    match (k == 1, n == 1) {
        (true, true) => "1 of the 1 image already has another position.".to_owned(),
        (true, false) => format!("1 of the {n} images already has another position."),
        (false, true) => format!("{k} of the 1 image already have another position."),
        (false, false) => format!("{k} of the {n} images already have another position."),
    }
}

/// The question's button that sets the position (L5-Q3).
pub fn set_position_button_text() -> &'static str {
    "Set Position"
}

/// The button that replaces one image's position (L5-Q3).
pub fn replace_button_text() -> &'static str {
    "Replace"
}

/// The status line when a position is to be written while metadata is being written (L5-Q9).
pub fn write_running_text() -> &'static str {
    "Metadata is being written. Try again when it is done."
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
    fn the_map_areas_check_box_and_empty_filmstrip_have_their_english_texts() {
        assert_eq!(only_in_area_text(), "Show only images in the map area");
        assert_eq!(no_images_in_area_text(), "No images in the map area");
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
    fn set_position_for_marked_has_its_english_menu_item_questions_and_buttons() {
        assert_eq!(set_position_for_marked_text(), "Set Position for Marked");
        assert_eq!(mark_images_here_text(), "Mark Images Here");
        assert_eq!(set_position_question(1), "Set the position of 1 image?");
        assert_eq!(set_position_question(3), "Set the position of 3 images?");
        assert_eq!(
            replace_position_question("a.jpg"),
            "a.jpg already has a position. Replace it?"
        );
        assert_eq!(
            others_have_position_text(1, 3),
            "1 of the 3 images already has another position."
        );
        assert_eq!(
            others_have_position_text(2, 3),
            "2 of the 3 images already have another position."
        );
        assert_eq!(
            others_have_position_text(1, 1),
            "1 of the 1 image already has another position."
        );
        assert_eq!(set_position_button_text(), "Set Position");
        assert_eq!(replace_button_text(), "Replace");
        assert_eq!(
            write_running_text(),
            "Metadata is being written. Try again when it is done."
        );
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
