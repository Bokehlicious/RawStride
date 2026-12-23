use crate::{
    EditorProfile, ExportPicture, ExternalProgram, NamePattern, ProfileTexts, StoredName,
    catalog_scan::time_ns,
};
use rawstride_catalog::{EditorLink, HitLink};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A file name and time from disk (ADR 0029 §2.3.1, T413).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundName {
    /// The spelling on disk (ADR 0029 §2.3.1, T413).
    pub name: String,
    /// The modification time, when available (ADR 0029 §2.3.1, T413).
    pub modified: Option<SystemTime>,
}

/// A folder's file names, indexed without regard to case (ADR 0029 §2.3.1, T413).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderNames {
    entries: HashMap<String, FoundName>,
}

impl FolderNames {
    /// Index names, keeping the first entry for each key (ADR 0029 §2.3.1, T413).
    pub fn from_entries(entries: impl IntoIterator<Item = FoundName>) -> Self {
        let mut names = Self::default();
        for entry in entries {
            names
                .entries
                .entry(entry.name.to_lowercase())
                .or_insert(entry);
        }
        names
    }

    /// Look up a name without regard to case (ADR 0029 §2.3.1, T413).
    pub fn find(&self, name: &str) -> Option<&FoundName> {
        self.entries.get(&name.to_lowercase())
    }

    /// Count the indexed names (ADR 0029 §2.3.1, T413).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check whether any names were indexed (ADR 0029 §2.3.1, T413).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Names in the image folder and the profiles' subfolders (ADR 0029 §2.3.1, T413).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorFiles {
    folder: FolderNames,
    subfolders: HashMap<String, FolderNames>,
}

impl EditorFiles {
    /// Start with the image folder's names (ADR 0029 §2.3.1, T413).
    pub fn in_folder(names: FolderNames) -> Self {
        Self {
            folder: names,
            subfolders: HashMap::new(),
        }
    }

    /// Add or replace the names of a subfolder (ADR 0029 §2.3.1, T413).
    pub fn with_subfolder(mut self, folders: &[String], names: FolderNames) -> Self {
        self.subfolders.insert(subfolder_key(folders), names);
        self
    }
}

fn subfolder_key(folders: &[String]) -> String {
    folders
        .iter()
        .map(|name| name.to_lowercase())
        .collect::<Vec<_>>()
        .join("\\")
}

/// Read regular files with Unicode names in one folder (ADR 0029 §2.3.1, T413).
pub fn read_folder_names(folder: &Path) -> io::Result<FolderNames> {
    let entries = std::fs::read_dir(folder)?.filter_map(|entry| {
        let entry = entry.ok()?;
        let meta = entry.metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        Some(FoundName {
            name: entry.file_name().into_string().ok()?,
            modified: meta.modified().ok(),
        })
    });
    Ok(FolderNames::from_entries(entries))
}

fn active_profile(program: &ExternalProgram) -> Option<&EditorProfile> {
    program.profile.is_active().then_some(&program.profile)
}

pub(crate) fn active_program_names(programs: &[ExternalProgram]) -> HashSet<&str> {
    programs
        .iter()
        .filter(|program| active_profile(program).is_some())
        .map(|program| program.name.as_str())
        .collect()
}

pub fn profiles_active(programs: &[ExternalProgram]) -> bool {
    programs
        .iter()
        .any(|program| active_profile(program).is_some())
}

