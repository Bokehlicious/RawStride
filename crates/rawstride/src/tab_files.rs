use std::borrow::Borrow;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fmt;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const LIMIT: usize = u32::MAX as usize;

/// The image or folder count would exceed the capacity of a compact tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyFiles;

impl fmt::Display for TooManyFiles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("The tab has too many images or folders.")
    }
}

impl std::error::Error for TooManyFiles {}

/// The ordered image list used by a tab, independent of how it stores paths.
pub trait FileList {
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn path(&self, index: usize) -> Option<PathBuf>;
    fn file_name(&self, index: usize) -> Option<&OsStr>;
    fn folder(&self, index: usize) -> Option<&Path>;
    fn paths(&self) -> impl Iterator<Item = PathBuf>;
    fn iter_parts(&self) -> impl Iterator<Item = (&Path, &OsStr)>;
    fn position_of(&self, path: &Path) -> Option<usize>;
    fn holds(&self, path: &Path) -> bool {
        self.position_of(path).is_some()
    }
    fn to_vec(&self) -> Vec<PathBuf> {
        self.paths().collect()
    }
    fn same_paths(&self, paths: &[PathBuf]) -> bool {
        self.len() == paths.len()
            && self
                .paths()
                .zip(paths)
                .all(|(stored, path)| &stored == path)
    }
    fn ends_with_paths(&self, paths: &[PathBuf]) -> bool {
        let Some(start) = self.len().checked_sub(paths.len()) else {
            return false;
        };
        paths
            .iter()
            .enumerate()
            .all(|(offset, path)| self.path(start + offset).as_deref() == Some(path.as_path()))
    }
    fn take(&mut self, index: usize) -> Option<PathBuf>;
    fn keep(&mut self, keep: impl FnMut(&Path) -> bool);
    fn append_path(&mut self, path: PathBuf) -> Result<(), TooManyFiles>;
    fn append_paths(
        &mut self,
        paths: impl IntoIterator<Item = PathBuf>,
    ) -> Result<(), TooManyFiles>;
    fn insert_at(&mut self, index: usize, path: PathBuf) -> Result<bool, TooManyFiles>;
    fn set_path(&mut self, index: usize, path: PathBuf) -> Result<bool, TooManyFiles>;
    fn replace_all(&mut self, paths: Vec<PathBuf>) -> Result<(), TooManyFiles>;
    fn reverse_order(&mut self);
    fn clear_all(&mut self);
    /// Returns whether the order is a permutation, including the identity.
    fn reorder_by(&mut self, order: &[usize]) -> bool;
}

impl FileList for Vec<PathBuf> {
    fn len(&self) -> usize {
        Vec::len(self)
    }

    fn path(&self, index: usize) -> Option<PathBuf> {
        self.get(index).cloned()
    }

    fn file_name(&self, index: usize) -> Option<&OsStr> {
        self.get(index).map(|path| split(path).1)
    }

    fn folder(&self, index: usize) -> Option<&Path> {
        self.get(index).map(|path| split(path).0)
    }

    fn paths(&self) -> impl Iterator<Item = PathBuf> {
        self.iter().cloned()
    }

    fn iter_parts(&self) -> impl Iterator<Item = (&Path, &OsStr)> {
        self.iter().map(|path| split(path))
    }

    fn position_of(&self, path: &Path) -> Option<usize> {
        self.iter().position(|file| file == path)
    }

    fn same_paths(&self, paths: &[PathBuf]) -> bool {
        self.as_slice() == paths
    }

    fn ends_with_paths(&self, paths: &[PathBuf]) -> bool {
        self.ends_with(paths)
    }

    fn take(&mut self, index: usize) -> Option<PathBuf> {
        (index < self.len()).then(|| self.remove(index))
    }

    fn keep(&mut self, mut keep: impl FnMut(&Path) -> bool) {
        self.retain(|path| keep(path));
    }

