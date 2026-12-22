//! What follows a folder renamed or moved within one drive (ADR 0035 FO4a, §2.5, §2.6; T636),
//! decided without I/O: the rule for which kept paths follow (`at_or_under`, `followed_path`),
//! the import form's paths, the catalog's `FollowFolderMove` and what refuses or delays the
//! command before it is sent. The tabs (`Tabs::follow_folder_move`), the favourites and recent
//! folders (`FolderList::folder_moved`), the import dialog's form (`ImportDialog::folder_moved`)
//! and the undo list (`UndoMoves::folder_moved`) use the rule in their own modules. The texts are
//! in `folder_change_text.rs`; the shell wires it all (FO4a task 4).

use std::path::{Component, Path, PathBuf};

use rawstride_catalog::Change;

use crate::catalog_volumes::CatalogPlace;
use crate::import::ImportForm;

/// One path component as `deletes::same_path` compares it: without regard to case.
fn component_key(component: Component<'_>) -> String {
    component.as_os_str().to_string_lossy().to_lowercase()
}

/// The part of `path` under `folder` (empty for the folder itself), when `path` is `folder` or
/// lies under it. Both are made absolute with `std::path::absolute` (no disk access) and compared
/// by component without regard to case; the part returned keeps `path`'s own spelling.
pub(crate) fn part_under(path: &Path, folder: &Path) -> Option<PathBuf> {
    let path = std::path::absolute(path).ok()?;
    let folder = std::path::absolute(folder).ok()?;
    let mut rest = path.components();
    for part in folder.components() {
        let next = rest.next()?;
        if component_key(next) != component_key(part) {
            return None;
        }
    }
    Some(rest.as_path().to_path_buf())
}

/// Whether `path` follows a change of `folder` (ADR 0035 §2.6, FO-Q11): it is the folder or lies
/// under it, compared after `std::path::absolute` by component without regard to case, as
/// `deletes::same_path` compares. `Summer 2` does not lie under `Summer`.
pub fn at_or_under(path: &Path, folder: &Path) -> bool {
    part_under(path, folder).is_some()
}

/// Where `path` is after the folder `old` became `new`: its part under `old`, kept as it is,
/// joined to `new`; `None` when `path` is not at or under `old` (`at_or_under`).
pub fn followed_path(path: &Path, old: &Path, new: &Path) -> Option<PathBuf> {
    let rest = part_under(path, old)?;
    Some(if rest.as_os_str().is_empty() {
        new.to_path_buf()
    } else {
        new.join(rest)
    })
}

/// `followed_path` for a path kept as text; an empty text is no path and stays.
fn followed_text(text: &str, old: &Path, new: &Path) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    followed_path(Path::new(text), old, new).map(|path| path.to_string_lossy().into_owned())
}

/// Makes the import's kept paths follow (ADR 0035 §2.6, FO-Q25, FO-Q29): the destination folder,
/// the backup folder (also while the backup is off) and the metadata template file, each where
/// it is at or under `old`. Returns whether anything changed.
pub fn follow_import_form(form: &mut ImportForm, old: &Path, new: &Path) -> bool {
    let mut changed = false;
    if let Some(dest) = followed_text(&form.dest, old, new) {
        form.dest = dest;
        changed = true;
    }
    if let Some(backup) = followed_text(&form.backup, old, new) {
        form.backup = backup;
        changed = true;
    }
    if let Some(template) = form
        .template
        .as_deref()
        .and_then(|template| followed_path(template, old, new))
    {
        form.template = Some(template);
        changed = true;
    }
    changed
}

