//! The texts of deleting a folder to the Recycle Bin (ADR 0035 §2.10; `docs/tasks/README.md`
//! rule 13): whole sentences, the singular and the plural in the same function. The question names
//! the folder by its name, with the full path on a line of its own under it (FO-Q52); every other
//! sentence names it by the shell's path. The buttons are `deletes_text`'s Delete and Cancel.
//!
//! A sentence that ends in a system's error text has no full stop of its own, since that text may
//! end in one. No text says that something is in the Recycle Bin when the disk has not shown it.
//! The texts for the types of `rawstride_metadata::folder_delete` are built on Windows only, as
//! that module is.

use std::path::Path;

use rawstride_catalog::CatalogError;
#[cfg(windows)]
use rawstride_core::format_bytes;
#[cfg(windows)]
use rawstride_metadata::DeleteRefusal;
#[cfg(windows)]
use rawstride_metadata::folder::Refusal;
#[cfg(windows)]
use rawstride_metadata::folder_delete::{Look, Outcome, Place, Reason, Refused};

use crate::folder_change_text::{FolderText, folder_text};

/// The most items left in the folder that a result names.
#[cfg(windows)]
const NAMED_ITEMS: usize = 5;

/// The menu item.
pub fn delete_folder_menu_text() -> &'static str {
    "Delete Folder…"
}

/// The window's title.
pub fn delete_folder_title_text() -> &'static str {
    "Delete Folder"
}

/// The window's line while the folder's contents are counted.
pub fn delete_folder_counting_text(folder: &Path) -> String {
    format!("Counting what {} holds…", folder.display())
}

/// The question, with what the folder holds. The folder's path (`delete_folder_path_text`) stands
/// under it, then the links and the names of other files, when there are any. A folder that holds
/// only links is not called empty.
#[cfg(windows)]
pub fn delete_folder_question_text(look: &Look) -> String {
    let name = look
        .folder
        .file_name()
        .unwrap_or(look.folder.as_os_str())
        .to_string_lossy();
    if (look.images, look.other_files, look.subfolders) == (0, 0, 0) {
        return if look.links == 0 {
            format!(
                "Move the empty folder {name} to the Recycle Bin? You can restore it from the \
                 Recycle Bin in Windows."
            )
        } else {
            format!(
                "Move the folder {name} to the Recycle Bin? It holds no images, other files or \
                 subfolders. You can restore it from the Recycle Bin in Windows."
            )
        };
    }
    let images = match look.images {
        1 => "1 image".to_owned(),
        n => format!("{n} images"),
    };
    let other_files = match look.other_files {
        1 => "1 other file".to_owned(),
        n => format!("{n} other files"),
    };
    let subfolders = match look.subfolders {
        1 => "1 subfolder".to_owned(),
        n => format!("{n} subfolders"),
    };
    let size = format_bytes(look.bytes);
    format!(
        "Move the folder {name} to the Recycle Bin? It holds {images}, {other_files} and \
         {subfolders} ({size}). You can restore it from the Recycle Bin in Windows."
    )
}

/// The line of its own under the question: the folder's full path (FO-Q52).
pub fn delete_folder_path_text(folder: &Path) -> String {
    folder.display().to_string()
}

/// The line about the folder's links; `None` without any.
pub fn delete_folder_links_text(folder: &Path, links: usize) -> Option<String> {
    let folder = folder.display();
    match links {
        0 => None,
        1 => Some(format!(
            "{folder} holds 1 link (a junction or symbolic link). The link itself goes along; it \
             is not followed."
        )),
        n => Some(format!(
            "{folder} holds {n} links (junctions or symbolic links). The links themselves go \
             along; they are not followed."
        )),
    }
}

/// The line that names other files: `names` are the first of `count`. `None` without names.
pub fn delete_folder_names_text(folder: &Path, names: &[String], count: usize) -> Option<String> {
    let folder = folder.display();
    let more = count.saturating_sub(names.len());
    match names {
        [] => None,
        [name] if more == 0 => Some(format!("{folder} holds this other file: {name}.")),
        _ => {
            let names = names.join(", ");
            Some(if more == 0 {
                format!("{folder} holds these other files: {names}.")
            } else {
                format!("{folder} holds these other files: {names} and {more} more.")
            })
        }
    }
}

/// The line over the question asked again, when the contents were no longer those it showed
/// (FO-Q46).
pub fn delete_folder_changed_text(folder: &Path) -> String {
    format!(
        "The contents of {} have changed, so nothing was deleted. The question is asked again \
         with what the folder holds now.",
        folder.display()
    )
}

