use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fmt;
use std::hash::{BuildHasherDefault, Hasher};
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use rawstride_catalog::HitFlags;

use crate::filter_values::ImagePosition;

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

/// The last number `ChangeStamp` took, for the whole program.
static LAST_STAMP: AtomicU64 = AtomicU64::new(0);

/// A number that tells that a part of a tab changed (ADR 0028 L-Q22, T617): each new stamp and
/// each `renew` takes the next number of one counter for the whole program, so a stamp never
/// takes a number any stamp had before. A copy (`Clone`, `Default`) takes a new number too, so
/// two lists never share one. Stamps always compare equal, so the comparisons of whole tabs and
/// lists leave them out.
#[derive(Debug)]
pub struct ChangeStamp(u64);

impl ChangeStamp {
    pub(crate) fn new() -> Self {
        Self(next_stamp())
    }

    /// Takes a new number: the part changed.
    pub(crate) fn renew(&mut self) {
        self.0 = next_stamp();
    }

    pub(crate) fn get(&self) -> u64 {
        self.0
    }
}

fn next_stamp() -> u64 {
    LAST_STAMP.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
}

impl Default for ChangeStamp {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for ChangeStamp {
    fn clone(&self) -> Self {
        Self::new()
    }
}

impl PartialEq for ChangeStamp {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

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
    catalog: Option<Box<CatalogFolder>>,
    same_path: Option<u32>,
}

#[derive(Clone, Debug)]
struct Image {
    folder: u32,
    name: Box<OsStr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogFolder {
    pub volume_key: String,
    pub path: String,
    pub connected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CatalogEntry {
    pub flags: HitFlags,
    pub position: ImagePosition,
}

impl Default for CatalogEntry {
    fn default() -> Self {
        Self {
            flags: HitFlags::default(),
            position: ImagePosition::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CatalogIdentity<'a> {
    pub volume_key: &'a str,
    pub folder: &'a str,
    pub file_name: &'a str,
}

/// The catalog identities of a tab's images in tab order, their names kept in one text, so a
/// follow query (ADR 0030 K-Q155, T609) can tell the worker the tab's images without a string
/// per image.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogKeys {
    folders: Vec<(String, String)>,
    names: String,
    /// Each image's folder in `folders` and the end of its name in `names`.
    images: Vec<(u32, usize)>,
}

impl CatalogKeys {
    pub fn len(&self) -> usize {
        self.images.len()
    }

    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = CatalogIdentity<'_>> {
        let mut start = 0;
        self.images.iter().filter_map(move |&(folder, end)| {
            let begin = std::mem::replace(&mut start, end);
            let (volume_key, path) = self.folders.get(folder as usize)?;
            Some(CatalogIdentity {
                volume_key,
                folder: path,
                file_name: self.names.get(begin..end)?,
            })
        })
    }
}

/// What `TabFiles::follow_merge` made.
#[derive(Debug)]
pub struct FollowMerged {
    pub files: TabFiles,
    /// The new index of each old image; `None` for an image that left.
    pub moved_to: Vec<Option<u32>>,
    /// A kept image's path changed form (its folder moved or its volume came back or went).
    pub renamed: bool,
    /// An image came, left or changed place or path.
    pub changed: bool,
}

const NO_INDEX: u32 = u32::MAX;

/// A fast hash of a folder index and a file name for the follow merge's map of a tab's own
/// images (T609): a word at a time, as the merge hashes every image of a tab of 500,000 and the
/// keys come from the catalog, not from an attacker.
#[derive(Default)]
struct NameHasher(u64);

impl NameHasher {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

impl Hasher for NameHasher {
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            for (to, from) in word.iter_mut().zip(chunk) {
                *to = *from;
            }
            self.add(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.add(u64::from(value));
    }

    fn write_u32(&mut self, value: u32) {
        self.add(u64::from(value));
    }

    fn write_usize(&mut self, value: usize) {
        self.add(value as u64);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// An ordered tab image list with interned folder paths (ADR 0030 K9).
#[derive(Clone, Debug, Default)]
pub struct TabFiles {
    folders: Vec<Option<Folder>>,
    by_path: HashMap<FolderPath, u32>,
    images: Vec<Image>,
    catalog: Option<Vec<CatalogEntry>>,
    /// Renewed by every change of the images, their order, paths or catalog entries (T617); left
    /// out of the comparison.
    change: ChangeStamp,
}

impl PartialEq for TabFiles {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self.iter().eq(other.iter())
            && self.catalog == other.catalog
            && (self.catalog.is_none()
                || (0..self.len())
                    .all(|index| self.catalog_folder(index) == other.catalog_folder(index)))
    }
}

impl TabFiles {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn new_catalog(capacity: usize) -> Self {
        Self {
            images: Vec::with_capacity(capacity),
            catalog: Some(Vec::with_capacity(capacity)),
            ..Self::default()
        }
    }

    pub fn catalog_entry(&self, index: usize) -> Option<&CatalogEntry> {
        self.catalog.as_ref()?.get(index)
    }

    /// The number that changes with every change of the list (T617): a new list has a number no
    /// list had before, and each change below takes another (`ChangeStamp`). A change through
    /// `catalog_entry_mut`, `catalog_folder_mut` or `catalog_folders_mut` counts when it is asked
    /// for, whether or not a value is then written.
    pub(crate) fn change(&self) -> u64 {
        self.change.get()
    }

    pub fn catalog_entry_mut(&mut self, index: usize) -> Option<&mut CatalogEntry> {
        self.change.renew();
        self.catalog.as_mut()?.get_mut(index)
    }

    pub fn catalog_folder(&self, index: usize) -> Option<&CatalogFolder> {
        self.folder_entry(self.folder_index(index)?)?
            .catalog
            .as_deref()
    }

    pub fn catalog_folder_mut(&mut self, index: usize) -> Option<&mut CatalogFolder> {
        self.change.renew();
        self.folder_entry_mut(self.folder_index(index)?)?
            .catalog
            .as_deref_mut()
    }

    pub fn catalog_identity(&self, index: usize) -> Option<CatalogIdentity<'_>> {
        let folder = self.catalog_folder(index)?;
        Some(CatalogIdentity {
            volume_key: &folder.volume_key,
            folder: &folder.path,
            file_name: self.file_name(index)?.to_str()?,
        })
    }

    pub fn catalog_identity_of(&self, path: &Path) -> Option<CatalogIdentity<'_>> {
        self.catalog_identity(self.position(path)?)
    }

    pub fn is_offline_at(&self, index: usize) -> bool {
        self.catalog_folder(index)
            .is_some_and(|folder| !folder.connected)
    }

    pub fn is_offline(&self, path: &Path) -> bool {
        self.catalog.is_some()
            && self
                .position(path)
                .is_some_and(|index| self.is_offline_at(index))
    }

    pub fn offline_count(&self) -> usize {
        self.folders
            .iter()
            .flatten()
            .filter(|folder| {
                folder
                    .catalog
                    .as_ref()
                    .is_some_and(|catalog| !catalog.connected)
            })
            .map(|folder| folder.images.len())
            .sum()
    }

    pub fn offline_paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        (0..self.len())
            .filter(|&index| self.is_offline_at(index))
            .filter_map(|index| self.path(index))
    }

    pub(crate) fn catalog_folders(&self) -> impl Iterator<Item = (&Path, &CatalogFolder)> {
        self.folders.iter().flatten().filter_map(|folder| {
            (!folder.images.is_empty())
                .then_some((folder.path.0.as_path(), folder.catalog.as_deref()?))
        })
    }

    pub(crate) fn catalog_folders_mut(&mut self) -> impl Iterator<Item = &mut CatalogFolder> {
        self.change.renew();
        self.folders
            .iter_mut()
            .flatten()
            .filter(|folder| !folder.images.is_empty())
            .filter_map(|folder| folder.catalog.as_deref_mut())
    }

    pub(crate) fn add_catalog_folder(
        &mut self,
        path: &Path,
        catalog: CatalogFolder,
    ) -> Result<u32, TooManyFiles> {
        let mut previous = self.by_path.get(path).copied();
        while let Some(index) = previous {
            let Some(folder) = self.folder_entry(index) else {
                break;
            };
            if folder.catalog.as_deref() == Some(&catalog) {
                return Ok(index);
            }
            previous = folder.same_path;
        }
        check_count(self.folders.len(), 1)?;
        self.change.renew();
        let index = self.folders.len() as u32;
        let path = FolderPath(Arc::new(path.to_path_buf()));
        let same_path = self.by_path.insert(path.clone(), index);
        self.folders.push(Some(Folder {
            path,
            images: Vec::new(),
            catalog: Some(Box::new(catalog)),
            same_path,
        }));
        Ok(index)
    }

    pub(crate) fn append_catalog_name(
        &mut self,
        folder: u32,
        name: &OsStr,
        entry: CatalogEntry,
    ) -> Result<(), TooManyFiles> {
        self.push_catalog_image(folder, name.into(), entry)
    }

    fn push_catalog_image(
        &mut self,
        folder: u32,
        name: Box<OsStr>,
        entry: CatalogEntry,
    ) -> Result<(), TooManyFiles> {
        check_count(self.len(), 1)?;
        let index = self.len() as u32;
        let (Some(entries), Some(Some(folder_entry))) =
            (&mut self.catalog, self.folders.get_mut(folder as usize))
        else {
            return Err(TooManyFiles);
        };
        self.change.renew();
        folder_entry.images.push(index);
        self.images.push(Image { folder, name });
        entries.push(entry);
        Ok(())
    }

    /// The catalog identities of the images, in order, for a follow query (T609).
    pub fn catalog_keys(&self) -> CatalogKeys {
        let mut keys = CatalogKeys {
            images: Vec::with_capacity(self.len()),
            ..CatalogKeys::default()
        };
        let mut folders = vec![NO_INDEX; self.folders.len()];
        for image in &self.images {
            let Some(name) = image.name.to_str() else {
                continue;
            };
            let Some(slot) = folders.get_mut(image.folder as usize) else {
                continue;
            };
            if *slot == NO_INDEX {
                let Some(catalog) = self
                    .folder_entry(image.folder)
                    .and_then(|folder| folder.catalog.as_deref())
                else {
                    continue;
                };
                *slot = keys.folders.len() as u32;
                keys.folders
                    .push((catalog.volume_key.clone(), catalog.path.clone()));
            }
            keys.names.push_str(name);
            keys.images.push((*slot, keys.names.len()));
        }
        keys
    }

    /// The list after a follow answer of a catalog tab (ADR 0030 K-Q152, T609), built in one pass
    /// with a map by catalog identity, never by path. An image in both lists keeps its old place
    /// and takes the answer's entry and folder (so a folder that moved or a volume that came back
    /// shows its new form); an image only in `answer` comes after the nearest image before it in
    /// `answer` that this list also has, or at the start; an image only in this list leaves,
    /// unless `kept` names it (a Missing image, K-Q155), when it stays as it was.
    pub fn follow_merge(
        &self,
        mut answer: TabFiles,
        kept: &HashSet<CatalogIdentity<'_>>,
    ) -> Result<FollowMerged, TooManyFiles> {
        // Folders are matched first by their catalog identity, so an image is then found by its
        // old folder's index and its name: one short hash per image, not three strings.
        let mut old_folder_of: HashMap<(&str, &str), u32> = HashMap::new();
        let canonical: Vec<u32> = self
            .folders
            .iter()
            .enumerate()
            .map(|(index, folder)| {
                folder
                    .as_ref()
                    .and_then(|folder| folder.catalog.as_deref())
                    .map_or(NO_INDEX, |catalog| {
                        *old_folder_of
                            .entry((catalog.volume_key.as_str(), catalog.path.as_str()))
                            .or_insert(index as u32)
                    })
            })
            .collect();
        let answer_folder_in_old: Vec<u32> = answer
            .folders
            .iter()
            .map(|folder| {
                folder
                    .as_ref()
                    .and_then(|folder| folder.catalog.as_deref())
                    .and_then(|catalog| {
                        old_folder_of
                            .get(&(catalog.volume_key.as_str(), catalog.path.as_str()))
                            .copied()
                    })
                    .unwrap_or(NO_INDEX)
            })
            .collect();
        let has_catalog: Vec<bool> = answer
            .folders
            .iter()
            .map(|folder| {
                folder
                    .as_ref()
                    .is_some_and(|folder| folder.catalog.is_some())
            })
            .collect();
        let mut old: HashMap<(u32, &OsStr), u32, BuildHasherDefault<NameHasher>> =
            HashMap::with_capacity_and_hasher(self.len(), BuildHasherDefault::default());
        for (index, image) in self.images.iter().enumerate() {
            if let Some(&folder) = canonical.get(image.folder as usize)
                && folder != NO_INDEX
            {
                old.entry((folder, &*image.name)).or_insert(index as u32);
            }
        }
        // For each old image its index in `answer`; for each new image the old image it follows
        // (its index plus one, 0 for the start) and its index in `answer`.
        let mut from_answer = vec![NO_INDEX; self.len()];
        let mut inserted: Vec<(u32, u32)> = Vec::new();
        let mut anchor = 0;
        for (index, image) in answer.images.iter().enumerate() {
            if !has_catalog
                .get(image.folder as usize)
                .copied()
                .unwrap_or(false)
            {
                continue;
            }
            let folder = answer_folder_in_old
                .get(image.folder as usize)
                .copied()
                .unwrap_or(NO_INDEX);
            let found = if folder == NO_INDEX {
                None
            } else {
                old.get(&(folder, &*image.name))
            };
            match found {
                Some(&previous) => {
                    if let Some(slot) = from_answer.get_mut(previous as usize)
                        && *slot == NO_INDEX
                    {
                        *slot = index as u32;
                    }
                    anchor = previous + 1;
                }
                None => inserted.push((anchor, index as u32)),
            }
        }
        drop(old);
        // Stable: new images after the same old image keep the answer's order.
        inserted.sort_by_key(|&(anchor, _)| anchor);

        let mut merged = TabFiles::new_catalog(answer.len());
        let mut answer_folders = vec![NO_INDEX; answer.folders.len()];
        let mut old_folders = vec![NO_INDEX; self.folders.len()];
        let mut renamed_folders: Vec<Option<bool>> = vec![None; self.folders.len()];
        let mut moved_to = vec![None; self.len()];
        let mut renamed = false;
        let mut pending = inserted.into_iter().peekable();
        while let Some(&(0, index)) = pending.peek() {
            pending.next();
            merged.push_from_answer(&mut answer, index as usize, &mut answer_folders)?;
        }
        for (old_index, &answer_index) in from_answer.iter().enumerate() {
            let new_index = merged.len() as u32;
            let pushed = if answer_index != NO_INDEX {
                if let (Some(folder), Some(new_folder)) = (
                    self.folder_index(old_index),
                    answer.folder(answer_index as usize),
                ) && let Some(slot) = renamed_folders.get_mut(folder as usize)
                {
                    renamed |=
                        *slot.get_or_insert_with(|| self.folder(old_index) != Some(new_folder));
                }
                merged.push_from_answer(&mut answer, answer_index as usize, &mut answer_folders)?
            } else if self
                .catalog_identity(old_index)
                .is_some_and(|identity| kept.contains(&identity))
            {
                merged.push_kept(self, old_index, &mut old_folders)?
            } else {
                false
            };
            if !pushed {
                continue;
            }
            if let Some(slot) = moved_to.get_mut(old_index) {
                *slot = Some(new_index);
            }
            let anchor = old_index as u32 + 1;
            while let Some(&(after, index)) = pending.peek()
                && after == anchor
            {
                pending.next();
                merged.push_from_answer(&mut answer, index as usize, &mut answer_folders)?;
            }
        }
        // Every new image follows a kept one; any left over keeps the answer's order at the end.
        for (_, index) in pending {
            merged.push_from_answer(&mut answer, index as usize, &mut answer_folders)?;
        }
        let changed = renamed
            || merged.len() != self.len()
            || moved_to
                .iter()
                .enumerate()
                .any(|(old_index, new_index)| *new_index != Some(old_index as u32));
        Ok(FollowMerged {
            files: merged,
            moved_to,
            renamed,
            changed,
        })
    }

    /// Appends `source`'s folder `folder` once, remembering its index here in `cache`.
    fn merge_folder(
        &mut self,
        source: &TabFiles,
        folder: u32,
        cache: &mut [u32],
    ) -> Result<Option<u32>, TooManyFiles> {
        let Some(slot) = cache.get(folder as usize).copied() else {
            return Ok(None);
        };
        if slot != NO_INDEX {
            return Ok(Some(slot));
        }
        let Some((path, catalog)) = source
            .folder_entry(folder)
            .and_then(|entry| Some((entry.path.0.as_path(), entry.catalog.as_deref()?)))
        else {
            return Ok(None);
        };
        let index = self.add_catalog_folder(path, catalog.clone())?;
        if let Some(slot) = cache.get_mut(folder as usize) {
            *slot = index;
        }
        Ok(Some(index))
    }

    /// Moves `answer`'s image `index` here with its entry and folder. Returns whether it came.
    fn push_from_answer(
        &mut self,
        answer: &mut TabFiles,
        index: usize,
        folders: &mut [u32],
    ) -> Result<bool, TooManyFiles> {
        let Some(image) = answer.images.get_mut(index) else {
            return Ok(false);
        };
        let folder = image.folder;
        let name = std::mem::take(&mut image.name);
        let entry = answer.catalog_entry(index).copied().unwrap_or_default();
        let Some(folder) = self.merge_folder(answer, folder, folders)? else {
            return Ok(false);
        };
        self.push_catalog_image(folder, name, entry)?;
        Ok(true)
    }

    /// Copies `old`'s image `index` here as it was. Returns whether it came.
    fn push_kept(
        &mut self,
        old: &TabFiles,
        index: usize,
        folders: &mut [u32],
    ) -> Result<bool, TooManyFiles> {
        let (Some(image), Some(entry)) = (old.images.get(index), old.catalog_entry(index)) else {
            return Ok(false);
        };
        let Some(folder) = self.merge_folder(old, image.folder, folders)? else {
            return Ok(false);
        };
        self.push_catalog_image(folder, image.name.clone(), *entry)?;
        Ok(true)
    }

    pub fn append_catalog(
        &mut self,
        path: &Path,
        folder: CatalogFolder,
        entry: CatalogEntry,
    ) -> Result<(), TooManyFiles> {
        check_count(self.len(), 1)?;
        if self.catalog.is_none() {
            return Err(TooManyFiles);
        }
        let (parent, name) = split(path);
        let folder = self.add_catalog_folder(parent, folder)?;
        self.append_catalog_name(folder, name, entry)
    }

    pub fn insert_catalog(
        &mut self,
        index: usize,
        path: &Path,
        folder: CatalogFolder,
        entry: CatalogEntry,
    ) -> Result<bool, TooManyFiles> {
        if index > self.len() || self.catalog.is_none() {
            return Ok(false);
        }
        self.append_catalog(path, folder, entry)?;
        if let Some(images) = self.images.get_mut(index..) {
            images.rotate_right(1);
        }
        if let Some(entries) = self
            .catalog
            .as_mut()
            .and_then(|entries| entries.get_mut(index..))
        {
            entries.rotate_right(1);
        }
        self.rebuild_positions();
        Ok(true)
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
        let mut folder = self.folder_entry(*self.by_path.get(parent)?)?;
        let mut matched: Option<usize> = None;
        loop {
            let index = folder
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
                });
            matched = match (matched, index) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let Some(other) = folder
                .same_path
                .and_then(|folder| self.folder_entry(folder))
            else {
                return matched;
            };
            folder = other;
        }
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
        let catalog = self.catalog.as_ref().map_or(0, |entries| {
            entries.capacity() * size_of::<CatalogEntry>()
                + self
                    .folders
                    .iter()
                    .flatten()
                    .filter_map(|folder| folder.catalog.as_ref())
                    .map(|folder| {
                        size_of::<CatalogFolder>()
                            + folder.volume_key.capacity()
                            + folder.path.capacity()
                    })
                    .sum::<usize>()
        });
        folders
            + catalog
            + names
            + self.folders.capacity() * size_of::<Option<Folder>>()
            + self.images.capacity() * size_of::<Image>()
            + self.by_path.capacity() * size_of::<(FolderPath, u32)>()
    }