/// The catalog's change after `old` was renamed or moved to the folder at `new_place` (ADR 0035
/// §2.6, T634), with `new_place` read by the shell after the change. The old place is derived
/// from the new one and `old`, never read from the disk, where `old` no longer exists: the change
/// stays on one volume (another drive is refused before it, `Refusal::DifferentDrive`), so the
/// volume is the new place's, and the folders both paths share above their own names (for a
/// rename, the whole parent) take the new place's spelling on disk; the rest of the old path
/// keeps the shell's spelling. `None` when `old` is not on `new_place`'s drive letter or is not a
/// plain path on a drive.
pub fn catalog_follow_change(old: &Path, new_place: &CatalogPlace) -> Option<Change> {
    let old = std::path::absolute(old).ok()?;
    let mut components = old.components();
    let letter = match components.next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            std::path::Prefix::Disk(letter) => char::from(letter),
            _ => return None,
        },
        _ => return None,
    };
    if !letter.eq_ignore_ascii_case(&new_place.letter) {
        return None;
    }
    if components.next() != Some(Component::RootDir) {
        return None;
    }
    let old_names = components
        .map(|component| match component {
            Component::Normal(name) => name.to_str().map(str::to_owned),
            _ => None,
        })
        .collect::<Option<Vec<String>>>()?;
    let new_names: Vec<&str> = new_place
        .path
        .split('\\')
        .filter(|name| !name.is_empty())
        .collect();
    let (_, old_parents) = old_names.split_last()?;
    let shared = new_names
        .split_last()
        .map_or(&[][..], |(_, parents)| parents)
        .iter()
        .zip(old_parents)
        .take_while(|(new, old)| new.to_lowercase() == old.to_lowercase())
        .count();
    let from: Vec<&str> = new_names
        .iter()
        .take(shared)
        .copied()
        .chain(old_names.iter().skip(shared).map(String::as_str))
        .collect();
    Some(Change::FollowFolderMove {
        volume_key: new_place.volume_key.clone(),
        from: from.join("\\"),
        to: new_place.path.clone(),
    })
}

/// The running import's folders, as the shell gives them to `before_change`.
#[derive(Clone, Copy, Debug)]
pub struct RunningImport<'a> {
    pub destination: &'a Path,
    /// `None` while the backup is off.
    pub backup: Option<&'a Path>,
}

/// What `before_change` decides (ADR 0035 §2.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeforeChange {
    /// The command may be sent.
    Go,
    /// Refused while the import runs: the folder is its destination or backup folder, lies
    /// inside one of them or holds one (FO-Q8, FO-Q23, FO-Q29).
    ImportRunning,
    /// Waits: catalog work runs on a disk where the folder holds a catalog folder or lies
    /// inside one (FO-Q9, FO-Q24).
    CatalogWork,
}

/// Whether two paths are one, or one lies inside the other.
fn related(a: &Path, b: &Path) -> bool {
    at_or_under(a, b) || at_or_under(b, a)
}

/// What refuses or delays renaming or moving `folder` before the command is sent (ADR 0035
/// §2.5): the running import, if any, with its destination and backup folder (none while the
/// backup is off), and the catalog folders, as paths with their drive letters, whose disk has
/// catalog work running (the check, indexing, reads after a write). A refusal comes before a
/// wait.
pub fn before_change(
    folder: &Path,
    import: Option<RunningImport<'_>>,
    busy_catalog_folders: &[PathBuf],
) -> BeforeChange {
    if let Some(import) = import
        && (related(folder, import.destination)
            || import.backup.is_some_and(|backup| related(folder, backup)))
    {
        return BeforeChange::ImportRunning;
    }
    if busy_catalog_folders
        .iter()
        .any(|catalog_folder| related(folder, catalog_folder))
    {
        return BeforeChange::CatalogWork;
    }
    BeforeChange::Go
}

