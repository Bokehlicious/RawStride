//! The texts of deleting images to the Recycle Bin (ADR 0018 §2.4, §2.5, §2.7, T187;
//! `docs/tasks/README.md` rule 13): whole sentences, each case its own template, the singular and
//! the plural in the same function. `reason` is a `DeleteRefusal`'s phrase and is not followed by
//! a full stop at the end of a text, since a system error text may end in one.

use rawstride_core::format_bytes;

/// The title of the confirmation window and the menu item (key Delete).
pub fn delete_title_text() -> &'static str {
    "Delete to Recycle Bin"
}

/// The confirmation's question: `images` images with `files` files of `bytes` in all.
pub fn delete_confirm_text(images: usize, files: usize, bytes: u64) -> String {
    let size = format_bytes(bytes);
    if images == 1 && files == 1 {
        format!(
            "Move 1 image (1 file, {size}) to the Recycle Bin? You can restore it from the \
             Recycle Bin in Windows."
        )
    } else if images == 1 {
        format!(
            "Move 1 image ({files} files, {size}) to the Recycle Bin? You can restore it from \
             the Recycle Bin in Windows."
        )
    } else {
        format!(
            "Move {images} images ({files} files, {size}) to the Recycle Bin? You can restore \
             them from the Recycle Bin in Windows."
        )
    }
}

/// The line under the question: `not_shown` of the question's `images` images are not in the
/// filmstrip under the map (ADR 0018 B-Q19, T662). `None` when all of them are.
pub fn delete_not_in_strip_text(not_shown: usize, images: usize) -> Option<String> {
    if not_shown == 0 {
        None
    } else if images == 1 {
        Some("The image is not shown in the filmstrip.".to_owned())
    } else if not_shown >= images {
        Some(format!(
            "None of the {images} images is shown in the filmstrip."
        ))
    } else if not_shown == 1 {
        Some(format!(
            "1 of the {images} images is not shown in the filmstrip."
        ))
    } else {
        Some(format!(
            "{not_shown} of the {images} images are not shown in the filmstrip."
        ))
    }
}

/// The entire delete is refused when it exceeds one drive's capacity (K-Q175).
pub fn delete_too_large_text(bytes: u64, capacity: u64, drive: &std::path::Path) -> String {
    let size = format_bytes(bytes);
    let limit = format_bytes(capacity);
    let root = drive.to_string_lossy();
    let drive = root.trim_end_matches(['\\', '/']);
    format!(
        "The delete is {size} on {drive}, but its Recycle Bin holds {limit}. Nothing was moved. \
         Delete fewer images at a time, for example a folder at a time."
    )
}

/// Delete Rejected Images in a catalog tab can span several folders (K-Q153).
pub fn delete_rejected_confirm_text(
    images: usize,
    files: usize,
    bytes: u64,
    folders: usize,
) -> String {
    let size = format_bytes(bytes);
    match (images, files, folders) {
        (1, 1, _) => format!(
            "Move 1 rejected image (1 file, {size}) in 1 folder to the Recycle Bin? You can restore it from the Recycle Bin in Windows."
        ),
        (1, _, _) => format!(
            "Move 1 rejected image ({files} files, {size}) in 1 folder to the Recycle Bin? You can restore it from the Recycle Bin in Windows."
        ),
        (_, _, 1) => format!(
            "Move {images} rejected images ({files} files, {size}) in 1 folder to the Recycle Bin? You can restore them from the Recycle Bin in Windows."
        ),
        _ => format!(
            "Move {images} rejected images ({files} files, {size}) in {folders} folders to the Recycle Bin? You can restore them from the Recycle Bin in Windows."
        ),
    }
}

pub fn no_rejected_in_tab_text() -> &'static str {
    "There are no rejected images in this tab."
}

/// The images that cannot be deleted, naming the first (under the question, or on the status line
/// when nothing can be deleted).
pub fn delete_refused_text(count: usize, name: &str, reason: &str) -> String {
    if count <= 1 {
        format!("{name} cannot be deleted: {reason}")
    } else {
        format!("{count} images cannot be deleted. The first: {name}: {reason}")
    }
}

/// The image files of the same name that go along without being marked (ADR 0018 B-Q18).
pub fn delete_partners_text(names: &[String], count: usize) -> String {
    if count > names.len() {
        let n = count - names.len();
        let names = names.join(", ");
        format!("These image files of the same name go along: {names} and {n} more.")
    } else if let [name] = names {
        format!("This image file of the same name goes along: {name}.")
    } else {
        let names = names.join(", ");
        format!("These image files of the same name go along: {names}.")
    }
}

/// The confirmation's button that deletes.
pub fn delete_button_text() -> &'static str {
    "Delete"
}

/// The confirmation's button that deletes nothing.
pub fn delete_cancel_text() -> &'static str {
    "Cancel"
}