    fn append_path(&mut self, path: PathBuf) -> Result<(), TooManyFiles> {
        check_count(self.len(), 1)?;
        self.push(path);
        Ok(())
    }

    fn append_paths(
        &mut self,
        paths: impl IntoIterator<Item = PathBuf>,
    ) -> Result<(), TooManyFiles> {
        let mut added = Vec::new();
        for path in paths {
            check_count(self.len(), added.len().saturating_add(1))?;
            added.push(path);
        }
        self.append(&mut added);
        Ok(())
    }

    fn insert_at(&mut self, index: usize, path: PathBuf) -> Result<bool, TooManyFiles> {
        if index > self.len() {
            return Ok(false);
        }
        check_count(self.len(), 1)?;
        self.insert(index, path);
        Ok(true)
    }

    fn set_path(&mut self, index: usize, path: PathBuf) -> Result<bool, TooManyFiles> {
        let Some(entry) = self.get_mut(index) else {
            return Ok(false);
        };
        *entry = path;
        Ok(true)
    }

    fn replace_all(&mut self, paths: Vec<PathBuf>) -> Result<(), TooManyFiles> {
        check_count(0, paths.len())?;
        *self = paths;
        Ok(())
    }

    fn reverse_order(&mut self) {
        self.reverse();
    }

    fn clear_all(&mut self) {
        self.clear();
    }

    fn reorder_by(&mut self, order: &[usize]) -> bool {
        reorder_entries(self, order)
    }
}

// The table and the lookup map share one allocation for each folder path.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct FolderPath(Arc<PathBuf>);

impl Borrow<Path> for FolderPath {
    fn borrow(&self) -> &Path {
        self.0.as_path()
    }
}

#[derive(Clone, Debug)]
struct Folder {
    path: FolderPath,
    images: Vec<u32>,
}

#[derive(Clone, Debug)]
struct Image {
    folder: u32,
    name: Box<OsStr>,
}

/// An ordered tab image list with interned folder paths (ADR 0030 K9).
#[derive(Clone, Debug, Default)]
pub struct TabFiles {
    folders: Vec<Option<Folder>>,
    by_path: HashMap<FolderPath, u32>,
    images: Vec<Image>,
}

impl PartialEq for TabFiles {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

impl TabFiles {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_paths(paths: Vec<PathBuf>) -> Result<Self, TooManyFiles> {
        check_count(0, paths.len())?;
        let mut files = Self::new();
        files.images.reserve_exact(paths.len());
        for path in paths {
            files.push(path)?;
        }
        Ok(files)
    }

    pub fn len(&self) -> usize {
        self.images.len()
    }

    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    pub fn path(&self, index: usize) -> Option<PathBuf> {
        Some(join(self.folder(index)?, self.file_name(index)?))
    }

    pub fn file_name(&self, index: usize) -> Option<&OsStr> {
        Some(&self.images.get(index)?.name)
    }

    pub fn folder(&self, index: usize) -> Option<&Path> {
        Some(self.folder_entry(self.folder_index(index)?)?.path.borrow())
    }

    pub fn folder_index(&self, index: usize) -> Option<u32> {
        Some(self.images.get(index)?.folder)
    }

    pub fn iter(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.iter_parts().map(|(folder, name)| join(folder, name))
    }

    pub fn iter_parts(&self) -> impl Iterator<Item = (&Path, &OsStr)> + '_ {
        self.images.iter().filter_map(|image| {
            let folder = self.folder_entry(image.folder)?;
            Some((folder.path.borrow(), image.name.as_ref()))
        })
    }

    pub fn position(&self, path: &Path) -> Option<usize> {
        let (parent, name) = split(path);
        let folder = self.folder_entry(*self.by_path.get(parent)?)?;
        folder
            .images
            .iter()
            .map(|&index| index as usize)
            .find(|&index| {
                self.file_name(index).is_some_and(|stored| {
                    if parent.as_os_str().is_empty() {
                        Path::new(stored) == Path::new(name)
                    } else {
                        stored == name
                    }
                })
            })
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.position(path).is_some()
    }