/// Whether deleting `folder` is refused by an import with these folders (ADR 0035 §2.10, FO-Q50):
/// one of them is the folder, holds it or lies in it, as the paths are written or as the disk
/// resolves them, so a junction or a `subst` drive does not hide it. A path that cannot be resolved
/// is compared as written; an empty one is no folder. Reads the disk.
pub fn import_uses_folder<'a>(folder: &Path, import: impl IntoIterator<Item = &'a Path>) -> bool {
    let resolved = folder.canonicalize().ok();
    import
        .into_iter()
        .filter(|path| !path.as_os_str().is_empty())
        .any(|path| {
            related(folder, path)
                || resolved
                    .as_deref()
                    .zip(path.canonicalize().ok())
                    .is_some_and(|(folder, path)| related(folder, &path))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deleted_folder_is_compared_with_every_folder_of_the_import() {
        let folder = root().join("Summer");
        let elsewhere = root().join("Card");
        for used in [folder.clone(), folder.join("Day 1"), root()] {
            assert!(
                import_uses_folder(&folder, [elsewhere.as_path(), used.as_path()]),
                "{}",
                used.display()
            );
        }
        assert!(!import_uses_folder(
            &folder,
            [elsewhere.as_path(), Path::new(""), &root().join("Summer 2")]
        ));
        assert!(!import_uses_folder(&folder, []));
    }

    fn root() -> PathBuf {
        std::env::current_dir().unwrap().join("fo4a")
    }

    #[test]
    fn the_folder_itself_a_file_and_a_subfolder_follow() {
        let old = root().join("Summer");
        let new = root().join("Archive").join("Summer 2024");
        assert!(at_or_under(&old, &old));
        assert_eq!(followed_path(&old, &old, &new), Some(new.clone()));
        let file = old.join("IMG_001.ARW");
        assert!(at_or_under(&file, &old));
        assert_eq!(
            followed_path(&file, &old, &new),
            Some(new.join("IMG_001.ARW"))
        );
        let sub = old.join("Day 1").join("_rejected");
        assert_eq!(
            followed_path(&sub, &old, &new),
            Some(new.join("Day 1").join("_rejected"))
        );
        // The parent does not follow.
        assert!(!at_or_under(&root(), &old));
        assert_eq!(followed_path(&root(), &old, &new), None);
    }

    #[test]
    fn a_folder_with_a_longer_name_beside_it_does_not_follow() {
        let old = root().join("Summer");
        let new = root().join("Autumn");
        let beside = root().join("Summer 2");
        assert!(!at_or_under(&beside, &old));
        assert_eq!(followed_path(&beside.join("a.ARW"), &old, &new), None);
    }

    #[test]
    fn another_letter_case_follows_and_keeps_its_own_part() {
        let old = root().join("Summer");
        let new = root().join("Autumn");
        let path = root().join("SUMMER").join("Day 1").join("img_001.arw");
        assert!(at_or_under(&path, &old));
        assert_eq!(
            followed_path(&path, &old, &new),
            Some(new.join("Day 1").join("img_001.arw"))
        );
    }

    #[test]
    fn a_relative_path_is_made_absolute_first() {
        let cwd = std::env::current_dir().unwrap();
        let old = cwd.join("Summer");
        let new = cwd.join("Autumn");
        let relative = Path::new("Summer").join("a.ARW");
        assert!(at_or_under(&relative, &old));
        assert_eq!(
            followed_path(&relative, &old, &new),
            Some(new.join("a.ARW"))
        );
        // And a relative old folder too.
        assert!(at_or_under(
            &cwd.join("Summer").join("a.ARW"),
            Path::new("Summer")
        ));
    }

    #[cfg(windows)]
    #[test]
    fn a_path_on_another_drive_does_not_follow() {
        let old = Path::new(r"D:\Photos\Summer");
        let new = Path::new(r"D:\Photos\Autumn");
        let other = Path::new(r"E:\Photos\Summer\a.ARW");
        assert!(!at_or_under(other, old));
        assert_eq!(followed_path(other, old, new), None);
        assert!(at_or_under(Path::new(r"d:\photos\summer\a.ARW"), old));
    }

    #[test]
    fn an_import_form_follows_where_its_paths_are_at_or_under_the_folder() {
        let old = root().join("Summer");
        let new = root().join("Autumn");
        let mut form = ImportForm {
            dest: old.join("Import").to_string_lossy().into_owned(),
            backup: old.to_string_lossy().into_owned(),
            template: Some(old.join("Studio.xmp")),
            ..ImportForm::default()
        };
        let before = form.clone();
        assert!(follow_import_form(&mut form, &old, &new));
        assert_eq!(form.dest, new.join("Import").to_string_lossy());
        // The backup folder follows also while the backup is off.
        assert!(!form.backup_on);
        assert_eq!(form.backup, new.to_string_lossy());
        assert_eq!(form.template, Some(new.join("Studio.xmp")));
        assert_eq!(form.folder, before.folder);

        // Paths elsewhere and empty ones stay.
        let mut elsewhere = ImportForm {
            dest: root().join("Summer 2").to_string_lossy().into_owned(),
            template: Some(root().join("Studio.xmp")),
            ..ImportForm::default()
        };
        let kept = elsewhere.clone();
        assert!(!follow_import_form(&mut elsewhere, &old, &new));
        assert_eq!(elsewhere, kept);
    }

    fn place(letter: char, path: &str) -> CatalogPlace {
        CatalogPlace {
            volume_key: "NTFS:1234-ABCD".into(),
            label: None,
            letter,
            path: path.into(),
        }
    }

    fn follow(from: &str, to: &str) -> Change {
        Change::FollowFolderMove {
            volume_key: "NTFS:1234-ABCD".into(),
            from: from.into(),
            to: to.into(),
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_catalog_change_for_a_rename_takes_the_parent_from_the_new_place() {
        assert_eq!(
            catalog_follow_change(
                Path::new(r"d:\PHOTOS\2024\Summer"),
                &place('D', r"Photos\2024\Summer Holiday"),
            ),
            Some(follow(r"Photos\2024\Summer", r"Photos\2024\Summer Holiday"))
        );
        // A change of case only keeps the old name's spelling.
        assert_eq!(
            catalog_follow_change(
                Path::new(r"D:\Photos\summer"),
                &place('D', r"Photos\Summer")
            ),
            Some(follow(r"Photos\summer", r"Photos\Summer"))
        );
        // A folder at the drive's root.
        assert_eq!(
            catalog_follow_change(Path::new(r"D:\Summer"), &place('D', "Autumn")),
            Some(follow("Summer", "Autumn"))
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_catalog_change_for_a_move_derives_the_old_place() {
        assert_eq!(
            catalog_follow_change(
                Path::new(r"d:\photos\2024\Summer"),
                &place('D', r"Photos\Archive\Summer"),
            ),
            Some(follow(r"Photos\2024\Summer", r"Photos\Archive\Summer"))
        );
        // Moved up to the drive's root, and down into a new parent.
        assert_eq!(
            catalog_follow_change(Path::new(r"D:\Photos\Summer"), &place('D', "Summer")),
            Some(follow(r"Photos\Summer", "Summer"))
        );
        assert_eq!(
            catalog_follow_change(Path::new(r"D:\Summer"), &place('D', r"Photos\Summer")),
            Some(follow("Summer", r"Photos\Summer"))
        );
        // Another drive letter or a network path gives no change.
        assert_eq!(
            catalog_follow_change(Path::new(r"E:\Photos\Summer"), &place('D', "Summer")),
            None
        );
        assert_eq!(
            catalog_follow_change(Path::new(r"\\server\share\Summer"), &place('D', "Summer")),
            None
        );
    }

    #[test]
    fn the_import_refuses_its_destination_and_backup_folder_inside_and_holding() {
        let dest = root().join("Import");
        let backup = root().join("Backup").join("Cards");
        let import = Some(RunningImport {
            destination: &dest,
            backup: Some(&backup),
        });
        for folder in [
            dest.clone(),
            dest.join("2024").join("2024-07-01 job"),
            root(),
            backup.clone(),
            backup.join("2024"),
            root().join("Backup"),
        ] {
            assert_eq!(
                before_change(&folder, import, &[]),
                BeforeChange::ImportRunning,
                "{}",
                folder.display()
            );
        }
        for folder in [root().join("Import 2"), root().join("Backup").join("Other")] {
            assert_eq!(before_change(&folder, import, &[]), BeforeChange::Go);
        }
        // The backup folder is allowed while the backup is off, and nothing without an import.
        let without_backup = Some(RunningImport {
            destination: &dest,
            backup: None,
        });
        assert_eq!(
            before_change(&backup, without_backup, &[]),
            BeforeChange::Go
        );
        assert_eq!(before_change(&dest, None, &[]), BeforeChange::Go);
    }

    #[test]
    fn catalog_work_makes_a_folder_holding_or_inside_a_catalog_folder_wait() {
        let catalog_folder = root().join("Photos");
        let busy = [catalog_folder.clone()];
        for folder in [catalog_folder.clone(), catalog_folder.join("2024"), root()] {
            assert_eq!(
                before_change(&folder, None, &busy),
                BeforeChange::CatalogWork,
                "{}",
                folder.display()
            );
        }
        assert_eq!(
            before_change(&root().join("Photos 2"), None, &busy),
            BeforeChange::Go
        );
        assert_eq!(before_change(&catalog_folder, None, &[]), BeforeChange::Go);
        // The refusal comes before the wait.
        let import = Some(RunningImport {
            destination: &catalog_folder,
            backup: None,
        });
        assert_eq!(
            before_change(&catalog_folder, import, &busy),
            BeforeChange::ImportRunning
        );
    }

    #[cfg(windows)]
    #[test]
    fn catalog_work_on_another_disk_does_not_make_the_folder_wait() {
        let busy = [PathBuf::from(r"E:\Photos")];
        assert_eq!(
            before_change(Path::new(r"D:\Photos"), None, &busy),
            BeforeChange::Go
        );
        assert_eq!(
            before_change(Path::new(r"D:\"), None, &busy),
            BeforeChange::Go
        );
    }
}
