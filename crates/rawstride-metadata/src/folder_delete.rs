//! Deleting a whole folder to the Windows Recycle Bin (ADR 0035 §2.10, step FO5; T646).
//!
//! - [`look`] counts what the folder holds, for the question before the delete, and refuses a
//!   folder that must not or cannot go. It changes nothing.
//! - [`MetadataWorker::delete_folder`](crate::MetadataWorker::delete_folder) looks again with the
//!   same checks, deletes nothing when the contents differ from what the question showed, checks
//!   that no program holds anything in the folder, and then makes one Windows call on the folder
//!   itself. [`Outcome`] says what the disk shows afterwards, whatever Windows answered.
//!
//! Nothing is ever deleted permanently: every check comes before the one call, and any check that
//! fails or cannot be made refuses the delete. Paths in the answers are built from the path as it
//! was sent; the disk is reached by the resolved path.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use windows_sys::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_LOCK_VIOLATION, ERROR_PATH_NOT_FOUND, ERROR_SHARING_VIOLATION,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FindClose, FindFirstFileW,
    WIN32_FIND_DATAW,
};
use windows_sys::Win32::UI::Shell::{
    CSIDL_DESKTOPDIRECTORY, CSIDL_FLAG_DONT_VERIFY, CSIDL_MYPICTURES, CSIDL_PERSONAL,
    CSIDL_PROFILE, CSIDL_PROGRAM_FILES, CSIDL_PROGRAM_FILESX86, CSIDL_WINDOWS, SHGFP_TYPE_CURRENT,
    SHGetFolderPathW,
};

use crate::folder::{self, Refusal};
use crate::recycle::{self, DeleteRefusal, MAX_PATH_UNITS};

/// The most names in [`Look::names`].
const NAMES: usize = 5;

/// The folder of every drive that holds its Recycle Bin.
const BIN_FOLDER: &str = "$Recycle.Bin";

/// What one item in the folder is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    File,
    Folder,
    /// A junction or a symbolic link, to a file or a folder. Never entered.
    Link,
}

/// One item in the folder, at any depth.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The path below the folder.
    pub path: PathBuf,
    pub kind: Kind,
    /// A file's size in bytes; 0 for a folder and a link.
    pub bytes: u64,
    /// A file's write time. `None` for a folder, whose time Windows can update late, and a link.
    pub written: Option<SystemTime>,
}

/// What a folder holds, hidden files included. The question shows the numbers; the delete compares
/// `items` with what is there then.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// The folder, the image extensions and RawStride's data folder as they were sent. The delete
    /// makes its own look with them.
    pub folder: PathBuf,
    pub image_extensions: Vec<String>,
    pub data_folder: PathBuf,
    /// Files with one of the image extensions.
    pub images: usize,
    pub other_files: usize,
    /// Subfolders at every depth.
    pub subfolders: usize,
    pub links: usize,
    /// The size of all files.
    pub bytes: u64,
    /// The names of the first other files by path, at most five.
    pub names: Vec<String>,
    /// Everything in the folder, sorted by path.
    pub items: Vec<Item>,
}

/// A folder a delete may not take away (FO-Q43, FO-Q47).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Windows,
    ProgramFiles,
    ProgramFilesX86,
    /// The folder RawStride runs from.
    Program,
    /// RawStride's data folder, which the caller sends.
    Data,
    Profile,
    Pictures,
    Documents,
    Desktop,
}

impl Place {
    pub const ALL: [Place; 9] = [
        Place::Windows,
        Place::ProgramFiles,
        Place::ProgramFilesX86,
        Place::Program,
        Place::Data,
        Place::Profile,
        Place::Pictures,
        Place::Documents,
        Place::Desktop,
    ];

    /// Whether everything inside the place is protected too, and not only the place itself.
    fn protects_inside(self) -> bool {
        match self {
            Place::Windows
            | Place::ProgramFiles
            | Place::ProgramFilesX86
            | Place::Program
            | Place::Data => true,
            Place::Profile | Place::Pictures | Place::Documents | Place::Desktop => false,
        }
    }

    /// Asks Windows where the place is, also when it does not exist now.
    fn ask(self) -> Result<PathBuf, String> {
        let id = match self {
            Place::Windows => CSIDL_WINDOWS,
            Place::ProgramFiles => CSIDL_PROGRAM_FILES,
            Place::ProgramFilesX86 => CSIDL_PROGRAM_FILESX86,
            Place::Profile => CSIDL_PROFILE,
            Place::Pictures => CSIDL_MYPICTURES,
            Place::Documents => CSIDL_PERSONAL,
            Place::Desktop => CSIDL_DESKTOPDIRECTORY,
            Place::Program => {
                let program = std::env::current_exe().map_err(|error| error.to_string())?;
                return program
                    .parent()
                    .map(Path::to_path_buf)
                    .ok_or_else(|| "the program has no folder".to_owned());
            }
            Place::Data => return Err("the caller did not send it".to_owned()),
        };
        shell_folder(id)
    }
}

/// Why a folder was not deleted. Nothing has been changed on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub reason: Reason,
    /// What the reason is about, in the folder or the folder itself; `None` when it is about the
    /// folder as a whole or its drive.
    pub item: Option<PathBuf>,
}

impl Refused {
    fn new(reason: Reason) -> Self {
        Refused { reason, item: None }
    }

    fn at(item: PathBuf, reason: Reason) -> Self {
        Refused {
            reason,
            item: Some(item),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The caller's flag stopped the look.
    Cancelled,
    /// The path as sent, or the one it resolves to, is not a full path or could be read by Windows
    /// as another folder's.
    InvalidPath,
    /// The checks a rename makes of its folder: a link, a drive's root, a card, not a folder.
    Folder(Refusal),
    /// The drive's Recycle Bin, or a total size above its capacity.
    RecycleBin(DeleteRefusal),
    /// The folder is or lies in a drive's `$Recycle.Bin`.
    InRecycleBin,
    /// The item's full path has 260 UTF-16 units or more.
    PathTooLong,
    /// The item cannot be read; holds the system's error text.
    Unreadable(String),
    /// The item is only in the cloud (FO-Q49).
    OnlyInCloud,
    /// The folder is or holds the place, or lies in one that is protected as a whole.
    Protected(Place),
    /// The place could not be found out; holds the reason.
    PlaceUnknown(Place, String),
    /// Another program holds the item.
    OpenElsewhere,
}

/// What a delete whose checks all passed did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The folder is in the Recycle Bin.
    Gone,
    /// The contents are not those of the look sent, so nothing was deleted. Holds the new look.
    Differs(Box<Look>),
    /// The folder is still there after the Windows call. `missing` are the items no longer in it,
    /// empty when it is whole; `left` are those that are.
    StillThere {
        reason: DeleteRefusal,
        missing: Vec<PathBuf>,
        left: Vec<PathBuf>,
    },
    /// What happened cannot be seen on the disk. Holds Windows' reason when its call failed.
    Unknown { reason: Option<DeleteRefusal> },
}

/// What `folder` holds, or why it cannot be deleted (ADR 0035 §2.10). Changes nothing. Run it on a
/// thread of its own: a large folder takes a while. `cancel` stops it with [`Reason::Cancelled`].
///
/// `image_extensions` say which files are images, in any case and without the dot; `data_folder`
/// is RawStride's data folder, a protected place. Files that other programs hold open are not
/// looked for: RawStride itself still shows the folder's images then.
pub fn look(
    folder: &Path,
    image_extensions: &[String],
    data_folder: &Path,
    cancel: &AtomicBool,
) -> Result<Look, Refused> {
    look_with(&Windows, folder, image_extensions, data_folder, cancel).map(|(look, _)| look)
}

/// Sends the folder of `seen` to the Recycle Bin when a new look finds the same contents and no
/// program holds anything in it. An error means that a check failed and nothing was deleted.
pub(crate) fn delete(seen: &Look) -> Result<Outcome, Refused> {
    delete_with(&Windows, seen)
}

/// What the checks ask Windows and the disk. The tests replace single answers, and always
/// [`Disk::recycle`].
trait Disk {
    /// The volume's root and whether it is a card.
    fn volume(&self, folder: &Path) -> io::Result<(PathBuf, bool)> {
        recycle::folder_volume(folder)
    }