/// Positions include programs without a profile. Moving, adding or removing one before an
/// active profile requires Update Catalog and rewrites the affected links at the next check.
/// This is acceptable because the list has at most five programs and rarely changes.
pub fn profile_signature(programs: &[ExternalProgram]) -> String {
    programs
        .iter()
        .enumerate()
        .filter_map(|(index, program)| {
            let texts = ProfileTexts::from_profile(active_profile(program)?);
            Some(format!(
                "{index}\t{}\t{}\t{}",
                program.name, texts.edit_file, texts.export
            ))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether any connected catalog folder was last checked with different editor profiles.
pub fn links_need_update(
    stored: &[(String, String, Option<String>)],
    programs: &[ExternalProgram],
) -> bool {
    let signature = profile_signature(programs);
    stored.iter().any(|(_, _, profiles)| {
        profiles
            .as_ref()
            .is_some_and(|profiles| profiles != &signature)
    })
}

/// Distinct nonempty subfolder paths used by active profiles, in rule order.
pub(crate) fn pattern_subfolders(programs: &[ExternalProgram]) -> impl Iterator<Item = &[String]> {
    let mut seen = HashSet::new();
    programs
        .iter()
        .filter_map(active_profile)
        .flat_map(|profile| [&profile.edit_file, &profile.export])
        .flatten()
        .map(|pattern| pattern.folders.as_slice())
        .filter(move |folders| !folders.is_empty() && seen.insert(subfolder_key(folders)))
}

fn log_read_error(folder: &Path, error: &io::Error) {
    eprintln!(
        "rawstride: the names of {} could not be read for the editor profiles: {error}",
        folder.display()
    );
}

/// Read the folders needed by active editor profiles (ADR 0029 §2.3.1, T413).
pub fn read_editor_files(folder: &Path, programs: &[ExternalProgram]) -> EditorFiles {
    let mut profiles = programs.iter().filter_map(active_profile).peekable();
    if profiles.peek().is_none() {
        return EditorFiles::default();
    }

    let names = read_folder_names(folder).unwrap_or_else(|error| {
        log_read_error(folder, &error);
        FolderNames::default()
    });
    let mut files = EditorFiles::in_folder(names);
    let mut seen = HashSet::new();
    for pattern in profiles
        .flat_map(|profile| [&profile.edit_file, &profile.export])
        .flatten()
    {
        if pattern.folders.is_empty() || !seen.insert(subfolder_key(&pattern.folders)) {
            continue;
        }
        let path = folder.join(pattern.folders.iter().collect::<PathBuf>());
        match read_folder_names(&path) {
            Ok(names) => files = files.with_subfolder(&pattern.folders, names),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => log_read_error(&path, &error),
        }
    }
    files
}

/// A matching file and its modification time (ADR 0029 §2.3.1, T413).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundFile {
    /// Pattern subfolders followed by the name on disk (ADR 0029 §2.3.1, T413).
    pub relative: PathBuf,
    /// The modification time, when available (ADR 0029 §2.3.1, T413).
    pub modified: Option<SystemTime>,
}

/// Files found for one active profile (ADR 0029 §2.3.1, T413).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileMatch {
    /// The configured program name (ADR 0029 §2.3.1, T413).
    pub program: String,
    /// The matching edit file, if found (ADR 0029 §2.3.1, T413).
    pub edit_file: Option<FoundFile>,
    /// The matching export, if found (ADR 0029 §2.3.1, T413).
    pub export: Option<FoundFile>,
}

impl ProfileMatch {
    /// Check the export's age against this profile's edit file (ADR 0029 §2.3.1, T413).
    pub fn export_older(&self) -> bool {
        export_older(
            self.edit_file.as_ref().and_then(|file| file.modified),
            self.export.as_ref().and_then(|file| file.modified),
        )
    }
}

/// The tolerated age difference (ADR 0029 §2.3.1, T413).
pub const EXPORT_AGE_MARGIN: Duration = Duration::from_secs(60);

/// Check whether the edit time exceeds the export time by the margin (ADR 0029 §2.3.1, T413).
pub fn export_older(edit: Option<SystemTime>, export: Option<SystemTime>) -> bool {
    match (edit, export) {
        (Some(edit), Some(export)) => edit
            .duration_since(export)
            .is_ok_and(|age| age > EXPORT_AGE_MARGIN),
        _ => false,
    }
}

fn find_file(image_name: &str, pattern: &NamePattern, files: &EditorFiles) -> Option<FoundFile> {
    let filled = pattern.fill(image_name);
    let name = filled.file_name()?.to_str()?;
    let names = if pattern.folders.is_empty() {
        if name.to_lowercase() == image_name.to_lowercase() {
            return None;
        }
        &files.folder
    } else {
        files.subfolders.get(&subfolder_key(&pattern.folders))?
    };
    let found = names.find(name)?;
    let mut relative = pattern.folders.iter().collect::<PathBuf>();
    relative.push(&found.name);
    Some(FoundFile {
        relative,
        modified: found.modified,
    })
}

/// Find the image's edit files and exports in program order (ADR 0029 §2.3.1, T413).
pub fn image_matches(
    image_name: &str,
    programs: &[ExternalProgram],
    files: &EditorFiles,
) -> Vec<ProfileMatch> {
    positioned_matches(image_name, programs, files)
        .map(|(_, matched)| matched)
        .collect()
}

fn positioned_matches<'a>(
    image_name: &'a str,
    programs: &'a [ExternalProgram],
    files: &'a EditorFiles,
) -> impl Iterator<Item = (usize, ProfileMatch)> + 'a {
    programs
        .iter()
        .enumerate()
        .filter_map(move |(position, program)| {
            let profile = active_profile(program)?;
            let edit_file = profile
                .edit_file
                .as_ref()
                .and_then(|pattern| find_file(image_name, pattern, files));
            let export = profile
                .export
                .as_ref()
                .and_then(|pattern| find_file(image_name, pattern, files));
            if edit_file.is_none() && export.is_none() {
                return None;
            }
            Some((
                position,
                ProfileMatch {
                    program: program.name.clone(),
                    edit_file,
                    export,
                },
            ))
        })
}

/// Find the same files as the folder tab, with catalog paths and timestamps.
pub fn image_links(
    image_name: &str,
    programs: &[ExternalProgram],
    files: &EditorFiles,
) -> Vec<EditorLink> {
    fn link_file(found: Option<FoundFile>) -> (Option<String>, Option<i64>) {
        found.map_or((None, None), |found| {
            let path = found
                .relative
                .iter()
                .map(|part| part.to_str())
                .collect::<Option<Vec<_>>>()
                .map(|parts| parts.join("\\"));
            (path, found.modified.map(time_ns))
        })
    }

    positioned_matches(image_name, programs, files)
        .filter_map(|(position, matched)| {
            let position = u16::try_from(position).ok()?;
            let (edit_file, edit_mtime_ns) = link_file(matched.edit_file);
            let (export_file, export_mtime_ns) = link_file(matched.export);
            Some(EditorLink {
                position,
                program: matched.program,
                edit_file,
                edit_mtime_ns,
                export_file,
                export_mtime_ns,
            })
        })
        .collect()
}

pub(crate) fn time_from_ns(ns: i64) -> Option<SystemTime> {
    let duration = Duration::from_nanos(ns.unsigned_abs());
    if ns < 0 {
        UNIX_EPOCH.checked_sub(duration)
    } else {
        UNIX_EPOCH.checked_add(duration)
    }
}

/// Rebuild the stored matches for active profiles in catalog position order.
pub fn catalog_matches(
    image_name: &str,
    links: &[HitLink],
    programs: &[ExternalProgram],
) -> Vec<ProfileMatch> {
    fn found_file(path: &str, modified_ns: Option<i64>) -> FoundFile {
        FoundFile {
            relative: path.split('\\').collect(),
            modified: modified_ns.and_then(time_from_ns),
        }
    }

    let active = active_program_names(programs);
    let mut links: Vec<_> = links
        .iter()
        .filter(|hit| active.contains(hit.link.program.as_str()))
        .collect();
    links.sort_by_key(|hit| hit.link.position);
    links
        .into_iter()
        .filter_map(|hit| {
            let link = &hit.link;
            let edit_file = link
                .edit_file
                .as_deref()
                .map(|path| found_file(path, link.edit_mtime_ns));
            let export = link
                .export_file
                .as_deref()
                .filter(|_| catalog_export_link(hit, image_name).linked())
                .map(|path| found_file(path, link.export_mtime_ns));
            if edit_file.is_none() && export.is_none() {
                return None;
            }
            Some(ProfileMatch {
                program: link.program.clone(),
                edit_file,
                export,
            })
        })
        .collect()
}