    pub fn push(&mut self, path: PathBuf) -> Result<(), TooManyFiles> {
        if self.catalog.is_some() {
            return Err(TooManyFiles);
        }
        check_count(self.len(), 1)?;
        let index = self.len() as u32;
        let image = self.make_image(&path)?;
        self.change.renew();
        if let Some(folder) = self.folder_entry_mut(image.folder) {
            folder.images.push(index);
        }
        self.images.push(image);
        Ok(())
    }

    pub fn extend(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> Result<(), TooManyFiles> {
        if self.catalog.is_some() {
            return Err(TooManyFiles);
        }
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
        self.change.renew();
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
        if self.catalog.is_some() || index > self.len() {
            return Ok(false);
        }
        check_count(self.len(), 1)?;
        let image = self.make_image(&path)?;
        self.change.renew();
        self.images.insert(index, image);
        self.rebuild_positions();
        Ok(true)
    }

    pub fn remove(&mut self, index: usize) -> Option<PathBuf> {
        let path = self.path(index)?;
        self.change.renew();
        self.images.remove(index);
        if let Some(entries) = &mut self.catalog {
            entries.remove(index);
        }
        self.rebuild_positions();
        Some(path)
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&Path) -> bool) {
        // Evaluate the predicate before changing the list so a caller panic keeps the index valid.
        let kept = self.iter().map(|path| keep(&path)).collect::<Vec<_>>();
        if kept.contains(&false) {
            self.change.renew();
        }
        let mut keep_images = kept.iter().copied();
        self.images.retain(|_| keep_images.next() == Some(true));
        if let Some(entries) = &mut self.catalog {
            let mut keep_entries = kept.into_iter();
            entries.retain(|_| keep_entries.next() == Some(true));
        }
        self.rebuild_positions();
    }