    pub fn to_vec(&self) -> Vec<PathBuf> {
        self.iter().collect()
    }

    /// Counts heap capacity for the vectors, paths, names and map entries.
    /// This is a lower bound that leaves out allocator overhead per allocation.
    pub fn heap_bytes(&self) -> usize {
        let folders: usize = self
            .folders
            .iter()
            .flatten()
            .map(|folder| {
                size_of::<PathBuf>()
                    + folder.path.0.capacity()
                    + folder.images.capacity() * size_of::<u32>()
            })
            .sum();
        let names: usize = self.images.iter().map(|image| image.name.len()).sum();
        folders
            + names
            + self.folders.capacity() * size_of::<Option<Folder>>()
            + self.images.capacity() * size_of::<Image>()
            + self.by_path.capacity() * size_of::<(FolderPath, u32)>()
    }

    pub fn push(&mut self, path: PathBuf) -> Result<(), TooManyFiles> {
        check_count(self.len(), 1)?;
        let index = self.len() as u32;
        let image = self.make_image(&path)?;
        if let Some(folder) = self.folder_entry_mut(image.folder) {
            folder.images.push(index);
        }
        self.images.push(image);
        Ok(())
    }

    pub fn extend(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> Result<(), TooManyFiles> {
        // Stage new folders and images so a count error leaves even the existing capacities alone.
        let mut new_folders = Self::new();
        let mut images = Vec::new();
        let folder_offset = self.folders.len();
        for path in paths {
            check_count(self.len(), images.len() + 1)?;
            let (parent, name) = split(&path);
            let folder = match self.by_path.get(parent) {
                Some(&folder) => folder,
                None => new_folders.intern(parent, folder_offset)?,
            };
            images.push(Image {
                folder,
                name: name.into(),
            });
        }
        self.folders.append(&mut new_folders.folders);
        self.by_path.extend(new_folders.by_path);
        for image in images {
            let index = self.len() as u32;
            if let Some(folder) = self.folder_entry_mut(image.folder) {
                folder.images.push(index);
            }
            self.images.push(image);
        }
        Ok(())
    }

    pub fn insert(&mut self, index: usize, path: PathBuf) -> Result<bool, TooManyFiles> {
        if index > self.len() {
            return Ok(false);
        }
        check_count(self.len(), 1)?;
        let image = self.make_image(&path)?;
        self.images.insert(index, image);
        self.rebuild_positions();
        Ok(true)
    }

    pub fn remove(&mut self, index: usize) -> Option<PathBuf> {
        let path = self.path(index)?;
        self.images.remove(index);
        self.rebuild_positions();
        Some(path)
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&Path) -> bool) {
        // Evaluate the predicate before changing the list so a caller panic keeps the index valid.
        let mut kept = self
            .iter()
            .map(|path| keep(&path))
            .collect::<Vec<_>>()
            .into_iter();
        self.images.retain(|_| kept.next() == Some(true));
        self.rebuild_positions();
    }

    pub fn reverse(&mut self) {
        self.images.reverse();
        self.rebuild_positions();
    }

    /// Applies a permutation given as the old index of each new entry.
    pub fn reorder(&mut self, order: &[usize]) -> bool {
        if !reorder_entries(&mut self.images, order) {
            return false;
        }
        self.rebuild_positions();
        true
    }

    pub fn clear(&mut self) {
        self.images.clear();
        self.folders.clear();
        self.by_path.clear();
    }

    pub fn set(&mut self, index: usize, path: PathBuf) -> Result<bool, TooManyFiles> {
        if index >= self.len() {
            return Ok(false);
        }
        let image = self.make_image(&path)?;
        if let Some(entry) = self.images.get_mut(index) {
            *entry = image;
        }
        self.rebuild_positions();
        Ok(true)
    }