/// The first confirmed export of an active profile (ADR 0030 K-Q142, K-Q145, T573).
pub fn catalog_thumbnail_export(
    known_folder: &str,
    volume_key: &str,
    image_name: &str,
    links: &[HitLink],
    programs: &[ExternalProgram],
) -> Option<ExportPicture> {
    let active = active_program_names(programs);
    let (link, export_file) = links
        .iter()
        .filter(|hit| {
            active.contains(hit.link.program.as_str())
                && catalog_export_link(hit, image_name) == ExportLink::Confirmed
        })
        .filter_map(|hit| Some((&hit.link, hit.link.export_file.as_deref()?)))
        .min_by_key(|(link, _)| link.position)?;
    let (folder, file_name) = rawstride_catalog::export_location(known_folder, export_file);
    Some(ExportPicture {
        path: export_file.split('\\').collect(),
        modified: link.export_mtime_ns.and_then(time_from_ns),
        stored: Some(StoredName {
            volume_key: volume_key.into(),
            folder,
            file_name: file_name.into(),
        }),
    })
}

/// The metadata read state of an export (ADR 0029 §2.3.2, P-Q26, T417).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Preserved {
    /// The metadata has yet to be read (ADR 0029 §2.3.2, P-Q27, T417).
    Unread,
    /// The value is missing, unsupported or unreadable (ADR 0029 §2.3.2, P-Q26, T417).
    Absent,
    /// The preserved file name from metadata (ADR 0029 §2.3.2, P-Q26, T417).
    Name(String),
}

/// The link from a name-matched export to an original (ADR 0029 §2.3.2, P-Q26, T417).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportLink {
    /// The name matches and metadata is pending (ADR 0029 §2.3.2, P-Q27, T417).
    Unread,
    /// Only the name matches after a metadata read (ADR 0029 §2.3.2, P-Q26, T417).
    ByName,
    /// The metadata names this original (ADR 0029 §2.3.2, P-Q26, T417).
    Confirmed,
    /// The metadata names another file (ADR 0029 §2.3.2, P-Q26, T417).
    Broken,
}

impl ExportLink {
    /// Whether the export remains linked (ADR 0029 §2.3.2, P-Q26, T417).
    pub fn linked(self) -> bool {
        self != Self::Broken
    }

    /// Whether the link permits hiding the export (ADR 0029 §2.3.2, P-Q27, T417).
    pub fn hides(self) -> bool {
        matches!(self, Self::Unread | Self::Confirmed)
    }
}

/// Check a name match against the original's file name (ADR 0029 §2.3.2, P-Q26, T417).
pub fn export_link(preserved: &Preserved, image_name: &str) -> ExportLink {
    match preserved {
        Preserved::Unread => ExportLink::Unread,
        Preserved::Absent => ExportLink::ByName,
        Preserved::Name(value) if value.trim().to_lowercase() == image_name.to_lowercase() => {
            ExportLink::Confirmed
        }
        Preserved::Name(_) => ExportLink::Broken,
    }
}

pub(crate) fn catalog_export_link(hit: &HitLink, image_name: &str) -> ExportLink {
    catalog_preserved_link(hit.export_preserved.as_deref(), image_name)
}

pub(crate) fn catalog_preserved_link(value: Option<&str>, image_name: &str) -> ExportLink {
    let preserved = match value {
        Some(value) if !value.is_empty() => Preserved::Name(value.to_owned()),
        _ => Preserved::Absent,
    };
    export_link(&preserved, image_name)
}

/// Keep linked exports and existing edit files in program order (ADR 0029 §2.3.2, P-Q26, T417).
pub fn confirmed_matches(
    mut matches: Vec<ProfileMatch>,
    image_name: &str,
    preserved_of: impl Fn(&FoundFile) -> Preserved,
) -> Vec<ProfileMatch> {
    matches.retain_mut(|matched| {
        if matched
            .export
            .as_ref()
            .is_some_and(|export| !export_link(&preserved_of(export), image_name).linked())
        {
            matched.export = None;
        }
        matched.edit_file.is_some() || matched.export.is_some()
    });
    matches
}

/// The export whose picture an original's thumbnail shows (ADR 0030 K-Q142, K-Q151, T572): in
/// program order, the first match's export whose preserved file name names the original. An export
/// not read yet, without the name or naming another file gives none, so a camera's JPEG is never
/// shown as the finished picture. An export in a pattern subfolder counts.
pub fn thumbnail_export(
    matches: Vec<ProfileMatch>,
    image_name: &str,
    preserved_of: impl Fn(&FoundFile) -> Preserved,
) -> Option<FoundFile> {
    matches
        .into_iter()
        .filter_map(|matched| matched.export)
        .find(|export| export_link(&preserved_of(export), image_name) == ExportLink::Confirmed)
}

/// Map hidden exports to their first eligible original (ADR 0029 §2.3.2, P-Q27, T417).
pub fn hidden_exports(
    names: &[&str],
    programs: &[ExternalProgram],
    files: &EditorFiles,
    preserved_of: impl Fn(&str) -> Preserved,
) -> HashMap<String, String> {
    let folder_names: HashSet<_> = names.iter().map(|name| name.to_lowercase()).collect();
    let mut candidates: HashMap<String, Vec<String>> = HashMap::new();
    for &image_name in names {
        for export in image_matches(image_name, programs, files)
            .into_iter()
            .filter_map(|matched| matched.export)
        {
            if export.relative.components().count() != 1 {
                continue;
            }
            let Some(name) = export.relative.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let key = name.to_lowercase();
            if folder_names.contains(&key) && export_link(&preserved_of(name), image_name).hides() {
                candidates
                    .entry(key)
                    .or_default()
                    .push(image_name.to_lowercase());
            }
        }
    }

    candidates
        .iter()
        .filter_map(|(export, originals)| {
            let original = originals
                .iter()
                .find(|name| !candidates.contains_key(*name))?;
            Some((export.clone(), original.clone()))
        })
        .collect()
}