    pub fn reverse(&mut self) {
        self.change.renew();
        self.images.reverse();
        if let Some(entries) = &mut self.catalog {
            entries.reverse();
        }
        self.rebuild_positions();
    }

    /// Applies a permutation given as the old index of each new entry.
    pub fn reorder(&mut self, order: &[usize]) -> bool {
        if !reorder_entries_with(&mut self.images, order, |a, b| {
            if let Some(entries) = &mut self.catalog {
                entries.swap(a, b);
            }
        }) {
            return false;
        }
        self.change.renew();
        self.rebuild_positions();
        true
    }

    pub fn clear(&mut self) {
        self.change.renew();
        self.images.clear();
        if let Some(entries) = &mut self.catalog {
            entries.clear();
        }
        self.folders.clear();
        self.by_path.clear();
    }

    pub fn set(&mut self, index: usize, path: PathBuf) -> Result<bool, TooManyFiles> {
        if self.catalog.is_some() || index >= self.len() {
            return Ok(false);
        }
        let image = self.make_image(&path)?;
        self.change.renew();
        if let Some(entry) = self.images.get_mut(index) {
            *entry = image;
        }
        self.rebuild_positions();
        Ok(true)
    }

    pub fn set_folder(&mut self, index: u32, path: PathBuf) -> bool {
        if self.catalog.is_some() {
            return false;
        }
        let Some(Some(folder)) = self.folders.get_mut(index as usize) else {
            return false;
        };
        self.change.renew();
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
            catalog: None,
            same_path: None,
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
        Some(join(self.folder(index)?, self.file_name(index)?))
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

    /// A new list from `paths`; when it lists the same paths as a list without catalog entries,
    /// it keeps the list's change number (`change`, T617): nothing changed.
    fn replace_all(&mut self, paths: Vec<PathBuf>) -> Result<(), TooManyFiles> {
        let same = self.catalog.is_none() && self.same_paths(&paths);
        let change = std::mem::take(&mut self.change);
        *self = Self::from_paths(paths)?;
        if same {
            self.change = change;
        }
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
    reorder_entries_with(entries, order, |_, _| {})
}

fn reorder_entries_with<T>(
    entries: &mut [T],
    order: &[usize],
    mut swapped: impl FnMut(usize, usize),
) -> bool {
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
            swapped(index, next);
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
    #[cfg(not(windows))]
    if let Some(path) = path.to_str()
        && path.starts_with(r"\\?\RawStrideOffline\")
        && let Some((folder, name)) = path.rsplit_once('\\')
    {
        return (Path::new(folder), OsStr::new(name));
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => (parent, name),
        _ => (Path::new(""), path.as_os_str()),
    }
}

#[cfg(not(windows))]
fn join(folder: &Path, name: &OsStr) -> PathBuf {
    if folder
        .as_os_str()
        .as_encoded_bytes()
        .starts_with(br"\\?\RawStrideOffline\")
    {
        let mut path = folder.as_os_str().to_os_string();
        path.push("\\");
        path.push(name);
        path.into()
    } else {
        folder.join(name)
    }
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

    #[test]
    fn catalog_entries_follow_removal_retention_and_order() {
        let paths =
            ["first/a.jpg", "second/b.jpg", "first/c.jpg", "second/d.jpg"].map(PathBuf::from);
        let mut files = TabFiles::new_catalog(paths.len());
        for (index, path) in paths.iter().enumerate() {
            let connected = index % 2 == 0;
            let position = ImagePosition::At {
                latitude: index as f64,
                longitude: 18.0,
            };
            files
                .append_catalog(
                    path,
                    CatalogFolder {
                        volume_key: if connected { "one" } else { "two" }.into(),
                        path: if connected { "first" } else { "second" }.into(),
                        connected,
                    },
                    CatalogEntry {
                        flags: HitFlags::new(!connected, index == 2, index == 3),
                        position,
                    },
                )
                .unwrap();
        }
        let original = files.clone();
        let check = |files: &TabFiles, order: &[usize]| {
            assert_eq!(files.len(), order.len());
            assert_eq!(
                files.offline_count(),
                order.iter().filter(|&&old| old % 2 != 0).count()
            );
            for (index, &old) in order.iter().enumerate() {
                let identity = original.catalog_identity(old).unwrap();
                assert_eq!(files.path(index).as_ref(), Some(&paths[old]));
                assert_eq!(files.catalog_identity(index), Some(identity));
                assert_eq!(files.catalog_identity_of(&paths[old]), Some(identity));
                assert_eq!(files.catalog_entry(index), original.catalog_entry(old));
                assert_eq!(files.is_offline_at(index), old % 2 != 0);
            }
        };
        check(&files, &[0, 1, 2, 3]);
        assert_eq!(files.take(1), Some(paths[1].clone()));
        check(&files, &[0, 2, 3]);
        files.keep(|path| path != paths[0]);
        assert_eq!(files.catalog_identity_of(&paths[0]), None);
        check(&files, &[2, 3]);
        files.reverse_order();
        check(&files, &[3, 2]);
        assert!(!files.reorder_by(&[1, 1]));
        check(&files, &[3, 2]);
        assert!(files.reorder_by(&[1, 0]));
        check(&files, &[2, 3]);
        files.clear_all();
        assert!(files.is_empty());
        assert_eq!(files.offline_count(), 0);
        assert_eq!(files.catalog_entry(0), None);
        assert!(files.append_path(paths[0].clone()).is_err());
    }

    #[test]
    fn catalog_paths_require_entries_and_replacement_can_open_a_folder_list() {
        let a = PathBuf::from("first/a.jpg");
        let b = PathBuf::from("first/b.jpg");
        let folder = CatalogFolder {
            volume_key: "disk".into(),
            path: "first".into(),
            connected: true,
        };
        let mut files = TabFiles::new_catalog(2);
        files
            .append_catalog(&a, folder.clone(), CatalogEntry::default())
            .unwrap();
        let before = files.clone();
        assert!(files.append_path(b.clone()).is_err());
        assert!(files.append_paths([b.clone()]).is_err());
        assert_eq!(files.insert_at(0, b.clone()), Ok(false));
        assert_eq!(files.set_path(0, b.clone()), Ok(false));
        assert_eq!(files, before);

        let entry = CatalogEntry {
            flags: HitFlags::new(false, false, true),
            ..CatalogEntry::default()
        };
        assert_eq!(files.insert_catalog(0, &b, folder, entry), Ok(true));
        assert_eq!(files.catalog_entry(0), Some(&entry));
        assert_eq!(files.catalog_entry(1), Some(&CatalogEntry::default()));
        assert_eq!(files.catalog_identity(0).unwrap().file_name, "b.jpg");

        files.replace_all(vec![a.clone()]).unwrap();
        assert_eq!(files.catalog_identity(0), None);
        assert_eq!(files.catalog_identity_of(&a), None);
        assert_eq!(files.catalog_entry(0), None);
        assert!(!files.is_offline(&a));
        assert_eq!(files.offline_count(), 0);
        files.append_path(b).unwrap();
    }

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