    pub fn set_folder(&mut self, index: u32, path: PathBuf) -> bool {
        let Some(Some(folder)) = self.folders.get_mut(index as usize) else {
            return false;
        };
        let existing = self.by_path.get(path.as_path()).copied();
        self.by_path.remove(folder.path.0.as_path());
        if let Some(existing) = existing.filter(|&existing| existing != index) {
            for image in &mut self.images {
                if image.folder == index {
                    image.folder = existing;
                }
            }
            if let Some(slot) = self.folders.get_mut(index as usize) {
                *slot = None;
            }
            self.rebuild_positions();
        } else {
            let path = FolderPath(Arc::new(path));
            self.by_path.insert(path.clone(), index);
            folder.path = path;
        }
        true
    }

    fn folder_entry(&self, index: u32) -> Option<&Folder> {
        self.folders.get(index as usize)?.as_ref()
    }

    fn folder_entry_mut(&mut self, index: u32) -> Option<&mut Folder> {
        self.folders.get_mut(index as usize)?.as_mut()
    }

    fn intern(&mut self, parent: &Path, offset: usize) -> Result<u32, TooManyFiles> {
        if let Some(&index) = self.by_path.get(parent) {
            return Ok(index);
        }
        check_count(offset, self.folders.len() + 1)?;
        let index = (offset + self.folders.len()) as u32;
        let path = FolderPath(Arc::new(parent.to_path_buf()));
        self.by_path.insert(path.clone(), index);
        self.folders.push(Some(Folder {
            path,
            images: Vec::new(),
        }));
        Ok(index)
    }

    fn make_image(&mut self, path: &Path) -> Result<Image, TooManyFiles> {
        let (parent, name) = split(path);
        Ok(Image {
            folder: self.intern(parent, 0)?,
            name: name.into(),
        })
    }

    fn rebuild_positions(&mut self) {
        for folder in self.folders.iter_mut().flatten() {
            folder.images.clear();
        }
        for (index, image) in self.images.iter().enumerate() {
            if let Some(Some(folder)) = self.folders.get_mut(image.folder as usize) {
                folder.images.push(index as u32);
            }
        }
    }
}

impl FileList for TabFiles {
    fn len(&self) -> usize {
        self.len()
    }

    fn path(&self, index: usize) -> Option<PathBuf> {
        self.path(index)
    }

    fn file_name(&self, index: usize) -> Option<&OsStr> {
        self.file_name(index)
    }

    fn folder(&self, index: usize) -> Option<&Path> {
        self.folder(index)
    }

    fn paths(&self) -> impl Iterator<Item = PathBuf> {
        self.iter()
    }

    fn iter_parts(&self) -> impl Iterator<Item = (&Path, &OsStr)> {
        self.iter_parts()
    }

    fn position_of(&self, path: &Path) -> Option<usize> {
        self.position(path)
    }

    fn take(&mut self, index: usize) -> Option<PathBuf> {
        self.remove(index)
    }

    fn keep(&mut self, keep: impl FnMut(&Path) -> bool) {
        self.retain(keep);
    }

    fn append_path(&mut self, path: PathBuf) -> Result<(), TooManyFiles> {
        self.push(path)
    }

    fn append_paths(
        &mut self,
        paths: impl IntoIterator<Item = PathBuf>,
    ) -> Result<(), TooManyFiles> {
        self.extend(paths)
    }

    fn insert_at(&mut self, index: usize, path: PathBuf) -> Result<bool, TooManyFiles> {
        self.insert(index, path)
    }

    fn set_path(&mut self, index: usize, path: PathBuf) -> Result<bool, TooManyFiles> {
        self.set(index, path)
    }

    fn replace_all(&mut self, paths: Vec<PathBuf>) -> Result<(), TooManyFiles> {
        *self = Self::from_paths(paths)?;
        Ok(())
    }

    fn reverse_order(&mut self) {
        self.reverse();
    }