/// The status-line text after `count` images went to the Recycle Bin.
pub fn deleted_text(count: usize) -> String {
    if count == 1 {
        "1 image moved to the Recycle Bin.".to_owned()
    } else {
        format!("{count} images moved to the Recycle Bin.")
    }
}

/// The status-line text when one image could not be deleted.
pub fn delete_failed_text(name: &str, reason: &str) -> String {
    format!("{name} could not be moved to the Recycle Bin: {reason}")
}

/// The status-line text when an image was deleted only in part (ADR 0018 §2.4): `left` are the
/// paths of the files still in place.
pub fn delete_partly_failed_text(name: &str, reason: &str, left: &[String]) -> String {
    let left = left.join(", ");
    format!(
        "{name} could not be moved to the Recycle Bin: {reason}. Some of its files are already \
         in the Recycle Bin; these were left: {left}."
    )
}

/// The status-line text when `count` images of a batch could not be deleted, naming the last one;
/// for one image, the same sentence as `delete_failed_text`.
pub fn deletes_failed_text(count: usize, name: &str, reason: &str) -> String {
    if count <= 1 {
        format!("{name} could not be moved to the Recycle Bin: {reason}")
    } else {
        format!("{count} images could not be moved to the Recycle Bin. The last: {name}: {reason}")
    }
}

/// The status-line text when a delete is asked for while images are being moved.
pub fn delete_while_moving_text() -> &'static str {
    "Images are still being moved. Delete again when the move is done."
}

/// The status-line text when a delete is asked for while another delete runs.
pub fn delete_running_text() -> &'static str {
    "A delete is still running. Try again when it is done."
}

/// The status-line text when "Delete Rejected Images" finds no rejected image in the active tab's
/// folder (T190).
pub fn no_rejected_text() -> &'static str {
    "There are no rejected images in this folder."
}

/// The status-line text when "Delete Rejected Images" is asked for before the folder's ratings
/// have been read (T190).
pub fn ratings_not_ready_text() -> &'static str {
    "The ratings of this folder are still being read. Try again when they are shown."
}

