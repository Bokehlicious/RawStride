//! Targets for the folder chooser (ADR 0035 FO-Q34, FO-Q36). Keep disk access in the caller.

use crate::{folder_change::part_under, library::ListEntry};
use std::path::Path;

#[derive(Debug)]
pub struct FolderTarget {
    pub entry: ListEntry,
    pub reason: Option<String>,
}

impl FolderTarget {
    pub fn allowed(&self) -> bool {
        self.entry.exists && self.reason.is_none()
    }

    pub fn matches(&self, path: &Path) -> bool {
        same_target(&self.entry.path, path)
    }

    pub fn new(
        mut entry: ListEntry,
        exists: impl FnOnce(&Path) -> bool,
        check: impl FnOnce(&Path) -> Option<String>,
    ) -> Self {
        entry.exists = exists(&entry.path);
        let reason = if entry.exists {
            check(&entry.path)
        } else {
            None
        };
        Self { entry, reason }
    }
}

fn same_target(a: &Path, b: &Path) -> bool {
    a == b || part_under(a, b).is_some_and(|rest| rest.as_os_str().is_empty())
}

/// Keep each list's labels and order. The first favourite count rows belong to Favorites.
pub fn folder_targets(
    favourites: &[ListEntry],
    recent: &[ListEntry],
    mut exists: impl FnMut(&Path) -> bool,
    mut check: impl FnMut(&Path) -> Option<String>,
) -> Vec<FolderTarget> {
    let extra = recent.iter().filter(|row| {
        !favourites
            .iter()
            .any(|fav| same_target(&row.path, &fav.path))
    });
    favourites
        .iter()
        .chain(extra)
        .map(|row| FolderTarget::new(row.clone(), &mut exists, &mut check))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favourites_then_other_recent_folders_checked_once_only_when_present() {
        let row = |name: &str| ListEntry {
            path: name.into(),
            name: format!("List {name}"),
            exists: false,
        };
        let mut checked = Vec::new();
        let rows = folder_targets(
            &[row("Åland"), row("gone")],
            &[row("gone"), row("Trip"), row("åLAND"), row("Trip/day")],
            |path| path != Path::new("gone"),
            |path| {
                checked.push(path.to_owned());
                (path == Path::new("Trip")).then(|| "reason".to_owned())
            },
        );
        assert_eq!(
            checked,
            [Path::new("Åland"), Path::new("Trip"), Path::new("Trip/day")]
        );
        assert_eq!(
            rows.iter()
                .map(|r| (
                    r.entry.name.as_str(),
                    r.entry.exists,
                    r.reason.as_deref(),
                    r.allowed()
                ))
                .collect::<Vec<_>>(),
            [
                ("List Åland", true, None, true),
                ("List gone", false, None, false),
                ("List Trip", true, Some("reason"), false),
                ("List Trip/day", true, None, true),
            ]
        );
    }
}