    /// The capacity of the Recycle Bin of the folder's drive.
    fn capacity(&self, folder: &Path) -> Result<u64, DeleteRefusal> {
        recycle::drive_of(folder).map(|(_, _, capacity)| capacity)
    }

    /// The resolved path in the form the call gets.
    fn normal_form(&self, resolved: &Path) -> Result<PathBuf, DeleteRefusal> {
        recycle::normal_form(resolved)
    }

    fn place(&self, place: Place) -> Result<PathBuf, String> {
        place.ask()
    }

    /// The attributes of the item `path`, given those its folder's listing holds.
    fn attributes(&self, _path: &Path, listed: u32) -> u32 {
        listed
    }

    fn list(&self, folder: &Path) -> io::Result<fs::ReadDir> {
        fs::read_dir(folder)
    }

    fn open(&self, path: &Path, kind: Kind, share: u32) -> io::Result<()> {
        open(path, kind, share)
    }

    fn volume_name(&self, folder: &Path) -> Option<String> {
        recycle::volume_name_of(folder)
    }

    /// The one call that deletes.
    fn recycle(&self, folder: &Path) -> Result<(), DeleteRefusal> {
        recycle::recycle_folder(folder)
    }
}

struct Windows;

impl Disk for Windows {}

/// Where a folder that passed the checks is.
struct Resolved {
    /// As `canonicalize` gives it, for reading the disk: no length limit and no name read as
    /// another.
    path: PathBuf,
    /// The same without `\\?\`, for the length limit and the Windows call.
    normal: PathBuf,
}

fn look_with(
    disk: &dyn Disk,
    folder: &Path,
    image_extensions: &[String],
    data_folder: &Path,
    cancel: &AtomicBool,
) -> Result<(Look, Resolved), Refused> {
    let resolved = check_folder(disk, folder, data_folder)?;
    let capacity = bin_capacity(disk, &resolved)?;
    let folder_units = recycle::units(&resolved.normal);
    if folder_units >= MAX_PATH_UNITS {
        return Err(Refused::at(folder.to_path_buf(), Reason::PathTooLong));
    }

    let items = walk(disk, &resolved.path, folder, &mut |item, attributes| {
        let refuse = |reason| Err(Refused::at(folder.join(&item.path), reason));
        if cancel.load(Ordering::Acquire) {
            return Err(Refused::new(Reason::Cancelled));
        }
        if only_in_cloud(attributes) {
            return refuse(Reason::OnlyInCloud);
        }
        // The separator between the two counts too.
        let units = folder_units
            .saturating_add(1)
            .saturating_add(recycle::units(&item.path));
        if units >= MAX_PATH_UNITS {
            return refuse(Reason::PathTooLong);
        }
        // A subfolder is read when it is listed.
        if item.kind == Kind::File {
            let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
            match disk.open(&resolved.path.join(&item.path), Kind::File, share) {
                Err(error) if !is_held(&error) => {
                    return refuse(Reason::Unreadable(error.to_string()));
                }
                _ => {}
            }
        }
        Ok(())
    })?;
    // An empty folder, or a flag set at the last item.
    if cancel.load(Ordering::Acquire) {
        return Err(Refused::new(Reason::Cancelled));
    }

    let mut look = Look {
        folder: folder.to_path_buf(),
        image_extensions: image_extensions.to_vec(),
        data_folder: data_folder.to_path_buf(),
        ..Look::default()
    };
    for item in &items {
        look.bytes = look.bytes.saturating_add(item.bytes);
        let count = match item.kind {
            Kind::Folder => &mut look.subfolders,
            Kind::Link => &mut look.links,
            Kind::File if is_image(&item.path, image_extensions) => &mut look.images,
            Kind::File => {
                if look.names.len() < NAMES
                    && let Some(name) = item.path.file_name()
                {
                    look.names.push(name.to_string_lossy().into_owned());
                }
                &mut look.other_files
            }
        };
        *count = count.saturating_add(1);
    }
    look.items = items;
    check_fits(look.bytes, capacity)?;
    Ok((look, resolved))
}

/// The capacity of the Recycle Bin the folder would go to, or why its drive refuses a delete.
fn bin_capacity(disk: &dyn Disk, folder: &Resolved) -> Result<u64, Refused> {
    disk.capacity(&folder.path)
        .map_err(|reason| Refused::new(Reason::RecycleBin(reason)))
}

fn check_fits(bytes: u64, capacity: u64) -> Result<(), Refused> {
    if bytes > capacity {
        return Err(Refused::new(Reason::RecycleBin(DeleteRefusal::TooLarge {
            bytes,
            capacity,
        })));
    }
    Ok(())
}

fn delete_with(disk: &dyn Disk, seen: &Look) -> Result<Outcome, Refused> {
    let (now, resolved) = look_with(
        disk,
        &seen.folder,
        &seen.image_extensions,
        &seen.data_folder,
        &AtomicBool::new(false),
    )?;
    if now.items != seen.items {
        return Ok(Outcome::Differs(Box::new(now)));
    }

    // What the answer is judged by is kept from before the call.
    let root = || Refused::new(Reason::Folder(Refusal::Root));
    let parent = resolved.path.parent().ok_or_else(root)?;
    let name = resolved.path.file_name().ok_or_else(root)?;
    let volume = disk
        .volume_name(parent)
        .ok_or_else(|| Refused::new(Reason::RecycleBin(DeleteRefusal::NoRecycleBin)))?;

    for item in now.items.iter().filter(|item| item.kind != Kind::Link) {
        check_free(
            disk,
            &resolved.path.join(&item.path),
            item.kind,
            seen.folder.join(&item.path),
        )?;
    }
    check_free(disk, &resolved.path, Kind::Folder, seen.folder.clone())?;
    // The look asked before it listed the folder, which can take a while. A bin turned off or made
    // smaller since then would make the call delete permanently.
    check_fits(now.bytes, bin_capacity(disk, &resolved)?)?;

    let answer = disk.recycle(&resolved.normal);
    Ok(outcome(
        disk,
        &now,
        &resolved.path,
        (parent, name),
        &volume,
        answer.err(),
    ))
}

/// Every check that needs only the folder itself, in the order that never opens a folder that is
/// only in the cloud and never resolves a path that Windows could change.
fn check_folder(disk: &dyn Disk, folder: &Path, data_folder: &Path) -> Result<Resolved, Refused> {
    let refused_folder = |refusal| Refused::new(Reason::Folder(refusal));
    if !recycle::is_plain_path(folder) {
        return Err(Refused::new(Reason::InvalidPath));
    }
    // Refused as sent: the root of a `subst` drive resolves to an ordinary folder, which the checks
    // below would let through.
    let (Some(parent), Some(name)) = (folder.parent(), folder.file_name()) else {
        return Err(refused_folder(Refusal::Root));
    };
    let listed = listed_attributes(&parent.join(name))
        .map_err(|error| refused_folder(Refusal::from(error)))?;
    if only_in_cloud(disk.attributes(Path::new(""), listed)) {
        return Err(Refused::at(folder.to_path_buf(), Reason::OnlyInCloud));
    }
    let source = folder::check_source(folder, |path| disk.volume(path)).map_err(refused_folder)?;
    let (_, card) = source.volume;
    if card {
        return Err(refused_folder(Refusal::SourceCard));
    }
    let forms = [parts(folder), parts(&source.path)];
    let bin = BIN_FOLDER.to_lowercase();
    if forms.iter().flatten().any(|part| *part == bin) {
        return Err(Refused::new(Reason::InRecycleBin));
    }
    check_places(disk, &forms, data_folder)?;
    let normal = disk
        .normal_form(&source.path)
        .map_err(|reason| Refused::new(Reason::RecycleBin(reason)))?;
    // A link or a short name can lead to a folder whose name ends in a dot or a space. Every check
    // reads it through `\\?\`, but the call gets this form, which Windows would read as the folder
    // without the dot or the space.
    if !recycle::is_plain_path(&normal) {
        return Err(Refused::new(Reason::InvalidPath));
    }
    Ok(Resolved {
        path: source.path,
        normal,
    })
}

/// Refuses a folder that is or holds a protected place, or lies in one protected as a whole.
/// `forms` are the folder's path as sent and resolved; each is compared with both forms of each
/// place.
fn check_places(disk: &dyn Disk, forms: &[Vec<String>], data_folder: &Path) -> Result<(), Refused> {
    for place in Place::ALL {
        let unknown = |text: String| Refused::new(Reason::PlaceUnknown(place, text));
        let path = match place {
            Place::Data => data_folder.to_path_buf(),
            _ => disk.place(place).map_err(unknown)?,
        };
        if !path.is_absolute() {
            return Err(unknown(format!("not a full path: {}", path.display())));
        }
        let mut places = vec![parts(&path)];
        match path.canonicalize() {
            Ok(resolved) => places.push(parts(&resolved)),
            // A place that does not exist has only the one form.
            Err(error)
                if is_code(&error, ERROR_FILE_NOT_FOUND)
                    || is_code(&error, ERROR_PATH_NOT_FOUND) => {}
            Err(error) => return Err(unknown(error.to_string())),
        }
        let protected = forms.iter().any(|folder| {
            places.iter().any(|place_parts| {
                place_parts.starts_with(folder)
                    || (place.protects_inside() && folder.starts_with(place_parts))
            })
        });
        if protected {
            return Err(Refused::new(Reason::Protected(place)));
        }
    }
    Ok(())
}

/// The parts of a full path in lower case, the drive or share first and the same with `\\?\`.
fn parts(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|component| match component {
            Component::Prefix(prefix) => Some(match prefix.kind() {
                Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                    format!("{}:", char::from(letter)).to_lowercase()
                }
                Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => format!(
                    r"\\{}\{}",
                    server.to_string_lossy(),
                    share.to_string_lossy()
                )
                .to_lowercase(),
                _ => prefix.as_os_str().to_string_lossy().to_lowercase(),
            }),
            Component::RootDir | Component::CurDir => None,
            Component::ParentDir | Component::Normal(_) => {
                Some(component.as_os_str().to_string_lossy().to_lowercase())
            }
        })
        .collect()
}