/// Why `folder` cannot be deleted: one sentence for each reason, with the item it is about.
#[cfg(windows)]
pub fn delete_folder_refused_text(folder: &Path, refused: &Refused) -> String {
    let shown = folder.display();
    // An item that is the folder itself is not named twice.
    let item = refused
        .item
        .as_deref()
        .filter(|item| *item != folder)
        .map(Path::display);
    match (&refused.reason, item) {
        (Reason::Cancelled, _) => {
            format!("The deletion of {shown} was cancelled, and nothing was deleted.")
        }
        (Reason::InvalidPath, _) => format!(
            "{shown} cannot be deleted: Windows could read its path as another folder's. Use File \
             Explorer."
        ),
        (Reason::Folder(refusal), _) => folder_refusal_text(folder, refusal),
        (Reason::RecycleBin(refusal), _) => {
            let reason = recycle_reason(refusal);
            format!("{shown} cannot be moved to the Recycle Bin: {reason}")
        }
        (Reason::InRecycleBin, _) => {
            format!("{shown} cannot be deleted: it is or lies in a drive's Recycle Bin.")
        }
        (Reason::PathTooLong, None) => {
            format!("{shown} cannot be deleted: its path is too long for the Recycle Bin.")
        }
        (Reason::PathTooLong, Some(item)) => format!(
            "{shown} cannot be deleted: the path of {item} is too long for the Recycle Bin."
        ),
        (Reason::Unreadable(error), None) => {
            format!("{shown} cannot be deleted: the folder could not be read: {error}")
        }
        (Reason::Unreadable(error), Some(item)) => {
            format!("{shown} cannot be deleted: {item} could not be read: {error}")
        }
        (Reason::OnlyInCloud, None) => format!(
            "{shown} cannot be deleted: the folder is only in the cloud and may not reach this \
             computer's Recycle Bin. Download it first, or delete it in File Explorer."
        ),
        (Reason::OnlyInCloud, Some(item)) => format!(
            "{shown} cannot be deleted: {item} is only in the cloud and may not reach this \
             computer's Recycle Bin. Download it first, or delete the folder in File Explorer."
        ),
        (Reason::Protected(place), _) => protected_text(folder, *place),
        (Reason::PlaceUnknown(place, error), _) => place_unknown_text(folder, *place, error),
        (Reason::OpenElsewhere, None) => {
            format!("{shown} cannot be deleted: the folder is open in another program.")
        }
        (Reason::OpenElsewhere, Some(item)) => {
            format!("{shown} cannot be deleted: {item} is open in another program.")
        }
    }
}

/// `Reason::Folder`: what the checks of the folder itself found.
#[cfg(windows)]
fn folder_refusal_text(folder: &Path, refusal: &Refusal) -> String {
    let shown = folder.display();
    match refusal {
        Refusal::Missing => format!("{shown} cannot be deleted: the folder no longer exists."),
        Refusal::NotFolder => format!("{shown} cannot be deleted: it is not a folder."),
        Refusal::Root => format!("{shown} is the root of a drive and cannot be deleted."),
        Refusal::Link => format!(
            "{shown} is a link (a junction or symbolic link) and cannot be deleted in RawStride; \
             use File Explorer."
        ),
        Refusal::SourceCard => format!("{shown} is on a memory card and cannot be deleted."),
        Refusal::OpenFile => {
            format!("{shown} cannot be deleted: it is in use by another program.")
        }
        Refusal::OpenFileOrPermissionDenied => format!(
            "{shown} cannot be deleted: it is in use by another program, or you do not have \
             permission to open it."
        ),
        Refusal::WriteProtected => {
            format!("{shown} cannot be deleted: the drive is write-protected.")
        }
        Refusal::DriveGone => {
            format!("{shown} cannot be deleted: its drive is no longer connected.")
        }
        Refusal::Other(error) => format!("{shown} cannot be deleted: {error}"),
        // About a new name or a destination, which a delete does not have.
        Refusal::InvalidName(_)
        | Refusal::TargetCard
        | Refusal::DifferentDrive
        | Refusal::Itself
        | Refusal::Inside
        | Refusal::CurrentParent
        | Refusal::Taken => format!(
            "{shown} cannot be deleted: Windows gave an unexpected answer when the folder was \
             checked."
        ),
    }
}