    fn clear_all(&mut self) {
        self.clear();
    }

    fn reorder_by(&mut self, order: &[usize]) -> bool {
        self.reorder(order)
    }
}

fn reorder_entries<T>(entries: &mut [T], order: &[usize]) -> bool {
    if order.len() != entries.len() {
        return false;
    }
    let mut destination = vec![usize::MAX; entries.len()];
    for (new, &old) in order.iter().enumerate() {
        match destination.get_mut(old) {
            Some(slot) if *slot == usize::MAX => *slot = new,
            _ => return false,
        }
    }
    for index in 0..entries.len() {
        while let Some(next) = destination
            .get(index)
            .copied()
            .filter(|&next| next != index)
        {
            entries.swap(index, next);
            destination.swap(index, next);
        }
    }
    true
}

pub(crate) fn check_count(existing: usize, added: usize) -> Result<(), TooManyFiles> {
    if existing > LIMIT || added > LIMIT - existing {
        return Err(TooManyFiles);
    }
    Ok(())
}

fn split(path: &Path) -> (&Path, &OsStr) {
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => (parent, name),
        _ => (Path::new(""), path.as_os_str()),
    }
}

#[cfg(not(windows))]
fn join(folder: &Path, name: &OsStr) -> PathBuf {
    folder.join(name)
}