/// Whether the attributes from a listing say that reading the item would download it.
fn only_in_cloud(attributes: u32) -> bool {
    attributes
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
        != 0
}

fn is_image(path: &Path, extensions: &[String]) -> bool {
    path.extension()
        .is_some_and(|own| extensions.iter().any(|one| own.eq_ignore_ascii_case(one)))
}

/// Everything below `root`, sorted by path; links are not entered. `each` gets an item with its
/// attributes from the listing before anything opens the item, and can stop the walk. `folder` is
/// the root's path as sent, for the errors.
fn walk(
    disk: &dyn Disk,
    root: &Path,
    folder: &Path,
    each: &mut dyn FnMut(&Item, u32) -> Result<(), Refused>,
) -> Result<Vec<Item>, Refused> {
    let mut items = Vec::new();
    let mut waiting = vec![PathBuf::new()];
    while let Some(inside) = waiting.pop() {
        let unreadable =
            |error: io::Error| Refused::at(below(folder, &inside), unreadable_reason(&error));
        for entry in disk.list(&below(root, &inside)).map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            let path = inside.join(entry.file_name());
            // From the listing on Windows: neither call opens the item.
            let metadata = entry
                .metadata()
                .map_err(|error| Refused::at(folder.join(&path), unreadable_reason(&error)))?;
            let kind = if metadata.file_type().is_symlink() {
                Kind::Link
            } else if metadata.is_dir() {
                Kind::Folder
            } else {
                Kind::File
            };
            let file = kind == Kind::File;
            let item = Item {
                bytes: if file { metadata.len() } else { 0 },
                written: if file { metadata.modified().ok() } else { None },
                kind,
                path,
            };
            each(
                &item,
                disk.attributes(&item.path, metadata.file_attributes()),
            )?;
            if kind == Kind::Folder {
                waiting.push(item.path.clone());
            }
            items.push(item);
        }
    }
    items.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(items)
}

/// `inside` below `base`, without the separator `join` adds for an empty path.
fn below(base: &Path, inside: &Path) -> PathBuf {
    if inside.as_os_str().is_empty() {
        base.to_path_buf()
    } else {
        base.join(inside)
    }
}

fn unreadable_reason(error: &io::Error) -> Reason {
    Reason::Unreadable(error.to_string())
}

/// Refuses an item another program holds, seen by opening it without sharing (T645). The handle is
/// closed before the next item. `shown` is the item's path in the answer.
fn check_free(disk: &dyn Disk, path: &Path, kind: Kind, shown: PathBuf) -> Result<(), Refused> {
    disk.open(path, kind, 0).map_err(|error| {
        Refused::at(
            shown,
            if is_held(&error) {
                Reason::OpenElsewhere
            } else {
                unreadable_reason(&error)
            },
        )
    })
}

/// Opens a file for reading, or a folder for listing, and closes it again. A link put in the
/// item's place is not followed.
fn open(path: &Path, kind: Kind, share: u32) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.share_mode(share);
    match kind {
        Kind::Folder => options
            .access_mode(FILE_LIST_DIRECTORY)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT),
        Kind::File | Kind::Link => options
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT),
    };
    options.open(path).map(drop)
}

fn is_held(error: &io::Error) -> bool {
    is_code(error, ERROR_SHARING_VIOLATION) || is_code(error, ERROR_LOCK_VIOLATION)
}

fn is_code(error: &io::Error, code: u32) -> bool {
    error.raw_os_error() == i32::try_from(code).ok()
}

/// What the disk shows after the call. `failure` is Windows' reason when the call failed; it never
/// decides the outcome. The volume is compared last, so that everything read before it was read on
/// the volume from before the call.
fn outcome(
    disk: &dyn Disk,
    before: &Look,
    path: &Path,
    (parent, name): (&Path, &std::ffi::OsStr),
    volume: &str,
    failure: Option<DeleteRefusal>,
) -> Outcome {
    let Some(state) = state_after(disk, before, path, (parent, name)) else {
        return Outcome::Unknown { reason: failure };
    };
    if disk.volume_name(parent).as_deref() != Some(volume) {
        return Outcome::Unknown { reason: failure };
    }
    match state {
        After::Gone => Outcome::Gone,
        After::Left { missing, left } => Outcome::StillThere {
            reason: failure.unwrap_or_else(|| {
                DeleteRefusal::Failed(
                    "Windows reported no error, but the folder is still there".to_owned(),
                )
            }),
            missing,
            left,
        },
    }
}