/// Why "Delete Rejected Images" does not delete a rejected image whose RAW+JPEG partner is not
/// rejected (ADR 0018 B-Q16, T190): a reason, used inside `delete_refused_text`.
pub fn partner_not_rejected_text() -> &'static str {
    "its RAW+JPEG partner is not rejected"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_catalog_images_and_folders() {
        assert_eq!(
            no_rejected_in_tab_text(),
            "There are no rejected images in this tab."
        );
        assert_eq!(
            delete_rejected_confirm_text(1, 1, 500, 1),
            "Move 1 rejected image (1 file, 500 B) in 1 folder to the Recycle Bin? You can restore it from the Recycle Bin in Windows."
        );
        assert_eq!(
            delete_rejected_confirm_text(1, 3, 2048, 1),
            "Move 1 rejected image (3 files, 2.0 KB) in 1 folder to the Recycle Bin? You can restore it from the Recycle Bin in Windows."
        );
        assert_eq!(
            delete_rejected_confirm_text(4, 9, 500, 1),
            "Move 4 rejected images (9 files, 500 B) in 1 folder to the Recycle Bin? You can restore them from the Recycle Bin in Windows."
        );
        assert_eq!(
            delete_rejected_confirm_text(1204, 2311, 500, 37),
            "Move 1204 rejected images (2311 files, 500 B) in 37 folders to the Recycle Bin? You can restore them from the Recycle Bin in Windows."
        );
    }

    #[test]
    fn an_oversized_delete_names_the_drive_and_both_sizes() {
        assert_eq!(
            delete_too_large_text(3 * 1024 * 1024, 2048, std::path::Path::new("D:\\")),
            "The delete is 3.0 MB on D:, but its Recycle Bin holds 2.0 KB. Nothing was moved. \
             Delete fewer images at a time, for example a folder at a time."
        );
    }

    #[test]
    fn the_confirmation_has_four_templates() {
        assert_eq!(
            delete_confirm_text(1, 1, 500),
            "Move 1 image (1 file, 500 B) to the Recycle Bin? You can restore it from the \
             Recycle Bin in Windows."
        );
        assert_eq!(
            delete_confirm_text(1, 3, 2048),
            "Move 1 image (3 files, 2.0 KB) to the Recycle Bin? You can restore it from the \
             Recycle Bin in Windows."
        );
        assert_eq!(
            delete_confirm_text(4, 9, 3 * 1024 * 1024),
            "Move 4 images (9 files, 3.0 MB) to the Recycle Bin? You can restore them from the \
             Recycle Bin in Windows."
        );
        assert_eq!(
            delete_confirm_text(0, 0, 0),
            "Move 0 images (0 files, 0 B) to the Recycle Bin? You can restore them from the \
             Recycle Bin in Windows."
        );
    }

    #[test]
    fn the_images_not_in_the_filmstrip_have_four_templates_and_none_for_zero() {
        for (not_shown, images, text) in [
            (0, 1, None),
            (0, 5, None),
            (1, 1, Some("The image is not shown in the filmstrip.")),
            (
                1,
                5,
                Some("1 of the 5 images is not shown in the filmstrip."),
            ),
            (
                3,
                5,
                Some("3 of the 5 images are not shown in the filmstrip."),
            ),
            (
                5,
                5,
                Some("None of the 5 images is shown in the filmstrip."),
            ),
            (
                2,
                2,
                Some("None of the 2 images is shown in the filmstrip."),
            ),
        ] {
            assert_eq!(
                delete_not_in_strip_text(not_shown, images).as_deref(),
                text,
                "{not_shown} of {images}"
            );
        }
    }

    #[test]
    fn the_texts_with_a_count_with_one_and_with_more() {
        assert_eq!(
            delete_refused_text(1, "IMG_001.ARW", "the drive is a memory card"),
            "IMG_001.ARW cannot be deleted: the drive is a memory card"
        );
        assert_eq!(
            delete_refused_text(3, "IMG_001.ARW", "the drive is a memory card"),
            "3 images cannot be deleted. The first: IMG_001.ARW: the drive is a memory card"
        );
        assert_eq!(
            delete_partners_text(&["IMG_001.JPG".to_owned()], 1),
            "This image file of the same name goes along: IMG_001.JPG."
        );
        assert_eq!(
            delete_partners_text(&["IMG_001.JPG".to_owned(), "IMG_001.TIF".to_owned()], 2),
            "These image files of the same name go along: IMG_001.JPG, IMG_001.TIF."
        );
        assert_eq!(deleted_text(1), "1 image moved to the Recycle Bin.");
        assert_eq!(deleted_text(2), "2 images moved to the Recycle Bin.");
        assert_eq!(deleted_text(12), "12 images moved to the Recycle Bin.");
        assert_eq!(
            deletes_failed_text(1, "IMG_001.ARW", "the file is open in another program"),
            "IMG_001.ARW could not be moved to the Recycle Bin: the file is open in another \
             program"
        );
        assert_eq!(
            deletes_failed_text(3, "IMG_003.ARW", "the file does not exist"),
            "3 images could not be moved to the Recycle Bin. The last: IMG_003.ARW: the file \
             does not exist"
        );
    }

    #[test]
    fn partners_name_one_or_ten_and_count_the_rest() {
        let names = [
            "a.jpg", "b.jpg", "c.jpg", "d.jpg", "e.jpg", "f.jpg", "g.jpg", "h.jpg", "i.jpg",
            "j.jpg",
        ]
        .map(str::to_owned);
        assert_eq!(
            delete_partners_text(&names[..1], 1),
            "This image file of the same name goes along: a.jpg."
        );
        assert_eq!(
            delete_partners_text(&names, 10),
            "These image files of the same name go along: a.jpg, b.jpg, c.jpg, d.jpg, e.jpg, f.jpg, g.jpg, h.jpg, i.jpg, j.jpg."
        );
        assert_eq!(
            delete_partners_text(&names, 11),
            "These image files of the same name go along: a.jpg, b.jpg, c.jpg, d.jpg, e.jpg, f.jpg, g.jpg, h.jpg, i.jpg, j.jpg and 1 more."
        );
    }

    #[test]
    fn the_texts_without_a_count() {
        assert_eq!(delete_title_text(), "Delete to Recycle Bin");
        assert_eq!(delete_button_text(), "Delete");
        assert_eq!(delete_cancel_text(), "Cancel");
        assert_eq!(
            delete_failed_text("IMG_001.xmp", "the file is open in another program"),
            "IMG_001.xmp could not be moved to the Recycle Bin: the file is open in another \
             program"
        );
        assert_eq!(
            delete_partly_failed_text(
                "IMG_001.xmp",
                "the file is open in another program",
                &[
                    "D:\\x\\IMG_001.xmp".to_owned(),
                    "D:\\x\\IMG_001.JPG".to_owned()
                ]
            ),
            "IMG_001.xmp could not be moved to the Recycle Bin: the file is open in another \
             program. Some of its files are already in the Recycle Bin; these were left: \
             D:\\x\\IMG_001.xmp, D:\\x\\IMG_001.JPG."
        );
        assert_eq!(
            delete_while_moving_text(),
            "Images are still being moved. Delete again when the move is done."
        );
        assert_eq!(
            delete_running_text(),
            "A delete is still running. Try again when it is done."
        );
    }

    #[test]
    fn the_texts_of_delete_rejected_images() {
        assert_eq!(
            no_rejected_text(),
            "There are no rejected images in this folder."
        );
        assert_eq!(
            ratings_not_ready_text(),
            "The ratings of this folder are still being read. Try again when they are shown."
        );
        assert_eq!(
            partner_not_rejected_text(),
            "its RAW+JPEG partner is not rejected"
        );
        assert_eq!(
            delete_refused_text(1, "IMG_001.ARW", partner_not_rejected_text()),
            "IMG_001.ARW cannot be deleted: its RAW+JPEG partner is not rejected"
        );
    }
}