#[cfg(windows)]
fn join(folder: &Path, name: &OsStr) -> PathBuf {
    use std::path::{Component, Prefix};

    // PathBuf::push may normalize a verbatim folder or interpret a name as a drive prefix.
    // Append the component as text instead, preserving the folder's path semantics.
    let mut components = folder.components();
    let prefix = match components.next() {
        Some(Component::Prefix(prefix)) => Some(prefix.kind()),
        _ => None,
    };
    let drive_only = matches!(prefix, Some(Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
        && components.next().is_none();
    let last = folder.as_os_str().as_encoded_bytes().last();
    let verbatim = prefix.is_some_and(|prefix| prefix.is_verbatim());
    let mut path = folder.as_os_str().to_os_string();
    if last.is_some() && last != Some(&b'\\') && (verbatim || last != Some(&b'/')) && !drive_only {
        path.push("\\");
    }
    path.push(name);
    path.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exercise_file_list(mut files: impl FileList) {
        let [a, b, c] = ["one/a.jpg", "two/b.jpg", "one/c.jpg"].map(PathBuf::from);
        files
            .replace_all(vec![a.clone(), b.clone(), c.clone()])
            .unwrap();
        assert_eq!(files.path(1), Some(b.clone()));
        assert_eq!(files.path(3), None);
        assert_eq!(files.position_of(&c), Some(2));
        assert!(files.holds(&a));
        files.keep(|path| path != b);
        assert!(!files.holds(&b));
        assert_eq!(files.take(0), Some(a.clone()));
        assert_eq!(files.take(1), None);
        assert_eq!(files.insert_at(2, a.clone()), Ok(false));
        assert_eq!(files.insert_at(1, a.clone()), Ok(true));
        assert!(files.reorder_by(&[1, 0]));
        assert!(files.same_paths(&[a.clone(), c.clone()]));
        assert!(!files.same_paths(&[c.clone(), a]));
        assert!(files.ends_with_paths(std::slice::from_ref(&c)));
        assert!(!files.ends_with_paths(&[b, c]));
    }

    #[test]
    fn file_list_operations_match_for_vector_and_compact_lists() {
        exercise_file_list(Vec::new());
        exercise_file_list(TabFiles::new());
    }

    #[test]
    fn invalid_file_list_permutations_leave_the_paths_and_positions_unchanged() {
        fn check(mut files: impl FileList) {
            let paths = ["one/a.jpg", "two/b.jpg", "one/c.jpg"].map(PathBuf::from);
            files.replace_all(paths.to_vec()).unwrap();
            for order in [&[0, 0, 2][..], &[0, 1, 3], &[0, 1], &[0, 1, 2, 3]] {
                assert!(!files.reorder_by(order));
                assert!(files.same_paths(&paths));
                for (index, path) in paths.iter().enumerate() {
                    assert_eq!(files.position_of(path), Some(index));
                }
            }
            assert!(files.reorder_by(&[0, 1, 2]));
            assert!(files.same_paths(&paths));
        }
        check(Vec::new());
        check(TabFiles::new());
    }

    #[test]
    fn round_trip_preserves_order_and_interns_folders() {
        let paths = ["photo/./a.arw", "other/b.arw", "photo/c.arw"].map(PathBuf::from);
        let files = TabFiles::from_paths(paths.to_vec()).unwrap();

        assert_eq!(files.to_vec(), paths);
        assert_eq!(files.folders.len(), 2);
        assert_eq!(files.folder_index(0), files.folder_index(2));
        assert_eq!(
            files.iter_parts().collect::<Vec<_>>(),
            [
                (Path::new("photo"), OsStr::new("a.arw")),
                (Path::new("other"), OsStr::new("b.arw")),
                (Path::new("photo"), OsStr::new("c.arw")),
            ]
        );
    }

    #[test]
    fn access_and_lookup_handle_duplicates_and_unusual_paths() {
        let mut paths = vec![
            PathBuf::from("shoot/a.arw"),
            PathBuf::from("single.arw"),
            PathBuf::from(".."),
            PathBuf::from("shoot/./a.arw"),
        ];
        #[cfg(windows)]
        paths.extend([
            PathBuf::from(r"C:\"),
            crate::offline_image_path("disk", "holiday", "a.arw"),
            PathBuf::from(r"\\?\RawStrideOffline\disk\a/b.arw"),
            PathBuf::from(r"C:relative.arw"),
            PathBuf::from(r"shoot\c:relative.arw"),
            PathBuf::from(r"\\?\C:\folder\..\image.arw"),
        ]);
        paths.push(PathBuf::new());
        let files = TabFiles::from_paths(paths.clone()).unwrap();

        for (index, path) in paths.iter().enumerate() {
            assert_eq!(files.path(index).as_deref(), Some(path.as_path()));
            assert_eq!(files.position(path), paths.iter().position(|p| p == path));
            assert!(files.contains(path));
        }
        assert_eq!(files.file_name(0), Some(OsStr::new("a.arw")));
        assert_eq!(files.folder(0), Some(Path::new("shoot")));
        assert_eq!(files.file_name(1), Some(OsStr::new("single.arw")));
        assert_eq!(files.folder(1), Some(Path::new("")));
        assert_eq!(files.file_name(2), Some(OsStr::new("..")));
        assert_eq!(files.folder(2), Some(Path::new("")));
        assert_eq!(files.path(2).unwrap().as_os_str(), OsStr::new(".."));
        #[cfg(windows)]
        {
            assert_eq!(files.position(Path::new(r"shoot\a.arw")), Some(0));
            assert_eq!(files.path(4).unwrap().as_os_str(), OsStr::new(r"C:\"));
            assert_eq!(files.file_name(6), Some(OsStr::new("a/b.arw")));
        }
        assert_eq!(files.path(paths.len()), None);
        assert_eq!(files.file_name(paths.len()), None);
        assert_eq!(files.folder(paths.len()), None);
        assert_eq!(files.folder_index(paths.len()), None);
        assert_eq!(files.position(Path::new("shoot/missing.arw")), None);
        assert!(!files.contains(Path::new("missing/a.arw")));
    }

    fn assert_positions(files: &TabFiles, expected: &[&str]) {
        let paths = files.to_vec();
        assert!(
            paths
                .iter()
                .map(PathBuf::as_path)
                .eq(expected.iter().map(Path::new))
        );
        for (index, path) in paths.iter().enumerate() {
            assert_eq!(files.position(path), Some(index), "{path:?}");
        }
    }

    #[test]
    fn edits_keep_positions_and_merge_folders() {
        let mut files = TabFiles::new();
        files.push("first/a.arw".into()).unwrap();
        files
            .extend(["second/b.arw", "first/c.arw"].map(PathBuf::from))
            .unwrap();
        assert_positions(&files, &["first/a.arw", "second/b.arw", "first/c.arw"]);

        assert!(files.insert(1, "second/d.arw".into()).unwrap());
        assert_positions(
            &files,
            &["first/a.arw", "second/d.arw", "second/b.arw", "first/c.arw"],
        );
        assert_eq!(files.remove(2), Some("second/b.arw".into()));
        assert_positions(&files, &["first/a.arw", "second/d.arw", "first/c.arw"]);
        files.retain(|path| path != Path::new("first/a.arw"));
        assert_positions(&files, &["second/d.arw", "first/c.arw"]);
        files.reverse();
        assert_positions(&files, &["first/c.arw", "second/d.arw"]);
        assert!(files.set(0, "third/e.arw".into()).unwrap());
        assert_positions(&files, &["third/e.arw", "second/d.arw"]);
        let third = files.folder_index(0).unwrap();
        let second = files.folder_index(1).unwrap();
        assert!(files.set_folder(third, "renamed".into()));
        assert_positions(&files, &["renamed/e.arw", "second/d.arw"]);
        assert_eq!(files.folder_index(0), Some(third));
        assert!(files.set_folder(third, "second".into()));
        assert_positions(&files, &["second/e.arw", "second/d.arw"]);
        assert_eq!(files.folder_index(0), Some(second));
        assert_eq!(files.folder_index(1), Some(second));
        assert!(!files.contains(Path::new("renamed/e.arw")));

        let before = files.clone();
        assert!(!files.insert(3, "unused/insert.arw".into()).unwrap());
        assert_eq!(files.remove(2), None);
        assert!(!files.set(2, "unused/set.arw".into()).unwrap());
        assert!(!files.set_folder(third, "unused".into()));
        assert!(!files.set_folder(u32::MAX, "unused".into()));
        assert_eq!(files.folders.len(), before.folders.len());
        assert_eq!(files.by_path, before.by_path);
        assert_eq!(files, before);
        assert_positions(&files, &["second/e.arw", "second/d.arw"]);
        files.clear();
        assert!(files.is_empty());
        assert!(!files.contains(Path::new("second/e.arw")));
        assert_eq!(files.position(Path::new("second/d.arw")), None);
    }

    #[test]
    fn equality_uses_ordered_paths_instead_of_folder_tables() {
        let paths = ["one/a.arw", "two/b.arw"].map(PathBuf::from);
        let first = TabFiles::from_paths(paths.to_vec()).unwrap();
        let mut second = TabFiles::from_paths(
            ["unused/c.arw", "two/./b.arw", "one/a.arw"]
                .map(PathBuf::from)
                .to_vec(),
        )
        .unwrap();
        second.remove(0);
        assert_ne!(first, second);
        second.reverse();
        assert_eq!(first, second);
        assert_ne!(first.folder_index(0), second.folder_index(0));
    }

    #[test]
    fn compact_list_of_half_a_million_images() {
        let paths = (0..5_000)
            .flat_map(|folder| {
                (0..100)
                    .map(move |image| PathBuf::from(format!("shoot/{folder:04}/DSC{image:05}.ARW")))
            })
            .collect();
        let files = TabFiles::from_paths(paths).unwrap();

        assert_eq!(files.len(), 500_000);
        assert_eq!(files.folders.len(), 5_000);
        assert!(
            files.heap_bytes() < 40_000_000,
            "{} bytes",
            files.heap_bytes()
        );
        assert_eq!(
            files.position(Path::new("shoot/4999/DSC00099.ARW")),
            Some(499_999)
        );
    }
}