enum After {
    Gone,
    Left {
        missing: Vec<PathBuf>,
        left: Vec<PathBuf>,
    },
}

/// Whether the parent still lists the folder, and what is left in it; `None` when either cannot be
/// read in full.
fn state_after(
    disk: &dyn Disk,
    before: &Look,
    path: &Path,
    (parent, name): (&Path, &std::ffi::OsStr),
) -> Option<After> {
    let key = name.to_string_lossy().to_lowercase();
    let mut listed = None;
    for entry in disk.list(parent).ok()? {
        let entry = entry.ok()?;
        if entry.file_name().to_string_lossy().to_lowercase() == key {
            listed = Some(entry.file_type().ok()?);
        }
    }
    let Some(kind) = listed else {
        return Some(After::Gone);
    };
    // Something else has the name now: what became of the folder cannot be seen.
    if kind.is_symlink() || !kind.is_dir() {
        return None;
    }
    let items = walk(disk, path, &before.folder, &mut |_, _| Ok(())).ok()?;
    let there: HashSet<(&Path, Kind)> = items
        .iter()
        .map(|item| (item.path.as_path(), item.kind))
        .collect();
    let shown = |item: &Item| before.folder.join(&item.path);
    Some(After::Left {
        missing: before
            .items
            .iter()
            .filter(|item| !there.contains(&(item.path.as_path(), item.kind)))
            .map(shown)
            .collect(),
        left: items.iter().map(shown).collect(),
    })
}