/// `Reason::Protected` (FO-Q43, FO-Q47): a folder inside the first five is protected too.
#[cfg(windows)]
fn protected_text(folder: &Path, place: Place) -> String {
    let folder = folder.display();
    match place {
        Place::Windows => {
            format!("{folder} cannot be deleted: it is, holds or lies in the Windows folder.")
        }
        Place::ProgramFiles => {
            format!("{folder} cannot be deleted: it is, holds or lies in the folder Program Files.")
        }
        Place::ProgramFilesX86 => format!(
            "{folder} cannot be deleted: it is, holds or lies in the folder Program Files (x86)."
        ),
        Place::Program => format!(
            "{folder} cannot be deleted: it is, holds or lies in the folder RawStride runs from."
        ),
        Place::Data => format!(
            "{folder} cannot be deleted: it is, holds or lies in the folder where RawStride keeps \
             its data."
        ),
        Place::Profile => {
            format!("{folder} cannot be deleted: it is or holds your user folder in Windows.")
        }
        Place::Pictures => format!(
            "{folder} cannot be deleted: it is or holds your Pictures folder. A folder inside \
             Pictures can be deleted."
        ),
        Place::Documents => format!(
            "{folder} cannot be deleted: it is or holds your Documents folder. A folder inside \
             Documents can be deleted."
        ),
        Place::Desktop => format!(
            "{folder} cannot be deleted: it is or holds your Desktop folder. A folder on the \
             desktop can be deleted."
        ),
    }
}

/// `Reason::PlaceUnknown`: without the place, RawStride cannot tell that the folder is not it.
#[cfg(windows)]
fn place_unknown_text(folder: &Path, place: Place, error: &str) -> String {
    let folder = folder.display();
    match place {
        Place::Windows => format!(
            "{folder} cannot be deleted: RawStride could not find out where the Windows folder \
             is: {error}"
        ),
        Place::ProgramFiles => format!(
            "{folder} cannot be deleted: RawStride could not find out where the folder Program \
             Files is: {error}"
        ),
        Place::ProgramFilesX86 => format!(
            "{folder} cannot be deleted: RawStride could not find out where the folder Program \
             Files (x86) is: {error}"
        ),
        Place::Program => format!(
            "{folder} cannot be deleted: RawStride could not find out which folder it runs from: \
             {error}"
        ),
        Place::Data => format!(
            "{folder} cannot be deleted: RawStride could not find out where it keeps its data: \
             {error}"
        ),
        Place::Profile => format!(
            "{folder} cannot be deleted: RawStride could not find out where your user folder in \
             Windows is: {error}"
        ),
        Place::Pictures => format!(
            "{folder} cannot be deleted: RawStride could not find out where your Pictures folder \
             is: {error}"
        ),
        Place::Documents => format!(
            "{folder} cannot be deleted: RawStride could not find out where your Documents folder \
             is: {error}"
        ),
        Place::Desktop => format!(
            "{folder} cannot be deleted: RawStride could not find out where your Desktop folder \
             is: {error}"
        ),
    }
}

/// Why the folder did not go to the Recycle Bin: the end of a sentence that names the folder, with
/// the full stop when it is RawStride's own wording.
#[cfg(windows)]
fn recycle_reason(refusal: &DeleteRefusal) -> String {
    match refusal {
        DeleteRefusal::Card => "it is on a memory card.".to_owned(),
        DeleteRefusal::NoRecycleBin => "its drive has no Recycle Bin.".to_owned(),
        DeleteRefusal::RecycleBinOff => "the Recycle Bin is turned off for its drive.".to_owned(),
        DeleteRefusal::TooLarge { bytes, capacity } => {
            let size = format_bytes(*bytes);
            let limit = format_bytes(*capacity);
            format!("its files take {size}, and the drive's Recycle Bin holds {limit}.")
        }
        DeleteRefusal::RecycleBinUnknown(error) => {
            format!("the Recycle Bin's settings for its drive could not be read: {error}")
        }
        DeleteRefusal::Missing => "the folder was not found.".to_owned(),
        DeleteRefusal::NotAFile => "it is not an ordinary folder.".to_owned(),
        DeleteRefusal::OpenElsewhere => {
            "something in the folder is open in another program.".to_owned()
        }
        DeleteRefusal::NotOneFolder => "its contents are not all in one folder.".to_owned(),
        DeleteRefusal::PathTooLong => {
            "its path, or a path in it, is too long for the Recycle Bin.".to_owned()
        }
        DeleteRefusal::Unsupported => {
            "RawStride can use the Recycle Bin only on Windows.".to_owned()
        }
        DeleteRefusal::Failed(error) => error.clone(),
    }
}

/// `folder` is refused while an import runs (ADR 0035 §2.5, FO-Q50).
pub fn delete_folder_import_running_text(folder: &Path) -> String {
    format!(
        "{} cannot be deleted while an import is running: it is, holds or lies inside the \
         import's destination, backup or source.",
        folder.display()
    )
}

