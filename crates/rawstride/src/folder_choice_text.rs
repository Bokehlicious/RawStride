//! Folder chooser labels and short reasons shown below a target (ADR 0035 §2.3).

use std::path::Path;

/// The caller supplies the action, title and description for each use of the chooser.
#[derive(Debug)]
pub struct FolderChoiceText {
    pub title: &'static str,
    pub description: String,
    pub confirm: &'static str,
    pub browse: &'static str,
    pub dialog_title: &'static str,
    pub cancel: &'static str,
}

pub fn move_folder_text(source: &Path) -> FolderChoiceText {
    FolderChoiceText {
        title: "Move Folder",
        description: format!("Move {} to a folder below.", source.display()),
        confirm: "Move",
        browse: "Choose Folder…",
        dialog_title: "Choose a Destination Folder",
        cancel: "Cancel",
    }
}

#[cfg(windows)]
pub fn folder_target_reason(refusal: &rawstride_metadata::folder::Refusal) -> &'static str {
    use rawstride_metadata::folder::Refusal::*;
    match refusal {
        Link => "This folder is reached through a link.",
        Itself => "This is the folder being moved.",
        Inside => "This folder is inside the folder being moved.",
        CurrentParent => "The folder is already here.",
        TargetCard => "This folder is on a memory card.",
        Taken => "This folder already contains a folder with that name.",
        DifferentDrive => "Moving to another drive will be available in a later version.",
        _ => "This folder could not be read.",
    }
}

/// Why a folder is no place to move to when a name in its path ends in a dot or a space, or the
/// path is written with `\\?\` (T664).
#[cfg(windows)]
pub fn folder_target_invalid_path_text() -> &'static str {
    "Windows could read this folder's path as another folder's."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_labels_name_the_source() {
        let text = move_folder_text(Path::new("Summer trip"));
        assert_eq!(text.title, "Move Folder");
        assert_eq!(text.description, "Move Summer trip to a folder below.");
        assert_eq!(text.confirm, "Move");
        assert_eq!(text.browse, "Choose Folder…");
        assert_eq!(text.dialog_title, "Choose a Destination Folder");
        assert_eq!(text.cancel, "Cancel");
    }

    #[cfg(windows)]
    #[test]
    fn each_target_refusal_has_its_own_sentence() {
        use rawstride_metadata::folder::Refusal::*;
        let reasons = [
            Link,
            Itself,
            Inside,
            CurrentParent,
            TargetCard,
            Taken,
            DifferentDrive,
            Missing,
        ]
        .each_ref()
        .map(folder_target_reason);
        assert_eq!(
            reasons,
            [
                "This folder is reached through a link.",
                "This is the folder being moved.",
                "This folder is inside the folder being moved.",
                "The folder is already here.",
                "This folder is on a memory card.",
                "This folder already contains a folder with that name.",
                "Moving to another drive will be available in a later version.",
                "This folder could not be read.",
            ]
        );
        assert_eq!(
            reasons
                .into_iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            reasons.len()
        );
        assert_eq!(
            folder_target_reason(&Other("detail".into())),
            folder_target_reason(&Missing)
        );
        assert_eq!(
            folder_target_invalid_path_text(),
            "Windows could read this folder's path as another folder's."
        );
        assert!(!reasons.contains(&folder_target_invalid_path_text()));
    }
}