/// The attributes of `path` as the listing of its folder holds them, also when `path` ends in a
/// short name. The item itself is not opened.
fn listed_attributes(path: &Path) -> io::Result<u32> {
    let absolute = std::path::absolute(path)?;
    // `\\?\` lifts the length limit on the path as sent; only the resolved path is limited.
    let on_a_drive = matches!(
        absolute.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_))
    );
    let full = if on_a_drive {
        let mut verbatim = OsString::from(r"\\?\");
        verbatim.push(&absolute);
        PathBuf::from(verbatim)
    } else {
        absolute
    };
    let path_w = recycle::wide(&full)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.to_string()))?;
    let mut found = WIN32_FIND_DATAW::default();
    // SAFETY: `path_w` is NUL-terminated UTF-16 and `found` is writable; both live for the call.
    let handle = unsafe { FindFirstFileW(path_w.as_ptr(), &mut found) };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` is the open search handle from the call above, closed only here.
    unsafe { FindClose(handle) };
    Ok(found.dwFileAttributes)
}

/// The current path of one of Windows' own folders, without a check that it exists.
fn shell_folder(id: u32) -> Result<PathBuf, String> {
    let id = i32::try_from(id | CSIDL_FLAG_DONT_VERIFY).map_err(|error| error.to_string())?;
    let kind = u32::try_from(SHGFP_TYPE_CURRENT).map_err(|error| error.to_string())?;
    // The call writes at most 260 units, the ending NUL included.
    let mut path = [0u16; MAX_PATH_UNITS];
    // SAFETY: the window and the token may be null; `path` is a writable buffer of the MAX_PATH
    // units the call requires and lives for the call.
    let result = unsafe {
        SHGetFolderPathW(
            std::ptr::null_mut(),
            id,
            std::ptr::null_mut(),
            kind,
            path.as_mut_ptr(),
        )
    };
    let units = path.split(|&unit| unit == 0).next().unwrap_or_default();
    if result != 0 || units.is_empty() {
        return Err(format!("Windows gave no path (code {result:#x})"));
    }
    Ok(PathBuf::from(OsString::from_wide(units)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;
    use std::process::Command;
    use std::time::Duration;

    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_HIDDEN, FILE_FLAG_OVERLAPPED, SetFileAttributesW,
    };

    type Answer = Result<(), DeleteRefusal>;

    /// A folder of one test's own under the system temporary folder. `summer` is the one the
    /// tests ask to delete.
    struct Tree(PathBuf);

    impl Tree {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "rawstride-folder-delete-{name}-{}-{:016x}",
                std::process::id(),
                crate::fileops::unique_number()
            ));
            fs::create_dir(&root).unwrap();
            let tree = Tree(root);
            fs::create_dir_all(tree.summer().join("sub").join("empty")).unwrap();
            tree.file("summer/a.JPG", b"image");
            tree.file("summer/a.xmp", b"side");
            tree.file("summer/sub/b.arw", b"raw image");
            tree
        }

        fn summer(&self) -> PathBuf {
            self.0.join("summer")
        }

        fn file(&self, path: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(path);
            fs::write(&path, bytes).unwrap();
            path
        }

        fn junction(&self, link: &str, target: &Path) -> PathBuf {
            let link = self.0.join(link);
            let made = Command::new("cmd")
                .args(["/D", "/C", "mklink", "/J"])
                .arg(&link)
                .arg(target)
                .output()
                .unwrap();
            assert!(made.status.success(), "{made:?}");
            link
        }

        /// Everything in the tree with each file's bytes; links are not entered.
        fn contents(&self) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
            let mut found = BTreeMap::new();
            let mut waiting = vec![self.0.canonicalize().unwrap()];
            while let Some(folder) = waiting.pop() {
                for entry in fs::read_dir(folder).unwrap() {
                    let entry = entry.unwrap();
                    let kind = entry.file_type().unwrap();
                    if kind.is_dir() {
                        waiting.push(entry.path());
                    }
                    let bytes = kind.is_file().then(|| fs::read(entry.path()).unwrap());
                    found.insert(entry.path(), bytes);
                }
            }
            found
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            // The resolved form also reaches the long paths.
            if let Ok(root) = self.0.canonicalize() {
                let _ = fs::remove_dir_all(root);
            }
        }
    }

    /// The disk as it is, with made-up places that protect nothing in the tree, and never a real
    /// call. Paths are recorded below the folder's own name.
    struct Fake {
        places: Vec<(Place, Result<PathBuf, String>)>,
        elsewhere: PathBuf,
        card: bool,
        capacity: Option<Result<u64, DeleteRefusal>>,
        /// The answer once `summer` itself has been opened without sharing, the last held check.
        capacity_after_checks: Option<Result<u64, DeleteRefusal>>,
        held_checks_done: Cell<bool>,
        /// The path the call would get, in place of the real one.
        normal: Option<PathBuf>,
        /// Attributes a listing would show for an item, `""` for the folder itself.
        attributes: Vec<(&'static str, u32)>,
        /// A name that cannot be listed or opened, and whether that holds only after the call.
        unreadable: Option<(OsString, bool)>,
        volume_changes: bool,
        on_call: Box<dyn Fn(&Path) -> Answer>,
        calls: RefCell<Vec<PathBuf>>,
        touched: RefCell<Vec<PathBuf>>,
        called: Cell<bool>,
    }

    impl Fake {
        fn new(tree: &Tree) -> Self {
            Fake {
                places: Vec::new(),
                elsewhere: tree.0.join("elsewhere"),
                card: false,
                capacity: None,
                capacity_after_checks: None,
                held_checks_done: Cell::new(false),
                normal: None,
                attributes: Vec::new(),
                unreadable: None,
                volume_changes: false,
                on_call: Box::new(|_| Ok(())),
                calls: RefCell::default(),
                touched: RefCell::default(),
                called: Cell::new(false),
            }
        }

        fn calling(tree: &Tree, on_call: impl Fn(&Path) -> Answer + 'static) -> Self {
            Fake {
                on_call: Box::new(on_call),
                ..Fake::new(tree)
            }
        }

        fn touch(&self, path: &Path) -> io::Result<()> {
            self.touched.borrow_mut().push(path.to_path_buf());
            match &self.unreadable {
                Some((name, after_call))
                    if path.file_name() == Some(name) && *after_call == self.called.get() =>
                {
                    Err(io::Error::from_raw_os_error(5))
                }
                _ => Ok(()),
            }
        }

        fn look(&self, folder: &Path) -> Result<Look, Refused> {
            let cancel = AtomicBool::new(false);
            look_with(self, folder, &extensions(), &self.elsewhere, &cancel).map(|(look, _)| look)
        }
    }

    impl Disk for Fake {
        fn volume(&self, folder: &Path) -> io::Result<(PathBuf, bool)> {
            let (root, _) = recycle::folder_volume(folder)?;
            Ok((root, self.card))
        }

        fn capacity(&self, folder: &Path) -> Result<u64, DeleteRefusal> {
            let late = self
                .capacity_after_checks
                .as_ref()
                .filter(|_| self.held_checks_done.get());
            match late.or(self.capacity.as_ref()) {
                Some(answer) => answer.clone(),
                None => Windows.capacity(folder),
            }
        }

        fn normal_form(&self, resolved: &Path) -> Result<PathBuf, DeleteRefusal> {
            match &self.normal {
                Some(path) => Ok(path.clone()),
                None => Windows.normal_form(resolved),
            }
        }

        fn place(&self, place: Place) -> Result<PathBuf, String> {
            self.places
                .iter()
                .find(|(own, _)| *own == place)
                .map_or_else(|| Ok(self.elsewhere.clone()), |(_, path)| path.clone())
        }

        fn attributes(&self, path: &Path, listed: u32) -> u32 {
            self.attributes
                .iter()
                .filter(|(own, _)| Path::new(own) == path)
                .fold(listed, |all, (_, more)| all | more)
        }

        fn list(&self, folder: &Path) -> io::Result<fs::ReadDir> {
            self.touch(folder)?;
            Windows.list(folder)
        }

        fn open(&self, path: &Path, kind: Kind, share: u32) -> io::Result<()> {
            self.touch(path)?;
            if share == 0 && path.ends_with("summer") {
                self.held_checks_done.set(true);
            }
            Windows.open(path, kind, share)
        }

        fn volume_name(&self, folder: &Path) -> Option<String> {
            if self.volume_changes && self.called.get() {
                return Some(r"\\?\Volume{another}\".to_owned());
            }
            Windows.volume_name(folder)
        }

        fn recycle(&self, folder: &Path) -> Answer {
            self.calls.borrow_mut().push(folder.to_path_buf());
            self.called.set(true);
            (self.on_call)(folder)
        }
    }

    fn extensions() -> Vec<String> {
        vec!["jpg".to_owned(), "arw".to_owned()]
    }

    fn failed() -> DeleteRefusal {
        DeleteRefusal::Failed("Windows said no".to_owned())
    }

    /// The look and the delete of `folder` both answer `expected`; the call was not reached and
    /// nothing in the tree changed.
    fn refused(tree: &Tree, fake: &Fake, folder: &Path, expected: &Refused) {
        let before = tree.contents();
        assert_eq!(fake.look(folder).as_ref(), Err(expected), "{folder:?}");
        // As if the question had been shown before the refusal's cause came up.
        let seen = Look {
            folder: folder.to_path_buf(),
            image_extensions: extensions(),
            data_folder: fake.elsewhere.clone(),
            ..Look::default()
        };
        assert_eq!(
            delete_with(fake, &seen).as_ref(),
            Err(expected),
            "{folder:?}"
        );
        assert_eq!(*fake.calls.borrow(), [] as [PathBuf; 0], "{folder:?}");
        assert_eq!(tree.contents(), before, "{folder:?}");
    }

    #[test]
    fn the_look_counts_everything_and_never_enters_a_link() {
        let tree = Tree::new("count");
        let hidden = tree.file("summer/hidden.txt", b"12345678");
        let hidden_w = recycle::wide(&hidden).unwrap();
        // SAFETY: `hidden_w` is NUL-terminated UTF-16 that lives for the call.
        assert_ne!(
            unsafe { SetFileAttributesW(hidden_w.as_ptr(), FILE_ATTRIBUTE_HIDDEN) },
            0
        );
        let outside = tree.0.join("outside");
        fs::create_dir(&outside).unwrap();
        tree.file("outside/large.jpg", &[0; 5000]);
        tree.junction(r"summer\link", &outside);
        let before = tree.contents();

        let fake = Fake::new(&tree);
        let look = fake.look(&tree.summer()).unwrap();
        assert_eq!(
            (look.images, look.other_files, look.subfolders, look.links),
            (2, 2, 2, 1)
        );
        assert_eq!(look.bytes, 5 + 4 + 9 + 8);
        assert_eq!(look.names, ["a.xmp", "hidden.txt"]);
        let items: Vec<_> = look
            .items
            .iter()
            .map(|item| (item.path.to_str().unwrap(), item.kind, item.bytes))
            .collect();
        assert_eq!(
            items,
            [
                ("a.JPG", Kind::File, 5),
                ("a.xmp", Kind::File, 4),
                ("hidden.txt", Kind::File, 8),
                ("link", Kind::Link, 0),
                ("sub", Kind::Folder, 0),
                (r"sub\b.arw", Kind::File, 9),
                (r"sub\empty", Kind::Folder, 0),
            ]
        );
        for item in &look.items {
            assert_eq!(item.written.is_some(), item.kind == Kind::File, "{item:?}");
        }
        assert!(
            !fake
                .touched
                .borrow()
                .iter()
                .any(|path| path.ends_with("link") || path.ends_with("large.jpg"))
        );
        assert_eq!(tree.contents(), before);
    }

    #[test]
    fn at_most_five_other_files_are_named_and_all_are_counted() {
        let tree = Tree::new("names");
        for name in ["1.txt", "2.txt", "3.txt", "4.txt", "5.txt", "6.txt"] {
            tree.file(&format!("summer/{name}"), b"");
        }
        let look = Fake::new(&tree).look(&tree.summer()).unwrap();
        assert_eq!(look.names, ["1.txt", "2.txt", "3.txt", "4.txt", "5.txt"]);
        assert_eq!(look.other_files, 7);
    }

    #[test]
    fn a_cancelled_look_stops_before_it_opens_a_file() {
        let tree = Tree::new("cancel");
        let fake = Fake::new(&tree);
        let result = look_with(
            &fake,
            &tree.summer(),
            &extensions(),
            &fake.elsewhere,
            &AtomicBool::new(true),
        );
        assert_eq!(
            result.map(|(look, _)| look),
            Err(Refused::new(Reason::Cancelled))
        );
        assert_eq!(fake.touched.borrow().len(), 1);
    }

    #[test]
    fn a_path_windows_could_read_as_another_one_is_refused_as_sent() {
        let tree = Tree::new("path");
        let summer = tree.summer().display().to_string();
        for path in [
            "summer".to_owned(),
            format!(r"{summer}\..\summer"),
            format!(r"{summer}\.\sub"),
            format!("{summer}."),
            format!("{summer} "),
            format!(r"{summer} \sub"),
            format!(r"{summer}.\sub"),
            format!(r"{}\summe?", tree.0.display()),
            format!(r"{}\*", tree.0.display()),
            format!("{summer}::$INDEX_ALLOCATION"),
            format!(r"\\?\{summer}"),
            format!(r"\\.\{summer}"),
        ] {
            refused(
                &tree,
                &Fake::new(&tree),
                Path::new(&path),
                &Refused::new(Reason::InvalidPath),
            );
        }
        // A separator at the end is the same folder.
        let fake = Fake::new(&tree);
        assert!(fake.look(Path::new(&format!(r"{summer}\"))).is_ok());
    }

    /// The path as sent is plain, and only the path the call would get can name another folder.
    #[test]
    fn a_path_that_resolves_to_one_windows_reads_as_another_is_refused() {
        let expected = Refused::new(Reason::InvalidPath);
        let tree = Tree::new("resolved-path");
        let summer = tree.summer().display().to_string();
        // Without `\\?\` Windows reads this as `summer`.
        let dotted = PathBuf::from(format!("{summer}."));
        assert_eq!(
            dotted.canonicalize().unwrap(),
            tree.summer().canonicalize().unwrap()
        );
        for normal in [
            dotted,
            PathBuf::from(format!("{summer} ")),
            PathBuf::from(format!(r"{summer}.\sub")),
            PathBuf::from(format!(r"{summer} \sub")),
        ] {
            let fake = Fake {
                normal: Some(normal),
                ..Fake::new(&tree)
            };
            refused(&tree, &fake, &tree.summer(), &expected);
        }

        // The same with nothing made up: a link to a folder whose name ends in a space. `mklink`
        // keeps the space when a separator follows it.
        let odd = tree.0.canonicalize().unwrap().join("holiday ");
        fs::create_dir_all(odd.join("sub")).unwrap();
        fs::write(odd.join("sub").join("a.jpg"), b"image").unwrap();
        let link = tree.junction("link", &tree.0.join(r"holiday \"));
        let sent = link.join("sub");
        assert_eq!(sent.canonicalize().unwrap(), odd.join("sub"));
        refused(&tree, &Fake::new(&tree), &sent, &expected);
    }

    #[test]
    fn a_link_a_root_a_card_a_file_and_a_missing_folder_are_refused() {
        let tree = Tree::new("source");
        let link = tree.junction("link", &tree.summer());
        let root = tree.0.ancestors().last().unwrap().to_path_buf();
        for (folder, reason) in [
            (link, Refusal::Link),
            (root, Refusal::Root),
            (tree.summer().join("a.JPG"), Refusal::NotFolder),
            (tree.0.join("absent"), Refusal::Missing),
        ] {
            let expected = Refused::new(Reason::Folder(reason));
            refused(&tree, &Fake::new(&tree), &folder, &expected);
        }
        let card = Fake {
            card: true,
            ..Fake::new(&tree)
        };
        refused(
            &tree,
            &card,
            &tree.summer(),
            &Refused::new(Reason::Folder(Refusal::SourceCard)),
        );
    }

    /// A drive letter that stands for a folder, taken away when dropped.
    struct Subst(String);

    impl Subst {
        /// `subst` fails for a letter in use, so a drive that exists is never touched.
        fn new(folder: &Path) -> Self {
            ('D'..='Z')
                .rev()
                .map(|letter| format!("{letter}:"))
                .find(|drive| {
                    Command::new("subst")
                        .arg(drive)
                        .arg(folder)
                        .output()
                        .unwrap()
                        .status
                        .success()
                })
                .map(Subst)
                .expect("a free drive letter")
        }
    }

    impl Drop for Subst {
        fn drop(&mut self) {
            let _ = Command::new("subst").arg(&self.0).arg("/D").output();
        }
    }

    #[test]
    fn the_root_of_a_drive_that_stands_for_a_folder_is_refused_before_it_is_opened() {
        let tree = Tree::new("subst");
        let drive = Subst::new(&tree.summer());
        let root = PathBuf::from(format!(r"{}\", drive.0));
        // It is the folder, and nothing about the resolved path says that it was a root.
        assert_eq!(
            root.canonicalize().unwrap(),
            tree.summer().canonicalize().unwrap()
        );
        let fake = Fake::new(&tree);
        let expected = Refused::new(Reason::Folder(Refusal::Root));
        refused(&tree, &fake, &root, &expected);
        assert!(fake.touched.borrow().is_empty());
        // A folder on the drive is an ordinary one.
        assert!(fake.look(&root.join("sub")).is_ok());

        let letter = root.clone();
        drop(drive);
        assert!(!letter.exists(), "{letter:?} was left behind");
    }

    #[test]
    fn a_drive_that_cannot_recycle_the_folder_is_refused() {
        let tree = Tree::new("drive");
        let total = 5 + 4 + 9;
        for reason in [
            DeleteRefusal::NoRecycleBin,
            DeleteRefusal::RecycleBinOff,
            DeleteRefusal::RecycleBinUnknown("no key".to_owned()),
            DeleteRefusal::TooLarge {
                bytes: total,
                capacity: total - 1,
            },
        ] {
            let capacity = match &reason {
                DeleteRefusal::TooLarge { capacity, .. } => Ok(*capacity),
                other => Err(other.clone()),
            };
            let fake = Fake {
                capacity: Some(capacity),
                ..Fake::new(&tree)
            };
            let expected = Refused::new(Reason::RecycleBin(reason));
            refused(&tree, &fake, &tree.summer(), &expected);
        }
        let exact = Fake {
            capacity: Some(Ok(total)),
            ..Fake::new(&tree)
        };
        assert!(exact.look(&tree.summer()).is_ok());
    }

    #[test]
    fn a_recycle_bin_changed_after_the_look_refuses_right_before_the_call() {
        let tree = Tree::new("bin-changed");
        let total = 5 + 4 + 9;
        let before = tree.contents();
        let small = DeleteRefusal::TooLarge {
            bytes: total,
            capacity: total - 1,
        };
        for (later, reason) in [
            (
                Err(DeleteRefusal::RecycleBinOff),
                Some(DeleteRefusal::RecycleBinOff),
            ),
            (Ok(total - 1), Some(small)),
            (Ok(total), None),
        ] {
            let fake = Fake {
                capacity: Some(Ok(total)),
                capacity_after_checks: Some(later),
                ..Fake::new(&tree)
            };
            let seen = fake.look(&tree.summer()).unwrap();
            let result = delete_with(&fake, &seen);
            match reason {
                Some(reason) => {
                    assert_eq!(result, Err(Refused::new(Reason::RecycleBin(reason))));
                    assert!(fake.calls.borrow().is_empty());
                }
                None => {
                    assert!(result.is_ok(), "{result:?}");
                    assert_eq!(fake.calls.borrow().len(), 1);
                }
            }
            assert_eq!(tree.contents(), before);
        }
    }

    #[test]
    fn a_folder_that_is_or_lies_in_a_recycle_bin_is_refused() {
        let tree = Tree::new("bin");
        let bin = tree.0.join("$RECYCLE.BIN");
        let inside = bin.join("user").join("$R1");
        fs::create_dir_all(&inside).unwrap();
        for folder in [bin, inside] {
            let expected = Refused::new(Reason::InRecycleBin);
            refused(&tree, &Fake::new(&tree), &folder, &expected);
        }
    }

    #[test]
    fn a_full_path_of_260_units_is_refused_and_259_is_not() {
        let tree = Tree::new("long");
        let resolved = tree.summer().canonicalize().unwrap();
        let units = |path: &Path| recycle::units(&recycle::normal_form(path).unwrap());
        // A folder of 200 units, then a file name that fills up to the limit.
        let deep = resolved.join("d".repeat(200 - units(&resolved) - 1));
        fs::create_dir(&deep).unwrap();
        let shown = |path: &Path| tree.summer().join(path.strip_prefix(&resolved).unwrap());
        let fits = deep.join("f".repeat(259 - 200 - 1));
        fs::write(&fits, b"fits").unwrap();
        assert_eq!(units(&fits), 259);
        assert!(Fake::new(&tree).look(&tree.summer()).is_ok());

        let file = deep.join("g".repeat(260 - 200 - 1));
        fs::write(&file, b"long").unwrap();
        let expected = Refused::at(shown(&file), Reason::PathTooLong);
        refused(&tree, &Fake::new(&tree), &tree.summer(), &expected);

        // The folder itself.
        fs::remove_file(&file).unwrap();
        fs::create_dir(&file).unwrap();
        let expected = Refused::at(shown(&file), Reason::PathTooLong);
        refused(&tree, &Fake::new(&tree), &shown(&file), &expected);
    }

    #[test]
    fn an_item_that_cannot_be_read_is_a_refusal_and_not_a_lower_count() {
        let tree = Tree::new("unreadable");
        let text = io::Error::from_raw_os_error(5).to_string();
        for (name, item) in [
            ("summer", tree.summer()),
            ("sub", tree.summer().join("sub")),
            ("b.arw", tree.summer().join("sub").join("b.arw")),
        ] {
            let fake = Fake {
                unreadable: Some((name.into(), false)),
                ..Fake::new(&tree)
            };
            let expected = Refused::at(item, Reason::Unreadable(text.clone()));
            refused(&tree, &fake, &tree.summer(), &expected);
        }
    }

    #[test]
    fn an_item_only_in_the_cloud_is_refused_before_it_is_opened() {
        let tree = Tree::new("cloud");
        for attribute in [
            FILE_ATTRIBUTE_OFFLINE,
            FILE_ATTRIBUTE_RECALL_ON_OPEN,
            FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
        ] {
            for name in ["", "a.xmp", "sub", r"sub\b.arw"] {
                let fake = Fake {
                    attributes: vec![(name, attribute)],
                    ..Fake::new(&tree)
                };
                let item = below(&tree.summer(), Path::new(name));
                let expected = Refused::at(item.clone(), Reason::OnlyInCloud);
                refused(&tree, &fake, &tree.summer(), &expected);
                let resolved = item.canonicalize().unwrap();
                assert!(!fake.touched.borrow().contains(&resolved), "{name}");
            }
            // The folder's own checks open it, unseen by the fake. The card they find would be the
            // answer if they came first.
            let fake = Fake {
                attributes: vec![("", attribute)],
                card: true,
                ..Fake::new(&tree)
            };
            let expected = Refused::at(tree.summer(), Reason::OnlyInCloud);
            refused(&tree, &fake, &tree.summer(), &expected);
        }
    }

    #[test]
    fn a_folder_that_is_holds_or_lies_in_a_protected_place_is_refused() {
        let tree = Tree::new("places");
        let summer = tree.summer();
        let other_case = tree.0.join("SUMMER");
        let holds = summer.join("sub").join("not there now");
        for place in Place::ALL {
            let fake = |path: &Path| {
                let mut fake = Fake::new(&tree);
                if place == Place::Data {
                    fake.elsewhere = path.to_path_buf();
                    // The other places stay out of the way.
                    fake.places = Place::ALL
                        .map(|other| (other, Ok(tree.0.join("elsewhere"))))
                        .to_vec();
                } else {
                    fake.places = vec![(place, Ok(path.to_path_buf()))];
                }
                fake
            };
            let expected = Refused::new(Reason::Protected(place));
            for path in [&summer, &other_case, &holds] {
                refused(&tree, &fake(path), &summer, &expected);
            }
            let inside = summer.join("sub");
            if place.protects_inside() {
                refused(&tree, &fake(&summer), &inside, &expected);
            } else {
                assert!(fake(&summer).look(&inside).is_ok(), "{place:?}");
            }
        }
        assert_eq!(
            Place::ALL.map(Place::protects_inside),
            [true, true, true, true, true, false, false, false, false]
        );
    }

    #[test]
    fn a_longer_name_beside_a_protected_place_is_not_in_it() {
        let tree = Tree::new("beside");
        let pictures = tree.0.join("Pictures");
        let beside = tree.0.join("Pictures 2");
        for folder in [&pictures, &beside] {
            fs::create_dir(folder).unwrap();
        }
        for place in [Place::Windows, Place::Pictures] {
            for (own, folder) in [(&pictures, &beside), (&beside, &pictures)] {
                let fake = Fake {
                    places: vec![(place, Ok(own.clone()))],
                    ..Fake::new(&tree)
                };
                assert!(fake.look(folder).is_ok(), "{folder:?} beside {own:?}");
            }
        }
    }

    #[test]
    fn a_place_and_a_folder_are_the_same_through_a_link() {
        let tree = Tree::new("through-link");
        let summer = tree.summer();
        let link = tree.junction("link", &summer);
        let expected = Refused::new(Reason::Protected(Place::Pictures));
        let fake = |path: PathBuf| Fake {
            places: vec![(Place::Pictures, Ok(path))],
            ..Fake::new(&tree)
        };
        // The place's resolved form is the folder.
        refused(&tree, &fake(link.clone()), &summer, &expected);
        // The folder's resolved form is the place.
        let sub = summer.join("sub");
        refused(&tree, &fake(sub.clone()), &link.join("sub"), &expected);
        // Only the path as sent holds the place, which does not exist now.
        let gone = link.join("sub").join("gone");
        refused(&tree, &fake(gone), &link.join("sub"), &expected);
    }

    #[test]
    fn a_place_that_cannot_be_found_out_refuses_the_delete() {
        let tree = Tree::new("unknown-place");
        let unresolvable = tree.0.join("a<b");
        let error = unresolvable.canonicalize().unwrap_err();
        for (path, text) in [
            (Err("no answer".to_owned()), "no answer".to_owned()),
            (Ok(unresolvable), error.to_string()),
            (
                Ok(PathBuf::from("Pictures")),
                "not a full path: Pictures".to_owned(),
            ),
        ] {
            let fake = Fake {
                places: vec![(Place::Pictures, path)],
                ..Fake::new(&tree)
            };
            let expected = Refused::new(Reason::PlaceUnknown(Place::Pictures, text));
            refused(&tree, &fake, &tree.summer(), &expected);
        }
    }

    #[test]
    fn windows_gives_every_place() {
        for place in Place::ALL {
            if place == Place::Data {
                continue;
            }
            let path = place.ask();
            assert!(
                path.as_ref().is_ok_and(|path| path.is_absolute()),
                "{place:?}: {path:?}"
            );
        }
        assert!(Place::Windows.ask().unwrap().join("System32").is_dir());
        // With the real answers a folder in the temporary folder passes, and Windows does not.
        let tree = Tree::new("real-places");
        let cancel = AtomicBool::new(false);
        let data = tree.0.join("data");
        assert!(look(&tree.summer(), &extensions(), &data, &cancel).is_ok());
        assert_eq!(
            look(
                &Place::Windows.ask().unwrap().join("System32"),
                &extensions(),
                &data,
                &cancel
            ),
            Err(Refused::new(Reason::Protected(Place::Windows)))
        );
    }

    #[test]
    fn contents_that_changed_after_the_look_delete_nothing_and_are_answered() {
        type Change = fn(&Tree);
        let changes: [(&str, Change); 5] = [
            ("added", |tree| {
                tree.file("summer/sub/new.txt", b"new");
            }),
            ("removed", |tree| {
                fs::remove_file(tree.summer().join("a.xmp")).unwrap();
            }),
            ("resized", |tree| {
                let path = tree.summer().join("a.xmp");
                let time = path.metadata().unwrap().modified().unwrap();
                fs::write(&path, b"longer").unwrap();
                set_time(&path, time);
            }),
            ("written", |tree| {
                let path = tree.summer().join("a.xmp");
                let time = path.metadata().unwrap().modified().unwrap();
                set_time(&path, time + Duration::from_secs(1));
            }),
            ("another kind", |tree| {
                let path = tree.summer().join("sub").join("empty");
                fs::remove_dir(&path).unwrap();
                fs::write(path, b"").unwrap();
            }),
        ];
        for (name, change) in changes {
            let tree = Tree::new("differs");
            let fake = Fake::new(&tree);
            let seen = fake.look(&tree.summer()).unwrap();
            change(&tree);
            let after = tree.contents();
            let now = fake.look(&tree.summer()).unwrap();
            assert_ne!(now, seen, "{name}");
            assert_eq!(
                delete_with(&fake, &seen),
                Ok(Outcome::Differs(Box::new(now))),
                "{name}"
            );
            assert!(fake.calls.borrow().is_empty(), "{name}");
            assert_eq!(tree.contents(), after, "{name}");
        }
    }

    fn set_time(path: &Path, time: SystemTime) {
        let file = fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_modified(time).unwrap();
    }

    #[test]
    fn a_new_write_time_on_a_subfolder_alone_is_not_a_difference() {
        let tree = Tree::new("folder-time");
        let fake = Fake::calling(&tree, |_| Err(failed()));
        let seen = fake.look(&tree.summer()).unwrap();
        let sub = tree.summer().join("sub");
        let time = || sub.metadata().unwrap().modified().unwrap();
        let before = time();
        let folder = fs::OpenOptions::new()
            .write(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(&sub)
            .unwrap();
        folder
            .set_modified(before + Duration::from_secs(60))
            .unwrap();
        drop(folder);
        assert_ne!(time(), before);
        assert!(matches!(
            delete_with(&fake, &seen),
            Ok(Outcome::StillThere { .. })
        ));
        assert_eq!(fake.calls.borrow().len(), 1);
    }

    #[test]
    fn a_held_item_does_not_stop_the_look_but_refuses_the_delete() {
        let tree = Tree::new("held");
        let read_write = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let folder = |path: &Path| {
            // As a watch holds it.
            fs::OpenOptions::new()
                .access_mode(FILE_LIST_DIRECTORY)
                .share_mode(read_write | FILE_SHARE_DELETE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED)
                .open(path)
                .unwrap()
        };
        let file = |path: &Path, share| {
            fs::OpenOptions::new()
                .read(true)
                .share_mode(share)
                .open(path)
                .unwrap()
        };
        let leaf = tree.summer().join("sub").join("b.arw");
        let sub = tree.summer().join("sub");
        let before = tree.contents();
        type Hold<'a> = Box<dyn Fn() -> fs::File + 'a>;
        let holds: [(&Path, Hold<'_>); 4] = [
            (&leaf, Box::new(|| file(&leaf, read_write))),
            (&leaf, Box::new(|| file(&leaf, 0))),
            (&sub, Box::new(|| folder(&sub))),
            (&tree.summer(), Box::new(|| folder(&tree.summer()))),
        ];
        for (item, hold) in holds {
            let fake = Fake::new(&tree);
            let held = hold();
            let seen = fake.look(&tree.summer()).unwrap();
            let result = delete_with(&fake, &seen);
            drop(held);
            assert_eq!(
                result,
                Err(Refused::at(item.to_path_buf(), Reason::OpenElsewhere))
            );
            assert!(fake.calls.borrow().is_empty());
            assert_eq!(tree.contents(), before);
        }
    }

    #[test]
    fn a_folder_gone_from_its_parent_is_gone_whatever_windows_answered() {
        for answer in [Ok(()), Err(failed())] {
            let tree = Tree::new("gone");
            let bin = tree.0.join("moved away");
            let given = answer.clone();
            let fake = Fake::calling(&tree, move |folder| {
                fs::rename(folder, &bin).unwrap();
                given.clone()
            });
            // Sent through a link and in another case: the call gets the one resolved path.
            let link = tree.junction("link", &tree.0);
            let sent = link.join("SUMMER");
            let resolved = recycle::normal_form(&tree.summer().canonicalize().unwrap()).unwrap();
            let seen = fake.look(&sent).unwrap();
            assert_eq!(seen.folder, sent);
            assert_eq!(delete_with(&fake, &seen), Ok(Outcome::Gone), "{answer:?}");
            assert_eq!(*fake.calls.borrow(), [resolved]);
        }
    }

    #[test]
    fn a_folder_still_there_is_whole_or_names_what_is_missing_and_left() {
        let tree = Tree::new("whole");
        let summer = tree.summer();
        let all = ["a.JPG", "a.xmp", "sub", r"sub\b.arw", r"sub\empty"].map(|p| summer.join(p));
        for answer in [Ok(()), Err(failed())] {
            let given = answer.clone();
            let fake = Fake::calling(&tree, move |_| given.clone());
            let seen = fake.look(&summer).unwrap();
            let Ok(Outcome::StillThere {
                reason,
                missing,
                left,
            }) = delete_with(&fake, &seen)
            else {
                panic!("the folder is still there");
            };
            match answer {
                Err(own) => assert_eq!(reason, own),
                Ok(()) => assert!(reason.to_string().contains("still there"), "{reason}"),
            }
            assert_eq!(missing, [] as [PathBuf; 0]);
            assert_eq!(left, all);
        }

        let fake = Fake::calling(&tree, |folder| {
            fs::remove_file(folder.join("a.JPG")).unwrap();
            fs::remove_dir(folder.join("sub").join("empty")).unwrap();
            Err(failed())
        });
        let seen = fake.look(&summer).unwrap();
        let [jpg, xmp, sub, raw, empty] = all;
        assert_eq!(
            delete_with(&fake, &seen),
            Ok(Outcome::StillThere {
                reason: failed(),
                missing: vec![jpg, empty],
                left: vec![xmp, sub, raw],
            })
        );
    }

    #[test]
    fn what_cannot_be_seen_after_the_call_is_unknown_and_never_gone() {
        let unknown = Ok(Outcome::Unknown {
            reason: Some(failed()),
        });
        let gone = |folder: &Path| {
            fs::rename(folder, folder.with_file_name("moved away")).unwrap();
            Err(failed())
        };

        // The parent cannot be read.
        let tree = Tree::new("unknown-parent");
        let fake = Fake {
            unreadable: tree.0.file_name().map(|name| (name.to_owned(), true)),
            ..Fake::calling(&tree, gone)
        };
        let seen = fake.look(&tree.summer()).unwrap();
        assert_eq!(delete_with(&fake, &seen), unknown);

        // The drive letter now belongs to another volume, without the folder and with it.
        for on_call in [gone as fn(&Path) -> Answer, |_| Err(failed())] {
            let tree = Tree::new("unknown-volume");
            let fake = Fake {
                volume_changes: true,
                ..Fake::calling(&tree, on_call)
            };
            let seen = fake.look(&tree.summer()).unwrap();
            assert_eq!(delete_with(&fake, &seen), unknown);
        }

        // The folder is there but cannot be read in full.
        let tree = Tree::new("unknown-inside");
        let fake = Fake {
            unreadable: Some(("sub".into(), true)),
            ..Fake::calling(&tree, |_| Err(failed()))
        };
        let seen = fake.look(&tree.summer()).unwrap();
        assert_eq!(delete_with(&fake, &seen), unknown);

        // Something else has its name.
        let tree = Tree::new("unknown-name");
        let fake = Fake::calling(&tree, move |folder| {
            let answer = gone(folder);
            fs::write(folder, b"a file").unwrap();
            answer
        });
        let seen = fake.look(&tree.summer()).unwrap();
        assert_eq!(delete_with(&fake, &seen), unknown);
    }
}