/// An import is refused while `folder`, which it would read from, is being deleted (FO-Q50).
pub fn import_folder_deleting_text(folder: &Path) -> String {
    format!(
        "The import cannot start while {} is being deleted: its source is, holds or lies inside \
         that folder.",
        folder.display()
    )
}

/// An import is refused while `folder`, where it would write, is being deleted.
pub fn import_into_deleting_text(folder: &Path) -> String {
    format!(
        "The import cannot start while {} is being deleted: its destination or backup folder is, \
         holds or lies inside that folder.",
        folder.display()
    )
}

/// A command refused while a folder is being deleted, with `reason` as the shell gives it for a
/// rename or a move.
pub fn delete_folder_blocks_text(reason: FolderText<'_>) -> String {
    match reason {
        FolderText::Writing => "Cannot write to images in a folder being deleted.",
        FolderText::Reject => "Cannot reject images while a folder is being deleted.",
        FolderText::Pick => "Cannot move images to Picked while a folder is being deleted.",
        FolderText::Delete => "Cannot delete images while a folder is being deleted.",
        FolderText::Undo => "Cannot undo a move while a folder is being deleted.",
        reason => return folder_text(reason),
    }
    .to_owned()
}

/// The thread that counts what `folder` holds ended without an answer.
pub fn delete_folder_count_stopped_text(folder: &Path) -> String {
    format!(
        "{} was not deleted: RawStride could not count what it holds.",
        folder.display()
    )
}

/// A reader still has a file in `folder` open after the wait for it.
pub fn delete_folder_reading_text(folder: &Path) -> String {
    format!(
        "{} was not deleted: RawStride is probably still reading a file in it.",
        folder.display()
    )
}

/// The watches on `folder` did not end in time.
pub fn delete_folder_watching_text(folder: &Path) -> String {
    format!(
        "{} was not deleted: RawStride could not stop watching it in time.",
        folder.display()
    )
}

/// RawStride was started in `folder`, which Windows then keeps in use.
pub fn delete_folder_started_inside_text(folder: &Path) -> String {
    format!(
        "{} cannot be deleted: RawStride was started in that folder or in a folder inside it.",
        folder.display()
    )
}

/// `folder` is deleted, but the catalog's change failed.
pub fn delete_folder_catalog_failed_text(folder: &Path, error: &CatalogError) -> String {
    let error = error.to_string();
    let error = error.trim_end_matches('.');
    format!(
        "{} was deleted, but the catalog could not remove its images: {error}.",
        folder.display()
    )
}

/// `folder` is deleted, but the favorites and recent folders without it could not be saved.
pub fn delete_folder_save_failed_text(folder: &Path, error: &str) -> String {
    format!(
        "{} was deleted, but RawStride could not save its lists of folders: {error}",
        folder.display()
    )
}

/// `folder` waits for catalog work on its disk (FO-Q24).
pub fn delete_folder_catalog_wait_text(folder: &Path) -> String {
    format!(
        "{} will be deleted when the catalog has finished checking and reading images on its disk.",
        folder.display()
    )
}

/// The line while the folder is deleted.
pub fn delete_folder_running_text(folder: &Path) -> String {
    format!("Moving {} to the Recycle Bin…", folder.display())
}

/// Why closing RawStride waits (FO-Q51).
pub fn delete_folder_closing_text(folder: &Path) -> String {
    format!(
        "RawStride is moving {} to the Recycle Bin and will close when that is done.",
        folder.display()
    )
}