/// Find the first program with an export (ADR 0029 §2.3.2, P-Q30, T417).
pub fn first_export(matches: &[ProfileMatch]) -> Option<&ProfileMatch> {
    matches.iter().find(|matched| matched.export.is_some())
}

/// The combined editor marks for an image (ADR 0029 §2.3.1, T413).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditMarks {
    /// At least one edit file was found (ADR 0029 §2.3.1, T413).
    pub edited: bool,
    /// At least one export was found (ADR 0029 §2.3.1, T413).
    pub exported: bool,
    /// At least one profile found an older export (ADR 0029 §2.3.1, T413).
    pub export_older: bool,
}

impl EditMarks {
    /// Check whether any mark is present (ADR 0029 §2.3.1, T413).
    pub fn any(self) -> bool {
        self.edited || self.exported || self.export_older
    }
}

/// Combine marks across profiles for one image (ADR 0029 §2.3.1, T413).
pub fn edit_marks(matches: &[ProfileMatch]) -> EditMarks {
    let mut marks = EditMarks::default();
    for matched in matches {
        marks.edited |= matched.edit_file.is_some();
        marks.exported |= matched.export.is_some();
        marks.export_older |= matched.export_older();
    }
    marks
}

/// Collect distinct lowercase companion suffixes in program order (ADR 0029 §2.3.1, T413).
pub fn watched_suffixes(programs: &[ExternalProgram]) -> Vec<String> {
    let mut seen = HashSet::new();
    programs
        .iter()
        .filter_map(active_profile)
        .filter_map(EditorProfile::companion_suffix)
        .map(|suffix| suffix.to_lowercase())
        .filter(|suffix| seen.insert(suffix.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dxo_photolab_profile;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn program(name: &str, profile: Option<EditorProfile>) -> ExternalProgram {
        ExternalProgram {
            name: name.into(),
            path: PathBuf::from("dxo.exe"),
            profile: profile.unwrap_or_default(),
        }
    }

    fn rules(edit: &str, export: &str) -> EditorProfile {
        EditorProfile {
            edit_file: NamePattern::parse(edit).ok(),
            export: NamePattern::parse(export).ok(),
        }
    }

    fn dxo() -> ExternalProgram {
        program("DxO PhotoLab", Some(dxo_photolab_profile()))
    }

    fn time(seconds: u64) -> Option<SystemTime> {
        Some(UNIX_EPOCH + Duration::from_secs(seconds))
    }

    fn names(entries: &[(&str, u64)]) -> FolderNames {
        FolderNames::from_entries(entries.iter().map(|&(name, seconds)| FoundName {
            name: name.into(),
            modified: time(seconds),
        }))
    }

    fn found(path: impl Into<PathBuf>, seconds: u64) -> Option<FoundFile> {
        Some(FoundFile {
            relative: path.into(),
            modified: time(seconds),
        })
    }

    #[test]
    fn catalog_times_round_trip_on_both_sides_of_the_epoch() {
        let duration = Duration::from_nanos(1_234_567_800);
        for (time, ns) in [
            (UNIX_EPOCH - duration, -1_234_567_800),
            (UNIX_EPOCH, 0),
            (UNIX_EPOCH + duration, 1_234_567_800),
        ] {
            assert_eq!(time_from_ns(time_ns(time)), Some(time));
            assert_eq!(time_from_ns(ns).map(time_ns), Some(ns));
        }
    }

    #[test]
    fn catalog_matches_agree_with_confirmed_folder_matches_in_position_order() {
        let programs = [
            dxo(),
            program("Subfolder", Some(rules("", r"Exports\{base}_DxO.jpg"))),
        ];
        let files = EditorFiles::in_folder(names(&[("IMG_1.ARW.dop", 72), ("IMG_1_DxO.jpg", 10)]))
            .with_subfolder(&["Exports".into()], names(&[("IMG_1_DxO.jpg", 30)]));
        let image_name = "IMG_1.ARW";
        let preserved = "img_1.arw";
        let mut links: Vec<_> = image_links(image_name, &programs, &files)
            .into_iter()
            .map(|link| HitLink {
                link,
                export_preserved: Some(preserved.into()),
            })
            .collect();
        links.reverse();
        let expected = confirmed_matches(
            image_matches(image_name, &programs, &files),
            image_name,
            |_| Preserved::Name(preserved.into()),
        );
        assert_eq!(expected.len(), 2);
        assert_eq!(catalog_matches(image_name, &links, &programs), expected);

        // The catalog stores the subfolder as spelled on disk.
        links[0].link.export_file = Some(r"exports\IMG_1_DxO.jpg".into());
        let matches = catalog_matches(image_name, &links, &programs);
        assert_eq!(
            matches[1].export,
            found(Path::new("exports").join("IMG_1_DxO.jpg"), 30)
        );
    }

    #[test]
    fn catalog_matches_apply_preserved_names_and_current_profiles() {
        let programs = [dxo()];
        let mut hit = HitLink {
            link: EditorLink {
                position: 0,
                program: programs[0].name.clone(),
                edit_file: Some("ÄBC.ARW.dop".into()),
                edit_mtime_ns: None,
                export_file: Some("ÄBC_DxO.jpg".into()),
                export_mtime_ns: None,
            },
            export_preserved: None,
        };
        let image_name = "ÄBC.ARW";
        for (preserved, export_kept) in [
            (None, true),
            (Some(""), true),
            (Some("äbc.arw"), true),
            (Some("ÄBD.ARW"), false),
            (Some(" "), false),
        ] {
            hit.export_preserved = preserved.map(str::to_owned);
            let matches = catalog_matches(image_name, std::slice::from_ref(&hit), &programs);
            assert_eq!(matches.len(), 1);
            assert_eq!(
                matches[0].edit_file,
                Some(FoundFile {
                    relative: "ÄBC.ARW.dop".into(),
                    modified: None,
                })
            );
            assert_eq!(matches[0].export.is_some(), export_kept);
        }
        hit.link.edit_file = None;
        assert!(catalog_matches(image_name, std::slice::from_ref(&hit), &programs).is_empty());

        hit.export_preserved = Some("äbc.arw".into());
        let links = &[hit];
        assert_eq!(catalog_matches(image_name, links, &programs).len(), 1);
        for inactive in [
            &[][..],
            &[program("Renamed", Some(dxo_photolab_profile()))],
            &[program("DxO PhotoLab", None)],
        ] {
            assert!(catalog_matches(image_name, links, inactive).is_empty());
        }
    }

    #[test]
    fn catalog_thumbnail_export_requires_confirmation_and_prefers_the_first_active_link() {
        let programs = [
            dxo(),
            program("Subfolder", Some(rules("", r"Exports\{base}_DxO.jpg"))),
            program("Inactive", None),
        ];
        let original = "IMG_1.ARW";
        let hit = |position, program: &ExternalProgram, path: &str, name: Option<&str>| HitLink {
            link: EditorLink {
                position,
                program: program.name.clone(),
                edit_file: None,
                edit_mtime_ns: None,
                export_file: Some(path.into()),
                export_mtime_ns: Some(100),
            },
            export_preserved: name.map(str::to_owned),
        };
        for name in [None, Some(""), Some("IMG_2.ARW")] {
            let links = [hit(0, &programs[0], "IMG_1_DxO.jpg", name)];
            assert!(
                catalog_thumbnail_export("photos", "volume", original, &links, &programs).is_none()
            );
        }
        let links = [
            hit(2, &programs[0], "IMG_1_DxO.jpg", Some(original)),
            hit(0, &programs[2], "inactive.jpg", Some(original)),
            hit(1, &programs[1], r"Exports\IMG_1_DxO.jpg", Some(original)),
        ];
        assert_eq!(
            catalog_thumbnail_export("photos", "volume", original, &links, &programs),
            Some(ExportPicture {
                path: Path::new("Exports").join("IMG_1_DxO.jpg"),
                modified: time_from_ns(100),
                stored: Some(StoredName {
                    volume_key: "volume".into(),
                    folder: r"photos\Exports".into(),
                    file_name: "IMG_1_DxO.jpg".into(),
                }),
            }),
        );
    }

    #[test]
    fn signatures_track_active_profiles_and_their_positions() {
        let inactive = program("Inactive", None);
        assert!(!profiles_active(std::slice::from_ref(&inactive)));
        assert_eq!(profile_signature(std::slice::from_ref(&inactive)), "");
        let programs = [
            dxo(),
            inactive,
            program("Second", Some(rules("", r"exports\{base}.jpg"))),
        ];
        assert!(profiles_active(&programs));
        let signature = profile_signature(&programs);
        assert_eq!(
            signature,
            "0\tDxO PhotoLab\t{file}.dop\t{base}_DxO.jpg\n2\tSecond\t\texports\\{base}.jpg"
        );
        let mut renamed = programs.clone();
        renamed[2].name = "Renamed".into();
        assert_ne!(profile_signature(&renamed), signature);
        let mut changed_rule = programs.clone();
        changed_rule[2].profile.export = NamePattern::parse("{base}_out.jpg").ok();
        assert_ne!(profile_signature(&changed_rule), signature);
        let mut reordered = programs.clone();
        reordered.swap(0, 2);
        assert_ne!(profile_signature(&reordered), signature);
        assert_eq!(
            profile_signature(&programs[1..]),
            "1\tSecond\t\texports\\{base}.jpg"
        );
    }

    #[test]
    fn catalog_links_need_an_update_only_for_a_different_stored_signature() {
        let programs = [dxo()];
        let signature = profile_signature(&programs);
        let never_counted = ("disk".into(), "Photos".into(), None);
        let counted_without_profiles = ("disk".into(), "Archive".into(), Some(String::new()));
        let current = ("disk".into(), "Photos".into(), Some(signature));

        assert!(!links_need_update(&[], &programs));
        assert!(!links_need_update(
            std::slice::from_ref(&never_counted),
            &[]
        ));
        assert!(!links_need_update(&[never_counted], &programs));
        assert!(links_need_update(
            std::slice::from_ref(&counted_without_profiles),
            &programs,
        ));
        assert!(!links_need_update(
            std::slice::from_ref(&current),
            &programs
        ));
        assert!(links_need_update(
            &[current.clone(), counted_without_profiles],
            &programs,
        ));

        let mut renamed = programs.clone();
        renamed[0].name = "Renamed".into();
        assert!(links_need_update(std::slice::from_ref(&current), &renamed));
        let mut changed_rule = programs;
        changed_rule[0].profile.export = Some(NamePattern::parse("{base}_out.jpg").unwrap());
        assert!(links_need_update(&[current], &changed_rule));
    }

    #[test]
    fn catalog_links_match_the_folder_tab_files_in_program_order() {
        let programs = [
            dxo(),
            program("Inactive", None),
            program("Second", Some(rules("", r"exports\Finished\{base}.jpg"))),
        ];
        let files = EditorFiles::in_folder(names(&[("IMG_1.ArW.DoP", 72), ("IMG_1_DxO.JPG", 10)]))
            .with_subfolder(
                &["Exports".into(), "Finished".into()],
                FolderNames::from_entries([FoundName {
                    name: "Img_1.JPG".into(),
                    modified: None,
                }]),
            );
        let matches = image_matches("IMG_1.ARW", &programs, &files);
        let expected = [
            EditorLink {
                position: 0,
                program: "DxO PhotoLab".into(),
                edit_file: Some("IMG_1.ArW.DoP".into()),
                edit_mtime_ns: Some(72_000_000_000),
                export_file: Some("IMG_1_DxO.JPG".into()),
                export_mtime_ns: Some(10_000_000_000),
            },
            EditorLink {
                position: 2,
                program: "Second".into(),
                edit_file: None,
                edit_mtime_ns: None,
                export_file: Some(r"exports\Finished\Img_1.JPG".into()),
                export_mtime_ns: None,
            },
        ];
        let links = image_links("IMG_1.ARW", &programs, &files);
        assert_eq!(links, expected);
        assert_eq!(links.len(), matches.len());
        for (link, matched) in links.iter().zip(matches) {
            assert_eq!(link.program, matched.program);
            for (path, nanos, file) in [
                (&link.edit_file, link.edit_mtime_ns, matched.edit_file),
                (&link.export_file, link.export_mtime_ns, matched.export),
            ] {
                assert_eq!(
                    path.as_ref()
                        .map(|path| path.split('\\').collect::<PathBuf>()),
                    file.as_ref().map(|file| file.relative.clone())
                );
                assert_eq!(nanos, file.and_then(|file| file.modified).map(time_ns));
            }
        }
    }

    #[test]
    fn folder_names_ignore_case_and_keep_first() {
        let names = names(&[
            ("IMG_1.ARW.dop", 1),
            ("img_1.arw.DOP", 2),
            ("img_2.arw.DOP", 3),
        ]);
        assert_eq!(names.len(), 2);
        assert_eq!(names.find("img_1.arw.DOP").unwrap().modified, time(1));
        assert_eq!(names.find("IMG_2.ARW.dop").unwrap().name, "img_2.arw.DOP");
    }

    #[test]
    fn export_age_requires_more_than_sixty_seconds() {
        assert!(export_older(time(71), time(10)));
        assert!(!export_older(time(70), time(10)));
        assert!(!export_older(time(69), time(10)));
        assert!(!export_older(time(9), time(10)));
        assert!(!export_older(None, time(10)));
        assert!(!export_older(time(71), None));
    }

    #[test]
    fn dxo_matches_both_files_with_names_and_times() {
        let programs = [dxo()];
        let files = EditorFiles::in_folder(names(&[
            ("IMG_1.ARW", 1),
            ("IMG_1.ARW.dop", 72),
            ("IMG_1_DxO.jpg", 10),
        ]));
        assert_eq!(
            image_matches("IMG_1.ARW", &programs, &files),
            vec![ProfileMatch {
                program: "DxO PhotoLab".into(),
                edit_file: found("IMG_1.ARW.dop", 72),
                export: found("IMG_1_DxO.jpg", 10),
            }]
        );
        assert!(image_matches("IMG_2.ARW", &programs, &files).is_empty());
    }

    #[test]
    fn matches_keep_the_case_on_disk() {
        let files = EditorFiles::in_folder(names(&[("img_1.arw.DOP", 1)]));
        let matches = image_matches("IMG_1.ARW", &[dxo()], &files);
        assert_eq!(matches[0].edit_file, found("img_1.arw.DOP", 1));
    }

    #[test]
    fn the_image_itself_is_never_an_adjacent_match() {
        let files = EditorFiles::in_folder(names(&[("IMG_1.ARW", 1)]));
        let programs = [program("Self", Some(rules("", "{base}.arw")))];
        assert!(image_matches("IMG_1.ARW", &programs, &files).is_empty());
    }

    #[test]
    fn raw_and_jpeg_share_an_export() {
        let files = EditorFiles::in_folder(names(&[
            ("IMG_1.ARW", 1),
            ("IMG_1.JPG", 2),
            ("IMG_1_DxO.jpg", 3),
        ]));
        for image in ["IMG_1.ARW", "IMG_1.JPG"] {
            assert_eq!(
                image_matches(image, &[dxo()], &files)[0].export,
                found("IMG_1_DxO.jpg", 3)
            );
        }
    }

    #[test]
    fn subfolder_lookup_ignores_case_and_keeps_pattern_spelling() {
        let programs = [program("Exporter", Some(rules("", r"Exports\{base}.jpg")))];
        let files = EditorFiles::default();
        assert!(image_matches("IMG_1.ARW", &programs, &files).is_empty());
        for folder in ["Exports", "exports"] {
            let files = EditorFiles::default()
                .with_subfolder(&[folder.to_owned()], names(&[("IMG_1.jpg", 1)]));
            assert_eq!(
                image_matches("IMG_1.ARW", &programs, &files)[0].export,
                found(Path::new("Exports").join("IMG_1.jpg"), 1)
            );
        }
    }

    #[test]
    fn only_programs_with_matches_are_returned_in_order() {
        let programs = [
            program("Zulu", Some(rules("{file}.dop", ""))),
            program("Missing", Some(rules("{file}.missing", ""))),
            program("Unconfigured", None),
            program("Alpha", Some(rules("", "{base}.jpg"))),
        ];
        let files = EditorFiles::in_folder(names(&[("IMG_1.ARW.dop", 1), ("IMG_1.jpg", 2)]));
        let matches = image_matches("IMG_1.ARW", &programs, &files);
        assert_eq!(
            matches
                .iter()
                .map(|matched| matched.program.as_str())
                .collect::<Vec<_>>(),
            ["Zulu", "Alpha"]
        );
    }

    #[test]
    fn marks_combine_presence_and_age_within_profiles() {
        let empty = edit_marks(&[]);
        assert_eq!(empty, EditMarks::default());
        assert!(!empty.any());
        let edit_only = ProfileMatch {
            program: "Edit only".into(),
            edit_file: found("IMG_1.ARW.dop", 100),
            export: None,
        };
        assert_eq!(
            edit_marks(std::slice::from_ref(&edit_only)),
            EditMarks {
                edited: true,
                ..EditMarks::default()
            }
        );
        let old = ProfileMatch {
            export: found("IMG_1_DxO.jpg", 1),
            ..edit_only
        };
        let fresh = ProfileMatch {
            program: "Fresh".into(),
            edit_file: found("IMG_1.ARW.edit", 200),
            export: found("IMG_1.jpg", 200),
        };
        assert!(old.export_older());
        assert!(!fresh.export_older());
        let marks = edit_marks(&[old, fresh]);
        assert_eq!(
            marks,
            EditMarks {
                edited: true,
                exported: true,
                export_older: true
            }
        );
        assert!(marks.any());
    }

    #[test]
    fn watched_suffixes_are_distinct_adjacent_edit_suffixes() {
        assert_eq!(watched_suffixes(&[dxo()]), ["dop"]);
        assert_eq!(
            watched_suffixes(&[
                program("Edit one", Some(rules("{file}.dop", ""))),
                program("Edit two", Some(rules("{base}.DOP", ""))),
            ]),
            ["dop"]
        );
        assert!(
            watched_suffixes(&[
                program("Export only", Some(rules("", "{base}.jpg"))),
                program("Unconfigured", None),
            ])
            .is_empty()
        );
    }

    #[test]
    fn export_link_checks_the_preserved_name_and_reports_visibility() {
        for (preserved, link, linked, hides) in [
            (Preserved::Unread, ExportLink::Unread, true, true),
            (Preserved::Absent, ExportLink::ByName, true, false),
            (
                Preserved::Name("IMG_1.JPG".into()),
                ExportLink::Broken,
                false,
                false,
            ),
        ] {
            let actual = export_link(&preserved, "IMG_1.ARW");
            assert_eq!(actual, link);
            assert_eq!(actual.linked(), linked);
            assert_eq!(actual.hides(), hides);
        }
        for name in ["IMG_1.ARW", "img_1.arw", " IMG_1.ARW "] {
            let link = export_link(&Preserved::Name(name.into()), "IMG_1.ARW");
            assert_eq!(link, ExportLink::Confirmed);
            assert!(link.linked());
            assert!(link.hides());
        }
    }

    #[test]
    fn confirmed_matches_remove_only_broken_exports_and_empty_matches() {
        let files = EditorFiles::in_folder(names(&[
            ("IMG_1.ARW", 1),
            ("IMG_1.ARW.dop", 2),
            ("IMG_1_DxO.jpg", 3),
        ]));
        let matches = image_matches("IMG_1.ARW", &[dxo()], &files);
        for preserved in [
            Preserved::Name("IMG_1.ARW".into()),
            Preserved::Unread,
            Preserved::Absent,
        ] {
            assert_eq!(
                confirmed_matches(matches.clone(), "IMG_1.ARW", |export| {
                    assert_eq!(export.relative, Path::new("IMG_1_DxO.jpg"));
                    preserved.clone()
                }),
                matches
            );
        }
        let other_name = |_: &FoundFile| Preserved::Name("IMG_2.ARW".into());
        assert_eq!(
            confirmed_matches(matches, "IMG_1.ARW", other_name),
            vec![ProfileMatch {
                program: "DxO PhotoLab".into(),
                edit_file: found("IMG_1.ARW.dop", 2),
                export: None,
            }]
        );
        let files = EditorFiles::in_folder(names(&[("IMG_1.ARW", 1), ("IMG_1_DxO.jpg", 3)]));
        let matches = image_matches("IMG_1.ARW", &[dxo()], &files);
        assert_eq!(matches[0].export, found("IMG_1_DxO.jpg", 3));
        assert!(confirmed_matches(matches, "IMG_1.ARW", other_name).is_empty());
    }

    #[test]
    fn adjacent_exports_hide_only_while_unread_or_confirmed() {
        let files = EditorFiles::in_folder(names(&[("IMG_1.ARW", 1), ("IMG_1_DxO.jpg", 2)]));
        let images = ["IMG_1.ARW", "IMG_1_DxO.jpg"];
        let programs = [dxo()];
        for preserved in [Preserved::Unread, Preserved::Name("IMG_1.ARW".into())] {
            assert_eq!(
                hidden_exports(&images, &programs, &files, |name| {
                    assert_eq!(name, "IMG_1_DxO.jpg");
                    preserved.clone()
                }),
                HashMap::from([("img_1_dxo.jpg".into(), "img_1.arw".into())])
            );
        }
        for preserved in [Preserved::Absent, Preserved::Name("IMG_2.ARW".into())] {
            assert!(hidden_exports(&images, &programs, &files, |_| preserved.clone()).is_empty());
        }
    }

    #[test]
    fn raw_and_jpeg_use_the_first_eligible_original() {
        let files = EditorFiles::in_folder(names(&[
            ("IMG_1.ARW", 1),
            ("IMG_1.JPG", 2),
            ("IMG_1_DxO.jpg", 3),
        ]));
        let images = ["IMG_1.ARW", "IMG_1.JPG", "IMG_1_DxO.jpg"];
        let programs = [dxo()];
        let expected = HashMap::from([("img_1_dxo.jpg".into(), "img_1.arw".into())]);
        assert_eq!(
            hidden_exports(&images, &programs, &files, |_| Preserved::Unread),
            expected
        );
        assert_eq!(
            hidden_exports(&images, &programs, &files, |name| {
                assert_eq!(name, "IMG_1_DxO.jpg");
                Preserved::Name("IMG_1.ARW".into())
            }),
            expected
        );
    }

    #[test]
    fn an_export_without_an_original_stays_visible() {
        let files = EditorFiles::in_folder(names(&[("IMG_1_DxO.jpg", 1)]));
        assert!(
            hidden_exports(&["IMG_1_DxO.jpg"], &[dxo()], &files, |_| Preserved::Unread).is_empty()
        );
    }

    #[test]
    fn camera_jpeg_stays_visible_after_reading_absent_metadata() {
        let files = EditorFiles::in_folder(names(&[("IMG_1.ARW", 1), ("IMG_1.JPG", 2)]));
        let images = ["IMG_1.ARW", "IMG_1.JPG"];
        let programs = [program("Exporter", Some(rules("", "{base}.jpg")))];
        assert_eq!(
            hidden_exports(&images, &programs, &files, |_| Preserved::Unread),
            HashMap::from([("img_1.jpg".into(), "img_1.arw".into())])
        );
        assert!(hidden_exports(&images, &programs, &files, |_| Preserved::Absent).is_empty());
    }

    #[test]
    fn a_candidate_export_cannot_hide_its_own_export() {
        let images = ["IMG_1.ARW", "IMG_1_DxO.jpg", "IMG_1_DxO_DxO.jpg"];
        let files = EditorFiles::in_folder(names(&[
            ("IMG_1.ARW", 1),
            ("IMG_1_DxO.jpg", 2),
            ("IMG_1_DxO_DxO.jpg", 3),
        ]));
        let programs = [program("Exporter", Some(rules("", "{base}_DxO.jpg")))];
        assert_eq!(
            hidden_exports(&images, &programs, &files, |_| Preserved::Unread),
            HashMap::from([("img_1_dxo.jpg".into(), "img_1.arw".into())])
        );
    }

    #[test]
    fn subfolder_exports_do_not_hide_adjacent_files_with_the_same_name() {
        let files = EditorFiles::in_folder(names(&[("IMG_1.ARW", 1), ("IMG_1.jpg", 2)]))
            .with_subfolder(&["Exports".to_owned()], names(&[("IMG_1.jpg", 3)]));
        let programs = [program("Exporter", Some(rules("", r"Exports\{base}.jpg")))];
        assert_eq!(
            image_matches("IMG_1.ARW", &programs, &files)[0].export,
            found(Path::new("Exports").join("IMG_1.jpg"), 3)
        );
        assert!(
            hidden_exports(&["IMG_1.ARW", "IMG_1.jpg"], &programs, &files, |_| {
                Preserved::Unread
            })
            .is_empty()
        );
    }

    #[test]
    fn exports_stay_visible_without_an_active_profile() {
        let files = EditorFiles::in_folder(names(&[("IMG_1.ARW", 1), ("IMG_1_DxO.jpg", 2)]));
        let programs = [program("Unconfigured", None)];
        assert!(
            hidden_exports(&["IMG_1.ARW", "IMG_1_DxO.jpg"], &programs, &files, |_| {
                Preserved::Unread
            })
            .is_empty()
        );
    }

    #[test]
    fn first_export_skips_programs_with_only_an_edit_file() {
        let programs = [
            program("Editor", Some(rules("{file}.dop", ""))),
            program("Exporter", Some(rules("", "{base}.jpg"))),
        ];
        let files = EditorFiles::in_folder(names(&[("IMG_1.ARW.dop", 1), ("IMG_1.jpg", 2)]));
        let matches = image_matches("IMG_1.ARW", &programs, &files);
        assert_eq!(matches.len(), 2);
        assert_eq!(
            first_export(&matches).map(|matched| matched.program.as_str()),
            Some("Exporter")
        );
        assert_eq!(first_export(&matches[..1]), None);
    }

    #[test]
    fn thumbnail_export_is_the_first_programs_confirmed_export() {
        let programs = [
            dxo(),
            program("Subfolder", Some(rules("", r"Exports\{base}_DxO.jpg"))),
        ];
        let files = EditorFiles::in_folder(names(&[("IMG_1_DxO.jpg", 10)]))
            .with_subfolder(&["Exports".into()], names(&[("IMG_1_DxO.jpg", 30)]));
        let adjacent = found("IMG_1_DxO.jpg", 10);
        let subfolder = found(Path::new("Exports").join("IMG_1_DxO.jpg"), 30);
        let named = |name: &str| Preserved::Name(name.into());
        for (first, second, expected) in [
            (named("IMG_1.ARW"), named("IMG_1.ARW"), &adjacent),
            (named(" img_1.arw "), Preserved::Absent, &adjacent),
            (Preserved::Unread, named("IMG_1.ARW"), &subfolder),
            (Preserved::Absent, named("IMG_1.ARW"), &subfolder),
            (named("IMG_2.ARW"), named("IMG_1.ARW"), &subfolder),
            (Preserved::Unread, Preserved::Unread, &None),
            (Preserved::Absent, Preserved::Absent, &None),
            (named("IMG_2.ARW"), named("IMG_1.JPG"), &None),
        ] {
            let matches = image_matches("IMG_1.ARW", &programs, &files);
            assert_eq!(matches.len(), 2);
            assert_eq!(
                &thumbnail_export(matches, "IMG_1.ARW", |export| {
                    if export.relative.components().count() == 1 {
                        first.clone()
                    } else {
                        second.clone()
                    }
                }),
                expected,
                "{first:?}, {second:?}"
            );
        }
    }

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            loop {
                let n = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir()
                    .join(format!("rawstride-editor-files-{}-{n}", std::process::id()));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("could not create test folder: {error}"),
                }
            }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_regular_files_and_only_requested_subfolders() {
        let temp = TempDir::new();
        let folder = &temp.0;
        fs::write(folder.join("IMG_1.ARW.dop"), []).unwrap();
        let exports = folder.join("Exports");
        fs::create_dir(&exports).unwrap();
        fs::write(exports.join("IMG_1.jpg"), []).unwrap();

        let names = read_folder_names(folder).unwrap();
        assert_eq!(names.len(), 1);
        assert!(names.find("IMG_1.ARW.dop").unwrap().modified.is_some());
        assert!(names.find("Exports").is_none());

        let programs = [program(
            "Editor",
            Some(rules(r"Missing\{file}.dop", r"Exports\{base}.jpg")),
        )];
        let files = read_editor_files(folder, &programs);
        assert_eq!(files.folder, names);
        assert_eq!(files.subfolders.len(), 1);
        assert!(
            files.subfolders["exports"]
                .find("IMG_1.jpg")
                .unwrap()
                .modified
                .is_some()
        );
        assert!(!files.subfolders.contains_key("missing"));
        assert_eq!(
            read_editor_files(folder, &[program("Inactive", Some(rules("", "")))]),
            EditorFiles::default()
        );
        assert!(
            read_editor_files(&folder.join("Missing"), &programs)
                .folder
                .is_empty()
        );
    }
}