/// What the delete of `folder` did. Items that a partial delete took are only "no longer in the
/// folder": where they are is not known.
#[cfg(windows)]
pub fn delete_folder_result_text(folder: &Path, outcome: &Outcome) -> String {
    let shown = folder.display();
    match outcome {
        Outcome::Gone => format!("Moved {shown} to the Recycle Bin."),
        Outcome::Differs(_) => delete_folder_changed_text(folder),
        Outcome::StillThere {
            reason,
            missing,
            left,
        } => {
            let reason = recycle_reason(reason);
            if missing.is_empty() {
                return format!(
                    "{shown} was not moved to the Recycle Bin, and nothing in it was deleted: \
                     {reason}"
                );
            }
            let names = left
                .iter()
                .take(NAMED_ITEMS)
                .map(|item| {
                    item.strip_prefix(folder)
                        .unwrap_or(item)
                        .display()
                        .to_string()
                })
                .collect::<Vec<_>>()
                .join(", ");
            match left.len() {
                0 => format!(
                    "{shown} is still there but empty; what it held is no longer in the folder. \
                     The folder itself was not moved to the Recycle Bin: {reason}"
                ),
                1 => format!(
                    "{shown} was deleted only in part. Some of what it held is no longer in the \
                     folder, and 1 item is left: {names}. The rest was not deleted: {reason}"
                ),
                n if n <= NAMED_ITEMS => format!(
                    "{shown} was deleted only in part. Some of what it held is no longer in the \
                     folder, and {n} items are left: {names}. The rest was not deleted: {reason}"
                ),
                n => {
                    let more = n.saturating_sub(NAMED_ITEMS);
                    format!(
                        "{shown} was deleted only in part. Some of what it held is no longer in \
                         the folder, and {n} items are left: {names} and {more} more. The rest \
                         was not deleted: {reason}"
                    )
                }
            }
        }
        Outcome::Unknown { reason: None } => format!(
            "RawStride could not see whether {shown} was deleted. Look for it in File Explorer and \
             in the Recycle Bin."
        ),
        Outcome::Unknown {
            reason: Some(reason),
        } => {
            let reason = recycle_reason(reason);
            format!(
                "RawStride could not see whether {shown} was deleted. Look for it in File Explorer \
                 and in the Recycle Bin. The delete reported a problem: {reason}"
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = r"D:\Photos\Sommar";

    fn folder() -> &'static Path {
        Path::new(FOLDER)
    }

    #[test]
    fn a_command_refused_during_a_delete_says_deleted_and_never_renamed_or_moved() {
        for (reason, expected) in [
            (
                FolderText::Writing,
                "Cannot write to images in a folder being deleted.",
            ),
            (
                FolderText::Reject,
                "Cannot reject images while a folder is being deleted.",
            ),
            (
                FolderText::Pick,
                "Cannot move images to Picked while a folder is being deleted.",
            ),
            (
                FolderText::Delete,
                "Cannot delete images while a folder is being deleted.",
            ),
            (
                FolderText::Undo,
                "Cannot undo a move while a folder is being deleted.",
            ),
        ] {
            assert_eq!(delete_folder_blocks_text(reason), expected);
        }
    }

    #[test]
    fn what_stops_a_delete_or_its_follow_up_names_the_folder() {
        for (text, expected) in [
            (
                delete_folder_count_stopped_text(folder()),
                r"D:\Photos\Sommar was not deleted: RawStride could not count what it holds.",
            ),
            (
                delete_folder_reading_text(folder()),
                r"D:\Photos\Sommar was not deleted: RawStride is probably still reading a file in it.",
            ),
            (
                delete_folder_watching_text(folder()),
                r"D:\Photos\Sommar was not deleted: RawStride could not stop watching it in time.",
            ),
            (
                delete_folder_started_inside_text(folder()),
                r"D:\Photos\Sommar cannot be deleted: RawStride was started in that folder or in a folder inside it.",
            ),
            (
                delete_folder_save_failed_text(folder(), "Access is denied."),
                r"D:\Photos\Sommar was deleted, but RawStride could not save its lists of folders: Access is denied.",
            ),
            (
                import_into_deleting_text(folder()),
                r"The import cannot start while D:\Photos\Sommar is being deleted: its destination or backup folder is, holds or lies inside that folder.",
            ),
        ] {
            assert_eq!(text, expected);
        }
        let failed = delete_folder_catalog_failed_text(folder(), &CatalogError::Closed);
        assert!(
            failed.starts_with(
                r"D:\Photos\Sommar was deleted, but the catalog could not remove its images: "
            ) && failed.ends_with('.')
                && !failed.ends_with(".."),
            "{failed}"
        );
    }

    #[test]
    fn the_menu_item_the_title_and_the_lines_without_a_result() {
        assert_eq!(delete_folder_menu_text(), "Delete Folder…");
        assert_eq!(delete_folder_title_text(), "Delete Folder");
        assert_eq!(
            delete_folder_counting_text(folder()),
            r"Counting what D:\Photos\Sommar holds…"
        );
        assert_eq!(delete_folder_path_text(folder()), FOLDER);
        assert_eq!(
            delete_folder_changed_text(folder()),
            r"The contents of D:\Photos\Sommar have changed, so nothing was deleted. The question is asked again with what the folder holds now."
        );
        assert_eq!(
            delete_folder_import_running_text(folder()),
            r"D:\Photos\Sommar cannot be deleted while an import is running: it is, holds or lies inside the import's destination, backup or source."
        );
        assert_eq!(
            import_folder_deleting_text(folder()),
            r"The import cannot start while D:\Photos\Sommar is being deleted: its source is, holds or lies inside that folder."
        );
        assert_eq!(
            delete_folder_catalog_wait_text(folder()),
            r"D:\Photos\Sommar will be deleted when the catalog has finished checking and reading images on its disk."
        );
        assert_eq!(
            delete_folder_running_text(folder()),
            r"Moving D:\Photos\Sommar to the Recycle Bin…"
        );
        assert_eq!(
            delete_folder_closing_text(folder()),
            r"RawStride is moving D:\Photos\Sommar to the Recycle Bin and will close when that is done."
        );
    }

    #[test]
    fn the_links_have_a_sentence_of_their_own() {
        assert_eq!(delete_folder_links_text(folder(), 0), None);
        assert_eq!(
            delete_folder_links_text(folder(), 1).as_deref(),
            Some(
                r"D:\Photos\Sommar holds 1 link (a junction or symbolic link). The link itself goes along; it is not followed."
            )
        );
        assert_eq!(
            delete_folder_links_text(folder(), 2).as_deref(),
            Some(
                r"D:\Photos\Sommar holds 2 links (junctions or symbolic links). The links themselves go along; they are not followed."
            )
        );
    }

    #[test]
    fn the_other_files_are_named_and_the_rest_counted() {
        let names = ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"].map(str::to_owned);
        assert_eq!(delete_folder_names_text(folder(), &[], 0), None);
        for (names, count, end) in [
            (&names[..1], 1, "this other file: a.txt."),
            (&names[..2], 2, "these other files: a.txt, b.txt."),
            (
                &names[..],
                5,
                "these other files: a.txt, b.txt, c.txt, d.txt, e.txt.",
            ),
            (
                &names[..],
                6,
                "these other files: a.txt, b.txt, c.txt, d.txt, e.txt and 1 more.",
            ),
            (
                &names[..],
                38,
                "these other files: a.txt, b.txt, c.txt, d.txt, e.txt and 33 more.",
            ),
        ] {
            assert_eq!(
                delete_folder_names_text(folder(), names, count),
                Some(format!("{FOLDER} holds {end}"))
            );
        }
    }

    #[cfg(windows)]
    mod windows {
        use std::path::PathBuf;

        use rawstride_metadata::folder::NameError;

        use super::*;

        fn look(images: usize, other_files: usize, subfolders: usize, links: usize) -> Look {
            Look {
                folder: folder().to_path_buf(),
                images,
                other_files,
                subfolders,
                links,
                bytes: 2048,
                ..Look::default()
            }
        }

        fn question(images: usize, other_files: usize, subfolders: usize) -> String {
            delete_folder_question_text(&look(images, other_files, subfolders, 0))
        }

        #[test]
        fn the_question_gives_each_number_in_the_singular_and_the_plural() {
            assert_eq!(
                delete_folder_question_text(&Look {
                    bytes: 19_542_101_197,
                    ..look(412, 38, 3, 0)
                }),
                "Move the folder Sommar to the Recycle Bin? It holds 412 images, 38 other files \
                 and 3 subfolders (18.2 GB). You can restore it from the Recycle Bin in Windows."
            );
            for (numbers, held) in [
                ((0, 1, 2), "0 images, 1 other file and 2 subfolders"),
                ((1, 2, 0), "1 image, 2 other files and 0 subfolders"),
                ((2, 0, 1), "2 images, 0 other files and 1 subfolder"),
            ] {
                assert_eq!(
                    question(numbers.0, numbers.1, numbers.2),
                    format!(
                        "Move the folder Sommar to the Recycle Bin? It holds {held} (2.0 KB). You \
                         can restore it from the Recycle Bin in Windows."
                    )
                );
            }
        }

        #[test]
        fn only_a_folder_without_anything_is_called_empty() {
            assert_eq!(
                question(0, 0, 0),
                "Move the empty folder Sommar to the Recycle Bin? You can restore it from the \
                 Recycle Bin in Windows."
            );
            assert_eq!(
                delete_folder_question_text(&look(0, 0, 0, 1)),
                "Move the folder Sommar to the Recycle Bin? It holds no images, other files or \
                 subfolders. You can restore it from the Recycle Bin in Windows."
            );
            for text in [question(1, 0, 0), question(0, 1, 0), question(0, 0, 1)] {
                assert!(!text.contains("empty"), "{text}");
            }
        }

        /// Every `DeleteRefusal`. The match makes a new variant stop the build here.
        fn delete_refusals() -> Vec<DeleteRefusal> {
            let all = vec![
                DeleteRefusal::Card,
                DeleteRefusal::NoRecycleBin,
                DeleteRefusal::RecycleBinOff,
                DeleteRefusal::TooLarge {
                    bytes: 3 * 1024 * 1024,
                    capacity: 2048,
                },
                DeleteRefusal::RecycleBinUnknown("Access is denied.".into()),
                DeleteRefusal::Missing,
                DeleteRefusal::NotAFile,
                DeleteRefusal::OpenElsewhere,
                DeleteRefusal::NotOneFolder,
                DeleteRefusal::PathTooLong,
                DeleteRefusal::Unsupported,
                DeleteRefusal::Failed("Windows reported error 0x20.".into()),
            ];
            for refusal in &all {
                match refusal {
                    DeleteRefusal::Card
                    | DeleteRefusal::NoRecycleBin
                    | DeleteRefusal::RecycleBinOff
                    | DeleteRefusal::TooLarge { .. }
                    | DeleteRefusal::RecycleBinUnknown(_)
                    | DeleteRefusal::Missing
                    | DeleteRefusal::NotAFile
                    | DeleteRefusal::OpenElsewhere
                    | DeleteRefusal::NotOneFolder
                    | DeleteRefusal::PathTooLong
                    | DeleteRefusal::Unsupported
                    | DeleteRefusal::Failed(_) => {}
                }
            }
            all
        }

        /// Each text names the folder by its path, and no two are alike.
        fn assert_own_sentences(texts: &[String]) {
            for (index, text) in texts.iter().enumerate() {
                assert!(text.contains(FOLDER), "{text}");
                assert!(!texts[..index].contains(text), "repeated: {text}");
                assert!(
                    !text.contains("renamed") && !text.contains("bytes"),
                    "{text}"
                );
            }
        }

        fn refused(reason: Reason) -> String {
            delete_folder_refused_text(folder(), &Refused { reason, item: None })
        }

        #[test]
        fn every_reason_gives_its_own_sentence_naming_the_folder() {
            let mut reasons = vec![
                Reason::Cancelled,
                Reason::InvalidPath,
                Reason::InRecycleBin,
                Reason::PathTooLong,
                Reason::Unreadable("Access is denied.".into()),
                Reason::OnlyInCloud,
                Reason::OpenElsewhere,
            ];
            reasons.extend(
                [
                    Refusal::Missing,
                    Refusal::NotFolder,
                    Refusal::Root,
                    Refusal::Link,
                    Refusal::SourceCard,
                    Refusal::OpenFile,
                    Refusal::OpenFileOrPermissionDenied,
                    Refusal::WriteProtected,
                    Refusal::DriveGone,
                    Refusal::Other("The device is not ready.".into()),
                    Refusal::Taken,
                ]
                .map(Reason::Folder),
            );
            reasons.extend(delete_refusals().into_iter().map(Reason::RecycleBin));
            reasons.extend(Place::ALL.map(Reason::Protected));
            reasons.extend(Place::ALL.map(|place| Reason::PlaceUnknown(place, "no answer".into())));
            let texts: Vec<String> = reasons.into_iter().map(refused).collect();
            assert_own_sentences(&texts);

            // A new name or a destination, which a delete does not have, has one sentence.
            for refusal in [
                Refusal::InvalidName(NameError::Empty),
                Refusal::TargetCard,
                Refusal::DifferentDrive,
                Refusal::Itself,
                Refusal::Inside,
                Refusal::CurrentParent,
            ] {
                assert_eq!(
                    refused(Reason::Folder(refusal)),
                    refused(Reason::Folder(Refusal::Taken))
                );
            }
        }

        #[test]
        fn a_reason_about_an_item_names_it_once() {
            let item = folder().join("Dag 1").join("a.ARW");
            for (reason, expected) in [
                (
                    Reason::PathTooLong,
                    r"D:\Photos\Sommar cannot be deleted: the path of D:\Photos\Sommar\Dag 1\a.ARW is too long for the Recycle Bin.",
                ),
                (
                    Reason::Unreadable("Access is denied.".into()),
                    r"D:\Photos\Sommar cannot be deleted: D:\Photos\Sommar\Dag 1\a.ARW could not be read: Access is denied.",
                ),
                (
                    Reason::OnlyInCloud,
                    r"D:\Photos\Sommar cannot be deleted: D:\Photos\Sommar\Dag 1\a.ARW is only in the cloud and may not reach this computer's Recycle Bin. Download it first, or delete the folder in File Explorer.",
                ),
                (
                    Reason::OpenElsewhere,
                    r"D:\Photos\Sommar cannot be deleted: D:\Photos\Sommar\Dag 1\a.ARW is open in another program.",
                ),
            ] {
                let about = |item: PathBuf| {
                    delete_folder_refused_text(
                        folder(),
                        &Refused {
                            reason: reason.clone(),
                            item: Some(item),
                        },
                    )
                };
                assert_eq!(about(item.clone()), expected);
                let itself = about(folder().to_path_buf());
                assert_eq!(itself, refused(reason.clone()));
                assert_eq!(itself.matches(FOLDER).count(), 1, "{itself}");
            }
        }

        #[test]
        fn a_size_is_written_as_in_the_question() {
            assert_eq!(
                refused(Reason::RecycleBin(DeleteRefusal::TooLarge {
                    bytes: 3 * 1024 * 1024,
                    capacity: 2048,
                })),
                r"D:\Photos\Sommar cannot be moved to the Recycle Bin: its files take 3.0 MB, and the drive's Recycle Bin holds 2.0 KB."
            );
        }

        fn items(names: &[&str]) -> Vec<PathBuf> {
            names.iter().map(|name| folder().join(name)).collect()
        }

        fn still_there(reason: DeleteRefusal, missing: &[&str], left: &[&str]) -> String {
            delete_folder_result_text(
                folder(),
                &Outcome::StillThere {
                    reason,
                    missing: items(missing),
                    left: items(left),
                },
            )
        }

        #[test]
        fn each_result_has_its_text() {
            let failed = || DeleteRefusal::OpenElsewhere;
            assert_eq!(
                delete_folder_result_text(folder(), &Outcome::Gone),
                r"Moved D:\Photos\Sommar to the Recycle Bin."
            );
            assert_eq!(
                delete_folder_result_text(folder(), &Outcome::Differs(Box::default())),
                delete_folder_changed_text(folder())
            );
            assert_eq!(
                still_there(failed(), &[], &["a.ARW"]),
                r"D:\Photos\Sommar was not moved to the Recycle Bin, and nothing in it was deleted: something in the folder is open in another program."
            );
            // An empty folder that is still there is whole.
            assert_eq!(
                still_there(failed(), &[], &[]),
                still_there(failed(), &[], &["a.ARW"])
            );
            assert_eq!(
                still_there(failed(), &["a.ARW"], &[]),
                r"D:\Photos\Sommar is still there but empty; what it held is no longer in the folder. The folder itself was not moved to the Recycle Bin: something in the folder is open in another program."
            );
            let part = |left: &str| {
                format!(
                    "{FOLDER} was deleted only in part. Some of what it held is no longer in the \
                     folder, and {left}. The rest was not deleted: something in the folder is \
                     open in another program."
                )
            };
            let names = ["b", r"Dag 1\c", "d", "e", "f", "g", "h"];
            for (count, left) in [
                (1, "1 item is left: b"),
                (2, r"2 items are left: b, Dag 1\c"),
                (5, r"5 items are left: b, Dag 1\c, d, e, f"),
                (6, r"6 items are left: b, Dag 1\c, d, e, f and 1 more"),
                (7, r"7 items are left: b, Dag 1\c, d, e, f and 2 more"),
            ] {
                assert_eq!(
                    still_there(failed(), &["a.ARW"], &names[..count]),
                    part(left)
                );
            }
            assert_eq!(
                delete_folder_result_text(folder(), &Outcome::Unknown { reason: None }),
                r"RawStride could not see whether D:\Photos\Sommar was deleted. Look for it in File Explorer and in the Recycle Bin."
            );
            assert_eq!(
                delete_folder_result_text(
                    folder(),
                    &Outcome::Unknown {
                        reason: Some(failed())
                    }
                ),
                r"RawStride could not see whether D:\Photos\Sommar was deleted. Look for it in File Explorer and in the Recycle Bin. The delete reported a problem: something in the folder is open in another program."
            );
        }

        #[test]
        fn every_refusal_of_the_recycle_bin_has_its_wording_in_every_result() {
            type ResultText = fn(DeleteRefusal) -> String;
            let results: [ResultText; 4] = [
                |reason| still_there(reason, &[], &["a"]),
                |reason| still_there(reason, &["a"], &["b"]),
                |reason| still_there(reason, &["a"], &[]),
                |reason| {
                    delete_folder_result_text(
                        folder(),
                        &Outcome::Unknown {
                            reason: Some(reason),
                        },
                    )
                },
            ];
            for result in results {
                let texts: Vec<String> = delete_refusals().into_iter().map(result).collect();
                assert_own_sentences(&texts);
            }
        }
    }
}
