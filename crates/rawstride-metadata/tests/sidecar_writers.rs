//! A folder's own sidecars counted, and written by both writers (ADR 0032 H2, Q-E29, Q-E33; T732).
//!
//! [`count_of_the_sidecars_in_a_folder`] and [`both_writers_on_the_sidecars_in_a_folder`] are ignored
//! and run by hand, by name (`docs/TESTING.md` §5). The other tests run the same two functions,
//! [`count`] and [`compare`], on a made-up folder.
//!
//! - **The folder is only read.** A sidecar is opened for reading, and everything else is done with
//!   copies in a temporary folder, beside a small stand-in with the RAW file's name. At the end every
//!   sidecar is compared with its bytes and date from before.
//! - **Nothing from a sidecar is printed**, and no file's name or path: only names of programs,
//!   properties and details, numbers, and kinds of errors. An error's own text can quote the file.
//!   Panics print nothing meanwhile ([`quietly`]). [`Show::Values`] prints paths and values too.
#![cfg(windows)]

use std::any::Any;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Debug;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write as _};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use rawstride_metadata::capture_time::{CaptureTimeChange, CaptureTimeReport};
use rawstride_metadata::edit::{Edit, EditError, EditOptions, PositionEdit};
use rawstride_metadata::iim::is_blank;
use rawstride_metadata::journal::Journal;
use rawstride_metadata::properties;
use rawstride_metadata::safe_write::{
    NoImageCheck, OriginalState, SafeWriteError, Stage, WriteReport,
};
use rawstride_metadata::sidecar_build::{
    ChangeError, NAMESPACES, Property, Refusal, SidecarBuild, Written,
};
use rawstride_metadata::sidecar_entries::{EntryRead, ListSource};
use rawstride_metadata::sidecar_settle::CannotBeWritten;
use rawstride_metadata::template_file::TemplateFile;
use rawstride_metadata::value::{LangAlt, Metadata, StructValue, Value};
use rawstride_metadata::variables::escape;
use rawstride_metadata::{
    BackendFactory, Detail, EntryDetails, Error, ExifTool, ExifToolFactory, MetadataBackend,
    Rating, RatingChange, RefusalReason, Report, SidecarWriter, WriteNote, sidecar_path,
    supports_sidecar,
};
use serde_json::{Map, Value as Json};

/// The most sidecars that are written in one run.
const MOST_COMPARED: usize = 200;
/// The bytes of every stand-in for a RAW file.
const STAND_IN: &[u8] = include_bytes!("golden/bare.NEF");
/// How far apart two GPS values may be read, as in `sidecar_write/tests.rs`.
const GPS_NEAR: f64 = 1e-9;
/// An address that some programs have used instead of `dc`'s own.
const OTHER_DC: &str = "http://purl.org/dc/1.1/";

const CREATED: &str = "Iptc4xmpExt:LocationCreated";
const SHOWN: &str = "Iptc4xmpExt:LocationShown";
/// Where the details that RawStride does not know are counted (Q-E33).
const WITH_DETAILS: [&str; 5] = [
    CREATED,
    SHOWN,
    "Iptc4xmpExt:PersonInImageWDetails",
    "Iptc4xmpExt:ArtworkOrObject",
    "Iptc4xmpCore:CreatorContactInfo",
];
/// The text that is changed in a place: the first of these that it has.
const PLACE_TEXTS: [&str; 6] = [
    "Iptc4xmpExt:City",
    "Iptc4xmpExt:Sublocation",
    "Iptc4xmpExt:ProvinceState",
    "Iptc4xmpExt:CountryName",
    "Iptc4xmpExt:WorldRegion",
    "Iptc4xmpExt:LocationName",
];

// ---- The two tests that are run by hand ----

#[test]
#[ignore = "run by hand, by name: reads the sidecars in PW_SIDECAR_DIR, or in PW_TESTDATA"]
fn count_of_the_sidecars_in_a_folder() {
    finish(count(
        &folder_to_look_in(),
        what_to_show(),
        &SidecarBuild::read,
    ));
}

#[test]
#[ignore = "run by hand, by name: writes copies of sidecars in PW_SIDECAR_DIR, or in PW_TESTDATA"]
fn both_writers_on_the_sidecars_in_a_folder() {
    finish(compare(
        &folder_to_look_in(),
        what_to_show(),
        &|_, _, _, _| {},
    ));
}

fn folder_to_look_in() -> PathBuf {
    let folder = |name| std::env::var_os(name).filter(|folder| !folder.is_empty());
    let folder = folder("PW_SIDECAR_DIR").or_else(|| folder("PW_TESTDATA"));
    PathBuf::from(folder.expect("set PW_SIDECAR_DIR, or PW_TESTDATA, to the folder to look in"))
}

/// Read here only, so that no other test prints values.
fn what_to_show() -> Show {
    match std::env::var_os("PW_SIDECAR_VALUES") {
        Some(value) if value == "1" => Show::Values,
        _ => Show::Kinds,
    }
}

fn finish(result: Result<Printed, String>) {
    let printed = result.unwrap_or_else(|stopped| panic!("{stopped}"));
    println!("{}", printed.text);
    let failures = printed.failures.join("\n");
    assert!(failures.is_empty(), "{failures}");
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Show {
    /// Names, numbers and kinds.
    #[default]
    Kinds,
    /// Each file's path inside the folder and the values that differ too.
    Values,
}

/// What a run prints, and what it fails for. Neither has anything from a sidecar.
#[derive(Debug, Default)]
struct Printed {
    text: String,
    failures: Vec<String>,
}

impl Printed {
    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    /// A heading with a line for each name and its number.
    fn list(&mut self, heading: &str, lines: &BTreeMap<String, usize>) {
        self.line(heading);
        for (name, count) in lines {
            self.line(&format!("  {name}: {count}"));
        }
        if lines.is_empty() {
            self.line("  none");
        }
    }

    fn fail(&mut self, failure: String) {
        self.line(&format!("FAILED: {failure}"));
        self.failures.push(failure);
    }
}

// ---- Panics ----

thread_local! {
    static IS_QUIET: Cell<bool> = const { Cell::new(false) };
    /// The line of the last panic that printed nothing.
    static LINE: Cell<u32> = const { Cell::new(0) };
}

/// Runs `work` while panics in this thread print nothing. One that stops the work is given as the
/// line it came from, in whatever source file.
fn quietly<T>(work: impl FnOnce() -> T) -> Result<T, u32> {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            if IS_QUIET.get() {
                LINE.set(panic.location().map_or(0, |location| location.line()));
            } else {
                usual(panic);
            }
        }));
    });
    let was_quiet = IS_QUIET.replace(true);
    let result = catch_unwind(AssertUnwindSafe(work));
    IS_QUIET.set(was_quiet);
    result.map_err(|_: Box<dyn Any + Send>| LINE.get())
}

// ---- The folder ----

/// What is in a folder and its subfolders.
#[derive(Debug, Default)]
struct Found {
    /// Those with a manufacturer RAW beside them, in the order of their paths.
    sidecars: Vec<Sidecar>,
    /// The other `.xmp` files.
    others: usize,
    /// The folders that could not be read.
    unread_folders: usize,
}

#[derive(Debug)]
struct Sidecar {
    /// From 1, the same in every run as long as the folder has the same sidecars.
    number: usize,
    path: PathBuf,
    /// The path inside the folder.
    inside: PathBuf,
    /// The name of the RAW file beside it, the first when there are several.
    raw: OsString,
}

impl Sidecar {
    fn name(&self) -> OsString {
        self.path.file_name().unwrap_or_default().to_owned()
    }
}

/// Goes through `root` and its subfolders, but not through links and junctions.
fn look_through(root: &Path) -> Found {
    let mut found = Found::default();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            found.unread_folders += 1;
            continue;
        };
        let (mut raws, mut sidecars) = (Vec::new(), Vec::new());
        for entry in entries {
            // Of a link, also a junction, neither a folder nor a file is said.
            let Ok((entry, kind)) =
                entry.and_then(|entry| entry.file_type().map(|kind| (entry, kind)))
            else {
                found.unread_folders += 1;
                break;
            };
            let path = entry.path();
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_file() && supports_sidecar(&path) {
                raws.push(path);
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("xmp"))
            {
                sidecars.push(path);
            }
        }
        raws.sort();
        for path in sidecars {
            let name = lower_name(&path);
            let raw = raws
                .iter()
                .find(|raw| lower_name(&sidecar_path(raw)) == name);
            let (Some(raw), Ok(inside)) =
                (raw.and_then(|raw| raw.file_name()), path.strip_prefix(root))
            else {
                found.others += 1;
                continue;
            };
            found.sidecars.push(Sidecar {
                number: 0,
                inside: inside.to_path_buf(),
                raw: raw.to_owned(),
                path,
            });
        }
    }
    found.sidecars.sort_by(|a, b| a.inside.cmp(&b.inside));
    for (sidecar, number) in found.sidecars.iter_mut().zip(1..) {
        sidecar.number = number;
    }
    found
}

/// A file's name as Windows compares it.
fn lower_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().to_lowercase()
}

/// The folder's sidecars, or why there is nothing to do.
fn sidecars_in(root: &Path, show: Show, printed: &mut Printed) -> Result<Vec<Sidecar>, String> {
    let found = look_through(root);
    if found.sidecars.is_empty() {
        return Err(format!(
            "no sidecar with a manufacturer RAW beside it was found; other .xmp files: {}, folders \
             that could not be read: {}",
            found.others, found.unread_folders
        ));
    }
    printed.line(&format!(
        "Sidecars with a RAW file beside them: {}",
        found.sidecars.len()
    ));
    printed.line(&format!("Other .xmp files: {}", found.others));
    printed.line(&format!(
        "Folders that could not be read: {}",
        found.unread_folders
    ));
    if show == Show::Values {
        for sidecar in &found.sidecars {
            let inside = sidecar.inside.display();
            printed.line(&format!("  file {}: {inside}", sidecar.number));
        }
    }
    Ok(found.sidecars)
}

/// The sidecars' bytes and dates from before, the bytes in one file in the temporary folder.
struct Before {
    bytes: File,
    end: u64,
    /// By the sidecar's number.
    known: BTreeMap<usize, Known>,
}

struct Known {
    start: u64,
    length: u64,
    modified: Option<SystemTime>,
}

impl Before {
    fn new(scratch: &Scratch) -> io::Result<Self> {
        let mut options = File::options();
        let options = options.read(true).write(true).create_new(true);
        Ok(Self {
            bytes: options.open(scratch.0.join("before"))?,
            end: 0,
            known: BTreeMap::new(),
        })
    }

    /// Reads a sidecar for the first time; `None` when it is gone or cannot be opened.
    fn take(&mut self, sidecar: &Sidecar) -> io::Result<Option<Vec<u8>>> {
        let Ok((bytes, modified)) = read_only(&sidecar.path) else {
            return Ok(None);
        };
        self.bytes.seek(SeekFrom::Start(self.end))?;
        self.bytes.write_all(&bytes)?;
        let length = bytes.len() as u64;
        let known = Known {
            start: self.end,
            length,
            modified,
        };
        self.end += length;
        self.known.insert(sidecar.number, known);
        Ok(Some(bytes))
    }

    fn bytes_of(&mut self, known: &Known) -> io::Result<Vec<u8>> {
        self.bytes.seek(SeekFrom::Start(known.start))?;
        let mut bytes = Vec::new();
        (&mut self.bytes)
            .take(known.length)
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// Reads every sidecar again, and says which are not as they were.
    fn compare(mut self, sidecars: &[Sidecar], printed: &mut Printed) {
        let (mut same, mut gone, mut unopened) = (0, Vec::new(), Vec::new());
        for sidecar in sidecars {
            let number = sidecar.number;
            let known = self.known.remove(&number);
            match (read_only(&sidecar.path), known) {
                (Err(error), _) if error.kind() == ErrorKind::NotFound => gone.push(number),
                (Err(_), _) | (Ok(_), None) => unopened.push(number),
                (Ok((bytes, modified)), Some(known)) => match self.bytes_of(&known) {
                    Ok(before) if before == bytes && known.modified == modified => same += 1,
                    Ok(_) => printed.fail(format!("file {number} is not as it was")),
                    Err(_) => printed.fail(format!("file {number} could not be compared")),
                },
            }
        }
        printed.line(&format!("Files as they were before: {same}"));
        for (files, what) in [(gone, "is gone"), (unopened, "could not be opened")] {
            for number in files {
                printed.line(&format!("  file {number} {what}"));
            }
        }
    }
}

/// A sidecar's bytes and date. Everybody else can read, write and delete it meanwhile.
fn read_only(path: &Path) -> io::Result<(Vec<u8>, Option<SystemTime>)> {
    let mut file = File::open(path)?;
    let modified = file.metadata()?.modified().ok();
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok((bytes, modified))
}

// ---- The copies ----

/// A temporary folder, which is removed also after a panic.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> io::Result<Self> {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let number = COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("pw-sidecars-{name}-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        match fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => fs::create_dir(&folder)?,
        }
        Ok(Self(folder))
    }

    /// A new copy of the sidecar beside a new stand-in, in a folder of their own.
    fn copy(&self, sidecar: &Sidecar, bytes: &[u8]) -> io::Result<Copied> {
        // A name that was not used before: Windows can hold a removed folder's name for a while.
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let number = COUNTER.fetch_add(1, Ordering::Relaxed);
        let folder = self.0.join(format!("copy-{number}"));
        fs::create_dir(&folder)?;
        let copied = Copied {
            raw: folder.join(&sidecar.raw),
            sidecar: folder.join(sidecar.name()),
            journal: folder.join("journal"),
            folder,
        };
        fs::write(&copied.raw, STAND_IN)?;
        fs::write(&copied.sidecar, bytes)?;
        Ok(copied)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Removed when it has been read.
struct Copied {
    folder: PathBuf,
    raw: PathBuf,
    sidecar: PathBuf,
    journal: PathBuf,
}

impl Drop for Copied {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Why a run cannot go on, without the error's text, which has a path in it.
fn stopped(error: io::Error) -> String {
    format!(
        "the temporary folder could not be used: {}",
        kind(error.kind())
    )
}

// ---- ExifTool ----

/// The metadata backend, and another ExifTool that reads the results. One that has stopped is started
/// again.
#[derive(Default)]
struct Tools {
    backend: Option<Box<dyn MetadataBackend>>,
    reader: Option<ExifTool>,
}

/// The program's own error can have a path in it.
fn no_exiftool(_: Error) -> String {
    "ExifTool is required, on PATH or via PW_EXIFTOOL_PL (see docs/TESTING.md)".to_owned()
}

impl Tools {
    fn backend(&mut self) -> Result<&mut dyn MetadataBackend, String> {
        if self.backend.as_ref().is_none_or(|tool| tool.is_broken()) {
            let factory = match std::env::var("PW_EXIFTOOL_PL") {
                Ok(script) => ExifToolFactory::new("perl", &[&script]),
                Err(_) => ExifToolFactory::shipped(),
            };
            let mut backend = factory.start().map_err(no_exiftool)?;
            backend.version().map_err(no_exiftool)?;
            self.backend = Some(backend);
        }
        match &mut self.backend {
            Some(backend) => Ok(&mut **backend),
            None => Err("ExifTool was not started".to_owned()),
        }
    }

    /// Everything that ExifTool reads in the file's XMP, and whether it has a warning or an error;
    /// `None` when it reads nothing.
    fn read(&mut self, file: &Path) -> Result<Option<Map<String, Json>>, String> {
        if self.reader.as_ref().is_none_or(ExifTool::is_broken) {
            let started = match std::env::var("PW_EXIFTOOL_PL") {
                Ok(script) => ExifTool::start_with("perl", &[&script]),
                Err(_) => ExifTool::start(),
            };
            self.reader = Some(started.map_err(no_exiftool)?);
        }
        let Some(reader) = &mut self.reader else {
            return Err("ExifTool was not started".to_owned());
        };
        // As the app reads them.
        let options = "-j -n -b -struct -api structformat=jsonq -G1 -XMP:all \
                       -ExifTool:Warning -ExifTool:Error";
        let mut args: Vec<_> = options.split(' ').map(str::to_owned).collect();
        args.push(file.to_string_lossy().into_owned());
        let Ok(answer) = reader.execute(&args) else {
            return Ok(None);
        };
        // Its messages follow the answer, or the next one's.
        let json = answer.split("--- stderr ---").next().unwrap_or_default();
        let objects = serde_json::from_str::<Vec<Map<String, Json>>>(json);
        let object = objects.ok().and_then(|objects| objects.into_iter().next());
        Ok(object.map(|mut object| {
            object.retain(|name, _| name != "SourceFile" && !name.starts_with("XMP-x:"));
            object
        }))
    }
}

// ---- Names and kinds ----

/// The name of a reason or an error that holds no text: what can be copied has no `String` in it.
fn kind(reason: impl Copy + Debug) -> String {
    format!("{reason:?}")
}

/// A name from a file, short and on one line.
fn short(name: &str) -> String {
    let plain = name.chars().filter(|letter| !letter.is_control());
    plain.take(60).collect()
}

/// The program in `x:xmptk`, without its version and date: `Adobe XMP Core 5.6-c140 79.160451, …` is
/// `Adobe XMP Core`. A program that is named after the version is another: `XMP Core 4.4.0-Exiv2`.
fn program_name(text: &str) -> String {
    let is_digit = |letter: Option<char>| letter.is_some_and(|letter| letter.is_ascii_digit());
    let mut name = Vec::new();
    for word in text.split_whitespace() {
        let after_v = word.trim_start_matches(['v', 'V', '(']);
        if is_digit(after_v.chars().next()) {
            let after = word.split_once('-').map_or("", |(_, after)| after);
            let letters = after.chars().take_while(|letter| letter.is_alphabetic());
            if letters.count() >= 3 {
                name.push(after.trim_end_matches([',', ')']));
            }
            break;
        }
        let version = word
            .match_indices(['-', '/', '_'])
            .find(|(at, _)| *at > 0 && is_digit(word[at + 1..].chars().next()));
        if let Some((at, _)) = version {
            name.push(&word[..at]);
            break;
        }
        name.push(word);
    }
    let name = short(name.join(" ").trim_end_matches([',', ' ']));
    if name.is_empty() {
        "(a program without a name)".to_owned()
    } else {
        name
    }
}

/// What is looked for in a sidecar's text itself, since the engine gives nothing of one it refuses.
#[derive(Debug, Default, PartialEq, Eq)]
struct InText {
    program: Option<String>,
    has_empty_about: bool,
    has_other_about: bool,
    has_other_dc: bool,
}

impl InText {
    fn of(bytes: &[u8]) -> Self {
        let mut found = Self::default();
        let mut is_root_seen = false;
        each_tag(&text_of(bytes), |around, name, attributes| {
            let value = |wanted: &str| {
                let mut attributes = attributes.iter();
                attributes.find_map(|(name, value)| (*name == wanted).then_some(*value))
            };
            let (prefix, local) = name.split_once(':').unwrap_or(("", name));
            if local == "xmpmeta" && !is_root_seen {
                is_root_seen = true;
                found.program = value(&format!("{prefix}:xmptk")).map(program_name);
            }
            if local == "Description" && around.is_some_and(|around| local_name(around) == "RDF") {
                // None at all is the same as an empty one.
                match value(&format!("{prefix}:about")) {
                    None | Some("") => found.has_empty_about = true,
                    Some(_) => found.has_other_about = true,
                }
            }
            found.has_other_dc |= attributes
                .iter()
                .any(|(name, value)| name.starts_with("xmlns") && *value == OTHER_DC);
        });
        found
    }

    fn program(&self) -> String {
        let program = self.program.clone();
        program.unwrap_or_else(|| "(no program is named)".to_owned())
    }
}

fn local_name(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, local)| local)
}

/// The bytes as text, in UTF-8 or UTF-16. What is wrong in them is replaced.
fn text_of(bytes: &[u8]) -> String {
    let utf16 = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<_> = bytes.as_chunks::<2>().0.iter().copied().map(unit).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [b'<', 0, ..] => utf16(bytes, u16::from_le_bytes),
        [0, b'<', ..] => utf16(bytes, u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Gives every start tag of a text that need not be well-formed: the name of the element around it,
/// its own name and its attributes.
fn each_tag<'a>(text: &'a str, mut give: impl FnMut(Option<&str>, &str, &[(&'a str, &'a str)])) {
    fn after<'a>(text: &'a str, end: &str) -> &'a str {
        text.split_once(end).map_or("", |(_, rest)| rest)
    }
    let mut around: Vec<&str> = Vec::new();
    let mut rest = text;
    while let Some((_, tag)) = rest.split_once('<') {
        if tag.starts_with("!--") {
            rest = after(tag, "-->");
            continue;
        }
        if tag.starts_with("![CDATA[") {
            rest = after(tag, "]]>");
            continue;
        }
        if tag.starts_with('?') {
            rest = after(tag, "?>");
            continue;
        }
        if tag.starts_with('/') {
            around.pop();
        }
        if tag.starts_with(['/', '!']) {
            rest = after(tag, ">");
            continue;
        }
        let end = tag.find(|letter: char| letter.is_whitespace() || "/>".contains(letter));
        let (name, mut inside) = tag.split_at(end.unwrap_or(tag.len()));
        let mut attributes = Vec::new();
        loop {
            inside = inside.trim_start();
            let Some((attribute, value)) =
                inside.find(['=', '<', '>']).map(|at| inside.split_at(at))
            else {
                break;
            };
            // Else the tag ends here, or is wrong.
            let Some(value) = value.strip_prefix('=').map(str::trim_start) else {
                break;
            };
            let Some(quote) = value.chars().next().filter(|first| "'\"".contains(*first)) else {
                break;
            };
            let Some((value, next)) = value[1..].split_once(quote) else {
                break;
            };
            attributes.push((attribute.trim_end(), value));
            inside = next;
        }
        give(around.last().copied(), name, &attributes);
        let (left, next) = inside.split_once('>').unwrap_or((inside, ""));
        if !left.ends_with('/') {
            around.push(name);
        }
        rest = next;
    }
}

/// A property as the property table names it, or as the file does.
fn property_name(build: &SidecarBuild, property: &Property) -> String {
    let address = build.address(property.name);
    let known = NAMESPACES.iter().find(|(_, known)| *known == address);
    if let Some((prefix, _)) = known {
        return format!("{prefix}:{}", short(build.local_name(property.name)));
    }
    let name = match property.written {
        Written::Element(element) => element.name(),
        Written::Attribute(attribute) => attribute.name(),
    };
    short(build.part(name).unwrap_or_default())
}

/// The reasons of one refusal, each once.
fn refusal_kinds(refusal: &RefusalReason) -> BTreeSet<String> {
    let one = |kind: &str| BTreeSet::from([kind.to_owned()]);
    match refusal {
        RefusalReason::NotInSidecar => one("NotInSidecar"),
        RefusalReason::TooLarge(_) => one("TooLarge"),
        RefusalReason::Unknown(refusal) => one(&kind(*refusal)),
        RefusalReason::ByExifTool(reasons) if reasons.is_empty() => one("NotForSidecar"),
        RefusalReason::ByExifTool(reasons) => reasons
            .iter()
            .map(|reason| match reason {
                CannotBeWritten::NotGiven(not_given) => {
                    format!("{}: {}", not_given.property, kind(not_given.reason))
                }
                CannotBeWritten::Refused(ChangeError::Property { property, reason }) => {
                    format!("{}: {}", short(property), kind(*reason))
                }
                CannotBeWritten::Refused(ChangeError::Check(fault)) => {
                    format!("Check: {}", kind(*fault))
                }
            })
            .collect(),
        RefusalReason::NotFound(_) => one("NotFound"),
        RefusalReason::Panicked(_) => one("Panicked"),
        RefusalReason::Copy(_) => one("Copy"),
    }
}

fn read_error_kind(error: &Error) -> &'static str {
    match error {
        Error::Io(_) => "the file could not be read",
        Error::ExifTool(_) => "ExifTool could not read it",
        Error::Unsupported(_) => "not supported",
    }
}

fn error_kind(error: &EditError) -> String {
    let kind = match error {
        EditError::Unsupported(_) => "not supported",
        EditError::Read(error) => read_error_kind(error),
        EditError::Value(_) => "the value was not accepted",
        EditError::Plan(_) => "the write could not be planned",
        EditError::Template(_) => "the template could not be applied",
        EditError::Variable(_) => "a variable could not be filled",
        EditError::CaptureTimeChanged => "the capture time has changed",
        EditError::Write(error) => {
            let meanwhile = error.meanwhile.map(kind);
            let locked = error.locked.then(|| "Locked".to_owned());
            let more = meanwhile.or(locked).map(|more| format!(", {more}"));
            return format!("{}{}", kind(error.stage), more.unwrap_or_default());
        }
    };
    kind.to_owned()
}

fn add(numbers: &mut BTreeMap<String, usize>, name: String) {
    *numbers.entry(name).or_default() += 1;
}

// ---- The count ----

/// Counts what there is in the sidecars of a folder. `engine` is [`SidecarBuild::read`].
fn count(
    root: &Path,
    show: Show,
    engine: &dyn Fn(&[u8]) -> Result<SidecarBuild, Refusal>,
) -> Result<Printed, String> {
    let mut printed = Printed::default();
    let sidecars = sidecars_in(root, show, &mut printed)?;
    let scratch = Scratch::new("count").map_err(stopped)?;
    let mut before = Before::new(&scratch).map_err(stopped)?;
    let counted = quietly(|| {
        let mut counted = Counted::default();
        let mut tools = Tools::default();
        for sidecar in &sidecars {
            let Some(bytes) = before.take(sidecar).map_err(stopped)? else {
                counted.unopened += 1;
                continue;
            };
            counted.add_built(&bytes, engine);
            let Ok(copied) = scratch.copy(sidecar, &bytes) else {
                add(&mut counted.unread, "the copy could not be made".to_owned());
                continue;
            };
            let fallback = EditOptions::default().fallback;
            match tools.backend()?.read_metadata(&copied.raw, fallback) {
                Ok(read) => counted.add_details(&read.reconciled.metadata),
                Err(error) => add(&mut counted.unread, read_error_kind(&error).to_owned()),
            }
        }
        Ok::<_, String>(counted)
    });
    print_stopped(counted, &mut printed, |counted, printed| {
        counted.print(printed);
    });
    before.compare(&sidecars, &mut printed);
    Ok(printed)
}

/// Prints what came of the work, or that it stopped.
fn print_stopped<T>(
    worked: Result<Result<T, String>, u32>,
    printed: &mut Printed,
    print: impl FnOnce(T, &mut Printed),
) {
    match worked {
        Ok(Ok(done)) => print(done, printed),
        Ok(Err(stopped)) => printed.fail(stopped),
        Err(line) => printed.fail(format!("a panic stopped the work, at line {line}")),
    }
}

#[derive(Debug, Default)]
struct Counted {
    unopened: usize,
    programs: BTreeMap<String, usize>,
    refused: BTreeMap<String, usize>,
    unchangeable: BTreeMap<String, usize>,
    /// Of those refused for [`Refusal::DifferentAbout`].
    with_empty_about: usize,
    with_other_dc: usize,
    /// Those whose metadata could not be read.
    unread: BTreeMap<String, usize>,
    with_unknown: usize,
    with_unreadable: usize,
    with_either: usize,
    details: BTreeMap<String, usize>,
}

impl Counted {
    fn add_built(&mut self, bytes: &[u8], engine: &dyn Fn(&[u8]) -> Result<SidecarBuild, Refusal>) {
        let in_text = InText::of(bytes);
        add(&mut self.programs, in_text.program());
        self.with_other_dc += usize::from(in_text.has_other_dc);
        let refusal = match catch_unwind(AssertUnwindSafe(|| engine(bytes))) {
            Ok(Ok(build)) => {
                for property in build.properties() {
                    if let Err(reason) = &property.value {
                        let name = property_name(&build, property);
                        add(&mut self.unchangeable, format!("{name}, {}", kind(*reason)));
                    }
                }
                return;
            }
            Ok(Err(refusal)) => refusal,
            Err(_) => return add(&mut self.refused, "a panic".to_owned()),
        };
        add(&mut self.refused, kind(refusal));
        if refusal == Refusal::DifferentAbout {
            let has_both = in_text.has_empty_about && in_text.has_other_about;
            self.with_empty_about += usize::from(has_both);
        }
    }

    /// The details of Q-E33, each once for a file.
    fn add_details(&mut self, metadata: &Metadata) {
        let mut found = Details::default();
        for property in WITH_DETAILS {
            let Some(read) = metadata.entries_read(property) else {
                continue;
            };
            let count = found.unknown.len() + found.unreadable.len();
            found.add(local_name(property), &read.entries);
            if read.is_refused && count == found.unknown.len() + found.unreadable.len() {
                let whole = format!("{}, all of it", local_name(property));
                found.unreadable.insert(whole);
            }
        }
        self.with_unknown += usize::from(!found.unknown.is_empty());
        self.with_unreadable += usize::from(!found.unreadable.is_empty());
        self.with_either += usize::from(!(found.unknown.is_empty() && found.unreadable.is_empty()));
        for name in found.unknown {
            add(&mut self.details, format!("{name}, not known"));
        }
        for name in found.unreadable {
            add(&mut self.details, format!("{name}, known but not readable"));
        }
    }

    fn print(&self, printed: &mut Printed) {
        printed.line(&format!(
            "Sidecars that could not be opened: {}",
            self.unopened
        ));
        printed.list("Programs:", &self.programs);
        printed.list(
            &format!(
                "Refused by RawStride: {}",
                self.refused.values().sum::<usize>()
            ),
            &self.refused,
        );
        printed.line(&format!(
            "Of those with DifferentAbout, with one rdf:about that is empty and one that is not: {}",
            self.with_empty_about
        ));
        printed.line(&format!(
            "With the address {OTHER_DC}: {}",
            self.with_other_dc
        ));
        printed.list(
            "Properties found but not changed by RawStride:",
            &self.unchangeable,
        );
        printed.list("Not read by ExifTool:", &self.unread);
        printed.line("In a place, a person, an artwork or Creator's Contact Info:");
        printed.line(&format!(
            "  files with a detail RawStride does not know: {}",
            self.with_unknown
        ));
        printed.line(&format!(
            "  files with a known field it could not read: {}",
            self.with_unreadable
        ));
        printed.line(&format!("  files with either: {}", self.with_either));
        printed.list("Each such detail, and its number of files:", &self.details);
    }
}

#[derive(Debug, Default)]
struct Details {
    unknown: BTreeSet<String>,
    unreadable: BTreeSet<String>,
}

impl Details {
    fn add(&mut self, place: &str, entries: &[EntryRead]) {
        for entry in entries {
            for (name, _) in &entry.unknown {
                let name = match name.as_str() {
                    "" => "(a text instead of an entry)".to_owned(),
                    name => short(name),
                };
                self.unknown.insert(format!("{place}/{name}"));
            }
            for (field, json) in &entry.empty {
                // Of a list inside the entry its own entries say what is in it.
                let is_list = entry.lists.iter().any(|(list, _)| list == field);
                if !is_list && !is_empty(json) {
                    let name = local_name(field);
                    self.unreadable.insert(format!("{place}/{name}"));
                }
            }
            for (field, entries) in &entry.lists {
                self.add(&format!("{place}/{}", local_name(field)), entries);
            }
        }
    }
}

/// Whether there is nothing but blank texts.
fn is_empty(json: &Json) -> bool {
    match json {
        Json::Null => true,
        Json::String(text) => is_blank(text),
        Json::Array(items) => items.iter().all(is_empty),
        Json::Object(fields) => fields.values().all(is_empty),
        Json::Bool(_) | Json::Number(_) => false,
    }
}

// ---- The writes ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Write {
    Rating,
    Rotation,
    CaptureTime,
    Texts,
    Place,
    Position,
    Template,
}

impl Write {
    const ALL: [Self; 7] = [
        Self::Rating,
        Self::Rotation,
        Self::CaptureTime,
        Self::Texts,
        Self::Place,
        Self::Position,
        Self::Template,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Rating => "rating and label",
            Self::Rotation => "rotation",
            Self::CaptureTime => "capture time",
            Self::Texts => "title, creator and keywords",
            Self::Place => "a text in the first place",
            Self::Position => "position",
            Self::Template => "template",
        }
    }

    /// The change that is made of what a sidecar has now, which is always another value than it has;
    /// `None` when it does not have what would be changed.
    fn of(self, now: &Now) -> Option<Asked> {
        Some(match self {
            Self::Rating => {
                let stars = if now.rating.stars == Some(4) { 3 } else { 4 };
                let is_green = now.rating.label.as_deref() == Some("Green");
                Asked::Rating(RatingChange::of_both(Rating {
                    stars: Some(stars),
                    label: Some(if is_green { "Blue" } else { "Green" }.to_owned()),
                }))
            }
            Self::Rotation => Asked::Rotation(if now.orientation == Some(8) { 6 } else { 8 }),
            Self::CaptureTime => Asked::CaptureTime(CaptureTimeChange {
                expected: now.capture_time.clone()?,
                shift_seconds: 90,
                zone_minutes: None,
            }),
            Self::Texts => Asked::Edits(text_edits(&now.metadata)),
            Self::Place => Asked::Edits(vec![place_edit(&now.metadata)?]),
            Self::Position => {
                let latitude = now.metadata.position().map(|now| now.latitude.as_str());
                let is_north = latitude.is_some_and(|latitude| latitude.starts_with("59.5"));
                Asked::Edits(vec![Edit::Position {
                    position: Some(PositionEdit {
                        latitude: if is_north { "-33.25" } else { "59.5" }.to_owned(),
                        longitude: "18.123456".to_owned(),
                        altitude: Some("28.5".to_owned()),
                    }),
                    keep_other: false,
                }])
            }
            Self::Template => Asked::Template(TemplateFile::new(
                vec![(
                    "photoshop:Headline".to_owned(),
                    Value::Text("RawStride test headline".to_owned()),
                )],
                Vec::new(),
            )),
        })
    }
}

enum Asked {
    Rating(RatingChange),
    Rotation(u16),
    CaptureTime(CaptureTimeChange),
    Edits(Vec<Edit>),
    Template(TemplateFile),
}

/// What a sidecar has before the write. Nothing for what could not be read.
#[derive(Default)]
struct Now {
    rating: Rating,
    orientation: Option<u16>,
    capture_time: Option<String>,
    metadata: Metadata,
}

impl Now {
    fn read(backend: &mut dyn MetadataBackend, raw: &Path) -> Self {
        let raws = [raw.to_path_buf()];
        let mut values = backend.read_folder_values(&raws).unwrap_or_default();
        let read = backend.read_metadata(raw, EditOptions::default().fallback);
        Self {
            rating: values.ratings.remove(raw).unwrap_or_default(),
            orientation: values.orientations.remove(raw),
            capture_time: values.capture_times.remove(raw),
            metadata: read.map_or_else(|_| Metadata::new(), |read| read.reconciled.metadata),
        }
    }
}

/// The edits as the metadata window sends them: what the user left as it was is escaped, and a list
/// goes with its entries as they were read.
fn text_edits(metadata: &Metadata) -> Vec<Edit> {
    let value = |property| metadata.get(property).map(|stored| &stored.value);
    let list = |property| match value(property) {
        Some(Value::List(entries)) => entries.clone(),
        _ => Vec::new(),
    };
    let keywords = list("dc:subject");
    let mut more: Vec<_> = keywords.iter().map(|keyword| escape(keyword)).collect();
    more.push("RawStride test keyword".to_owned());
    vec![
        Edit::Set {
            property: "dc:title".to_owned(),
            field: None,
            value: Value::LangAlt(with_text(value("dc:title"), "RawStride test title")),
        },
        Edit::ChangedList {
            property: "dc:creator".to_owned(),
            read: list("dc:creator"),
            wanted: vec!["RawStride Test".to_owned()],
        },
        Edit::ChangedList {
            property: "dc:subject".to_owned(),
            read: keywords,
            wanted: more,
        },
    ]
}

/// The languages of the old text, with another text in the one that is shown.
fn with_text(old: Option<&Value>, text: &str) -> LangAlt {
    let mut texts = match old.map(escaped) {
        Some(Value::LangAlt(texts)) => texts,
        _ => LangAlt::default(),
    };
    if texts.set_default(text).is_err() {
        texts = LangAlt::from_entries(vec![("x-default".to_owned(), text.to_owned())]);
    }
    texts
}

fn escaped(value: &Value) -> Value {
    match value {
        Value::Text(text) => Value::Text(escape(text)),
        Value::LangAlt(texts) => {
            let texts = texts.entries().iter();
            let texts = texts.map(|(language, text)| (language.clone(), escape(text)));
            Value::LangAlt(LangAlt::from_entries(texts.collect()))
        }
        Value::List(entries) => Value::List(entries.iter().map(|entry| escape(entry)).collect()),
        other => other.clone(),
    }
}

fn escaped_place(place: &StructValue) -> StructValue {
    let fields = place.fields.iter();
    let fields = fields.map(|(id, value)| (id.clone(), escaped(value)));
    StructValue {
        fields: fields.collect(),
    }
}

/// A text changed in the first place, in Location Created when that has a text and else in Location
/// Shown, with the entries' numbers ([`ListSource`]).
fn place_edit(metadata: &Metadata) -> Option<Edit> {
    [CREATED, SHOWN].into_iter().find_map(|property| {
        if metadata.entries_read(property)?.is_refused {
            return None;
        }
        let Value::StructList(places) = &metadata.get(property)?.value else {
            return None;
        };
        let fields = &places.first()?.fields;
        let (at, old) = PLACE_TEXTS.iter().find_map(|text| {
            let at = fields.iter().position(|(id, _)| id == text)?;
            Some((at, &fields.get(at)?.1))
        })?;
        let text = "RawStride test place";
        let new = match old {
            Value::LangAlt(_) => Value::LangAlt(with_text(Some(old), text)),
            _ => Value::Text(text.to_owned()),
        };
        let mut places: Vec<_> = places.iter().map(escaped_place).collect();
        places.first_mut()?.fields.get_mut(at)?.1 = new;
        let (source, numbers) = ListSource::new(metadata.list_origin(property));
        let numbers = numbers.into_iter().chain(std::iter::repeat(None));
        let rows = numbers.zip(places.into_iter().map(Some));
        // The first place still has the image's position, as it was read.
        Some(source.edit(property, rows, |_| {}))
    })
}

// ---- The comparison ----

/// Called after each write, before its result is read: the sidecar's number, the kind of write, who
/// was to make it, and the file.
type AfterWrite<'a> = &'a dyn Fn(usize, Write, SidecarWriter, &Path);

/// Lets both writers write copies of the folder's sidecars, and compares the results.
fn compare(root: &Path, show: Show, after_write: AfterWrite<'_>) -> Result<Printed, String> {
    let mut printed = Printed::default();
    let sidecars = sidecars_in(root, show, &mut printed)?;
    let scratch = Scratch::new("compare").map_err(stopped)?;
    let mut before = Before::new(&scratch).map_err(stopped)?;
    let compared = quietly(|| {
        let mut programs = Vec::new();
        for (index, sidecar) in sidecars.iter().enumerate() {
            if let Some(bytes) = before.take(sidecar).map_err(stopped)? {
                programs.push((index, InText::of(&bytes).program()));
            }
        }
        let chosen = evenly_chosen(&programs, MOST_COMPARED);
        let mut compared = Compared {
            show,
            chosen: chosen.len(),
            left_out: programs.len() - chosen.len(),
            unopened: sidecars.len() - programs.len(),
            ..Compared::default()
        };
        let mut tools = Tools::default();
        for sidecar in chosen.iter().filter_map(|index| sidecars.get(*index)) {
            // The bytes from the first reading, whatever has become of the file.
            let Some(known) = before.known.remove(&sidecar.number) else {
                continue;
            };
            let bytes = before.bytes_of(&known).map_err(stopped)?;
            before.known.insert(sidecar.number, known);
            let Ok(copied) = scratch.copy(sidecar, &bytes) else {
                compared.uncopied += 1;
                continue;
            };
            let now = Now::read(tools.backend()?, &copied.raw);
            for write in Write::ALL {
                let Some(asked) = write.of(&now) else {
                    continue;
                };
                let mut written = |writer| {
                    let copied = scratch.copy(sidecar, &bytes).map_err(stopped)?;
                    let mut written = Outcome::of(tools.backend()?, writer, &asked, &copied)?;
                    after_write(sidecar.number, write, writer, &copied.sidecar);
                    written.found = tools.read(&copied.sidecar)?;
                    Ok::<_, String>(written)
                };
                let exiftool = written(SidecarWriter::ExifTool)?;
                let rawstride = written(SidecarWriter::RawStride)?;
                compared.add(sidecar.number, write, &exiftool, &rawstride);
            }
        }
        Ok::<_, String>(compared)
    });
    print_stopped(compared, &mut printed, |compared, printed| {
        compared.print(printed);
    });
    before.compare(&sidecars, &mut printed);
    Ok(printed)
}

/// At most `most` of these, shared as evenly as can be between the programs and spread over each
/// one's files. The same ones each time, in the order given.
fn evenly_chosen(programs: &[(usize, String)], most: usize) -> Vec<usize> {
    let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, program) in programs {
        groups.entry(program).or_default().push(*index);
    }
    let mut shares = vec![0; groups.len()];
    let mut left = most.min(programs.len());
    while left > 0 {
        for (share, group) in shares.iter_mut().zip(groups.values()) {
            if left > 0 && *share < group.len() {
                *share += 1;
                left -= 1;
            }
        }
    }
    let mut chosen: Vec<_> = groups
        .values()
        .zip(shares)
        .flat_map(|(group, share)| (0..share).map(move |at| group[at * group.len() / share]))
        .collect();
    chosen.sort_unstable();
    chosen
}

/// One write of one copy.
struct Outcome {
    /// What the write said that it did, or why it failed.
    answer: Result<&'static str, EditError>,
    note: Option<WriteNote>,
    time: Duration,
    is_raw_changed: bool,
    /// What ExifTool reads in the sidecar afterwards.
    found: Option<Map<String, Json>>,
}

const WRITTEN: &str = "written";

impl Outcome {
    fn of(
        backend: &mut dyn MetadataBackend,
        writer: SidecarWriter,
        asked: &Asked,
        copied: &Copied,
    ) -> Result<Self, String> {
        let options = &EditOptions {
            writer,
            ..EditOptions::default()
        };
        let journal = Journal::open(&copied.journal);
        let journal = &journal.map_err(|_| "the journal could not be made".to_owned())?;
        let (raw, checks) = (&copied.raw, &NoImageCheck);
        let report = |report| match report {
            WriteReport::Written { .. } => WRITTEN,
            WriteReport::WrittenAndKept { .. } => "written, and another version kept",
            WriteReport::Unchanged => "nothing to change",
        };
        let start = Instant::now();
        let answer = match asked {
            Asked::Rating(change) => backend
                .write_rating_safely(raw, change, options, checks, journal)
                .map(report),
            Asked::Rotation(orientation) => backend
                .write_orientation_safely(raw, *orientation, options, checks, journal)
                .map(report),
            Asked::CaptureTime(change) => backend
                .write_capture_time_safely(raw, change, options, checks, journal)
                .map(|report| match report {
                    CaptureTimeReport::Written { .. } => WRITTEN,
                    CaptureTimeReport::WrittenAndKept { .. } => "written, and another version kept",
                    CaptureTimeReport::Unchanged => "nothing to change",
                    CaptureTimeReport::NoCaptureTime => "no capture time",
                    CaptureTimeReport::Changed { .. } => "another capture time",
                    CaptureTimeReport::OutOfRange => "out of range",
                }),
            Asked::Edits(edits) => backend
                .write_edits_safely(raw, edits, options, checks, journal)
                .map(|done| report(done.report)),
            Asked::Template(template) => backend
                .apply_template_file_safely(raw, template, options, checks, journal)
                .map(|done| report(done.report)),
        };
        Ok(Self {
            answer,
            note: backend.take_write_note(),
            time: start.elapsed(),
            is_raw_changed: !matches!(fs::read(raw), Ok(bytes) if bytes == STAND_IN),
            found: None,
        })
    }
}

/// What came of all the writes.
#[derive(Default)]
struct Compared {
    show: Show,
    chosen: usize,
    left_out: usize,
    unopened: usize,
    uncopied: usize,
    /// The pairs of results that were compared, by the kind of write.
    pairs: BTreeMap<Write, usize>,
    /// A line for each.
    differences: Vec<String>,
    white_space: Vec<String>,
    /// What RawStride kept and ExifTool lost.
    kept: BTreeMap<String, usize>,
    /// The reasons for which RawStride did not make a write, and ExifTool did.
    refused: BTreeMap<String, usize>,
    refused_writes: usize,
    /// Refused, and ExifTool had nothing to write either.
    refused_unwritten: usize,
    left: BTreeMap<String, usize>,
    left_lists: usize,
    /// The writes that failed with both, and with ExifTool alone.
    failed: BTreeMap<String, usize>,
    by_exiftool: Vec<Duration>,
    by_rawstride: Vec<Duration>,
    after_refusal: Vec<Duration>,
    failures: Vec<String>,
}

impl Compared {
    fn add(&mut self, number: usize, write: Write, exiftool: &Outcome, rawstride: &Outcome) {
        let what = format!("file {number}, {}", write.name());
        for (outcome, writer) in [(exiftool, "ExifTool"), (rawstride, "RawStride")] {
            if outcome.is_raw_changed {
                let failure = format!("{what}: the stand-in RAW changed when {writer} wrote");
                self.failures.push(failure);
            }
        }
        if matches!(exiftool.answer, Ok(WRITTEN)) {
            self.by_exiftool.push(exiftool.time);
        }
        if let Some(note) = &rawstride.note {
            self.add_note(note, rawstride.time);
        }
        match (&exiftool.answer, &rawstride.answer) {
            (Ok(theirs), Ok(ours)) => {
                if ours != theirs {
                    self.differences
                        .push(format!("{what}: ExifTool: {theirs}, RawStride: {ours}"));
                }
                self.add_results(&what, write, exiftool, rawstride);
            }
            (Ok(_), Err(error)) => self.failures.push(format!(
                "{what}: failed with RawStride ({}), and not with ExifTool",
                error_kind(error)
            )),
            (Err(error), Ok(_)) => add(
                &mut self.failed,
                format!("with ExifTool alone, {}", error_kind(error)),
            ),
            (Err(theirs), Err(ours)) => {
                let (theirs, ours) = (error_kind(theirs), error_kind(ours));
                add(
                    &mut self.failed,
                    format!("with both, ExifTool: {theirs}, RawStride: {ours}"),
                );
            }
        }
    }

    fn add_note(&mut self, note: &WriteNote, time: Duration) {
        if let Some(refusal) = &note.refusal {
            for reason in refusal_kinds(refusal) {
                add(&mut self.refused, reason);
            }
            if note.writer.is_some() {
                self.refused_writes += 1;
                self.after_refusal.push(time);
            } else {
                self.refused_unwritten += 1;
            }
        } else if note.writer == Some(SidecarWriter::RawStride) {
            self.by_rawstride.push(time);
        }
        for list in &note.report.left {
            let field = list.field.map(|field| format!("/{}", local_name(field)));
            let field = field.unwrap_or_default();
            let reason = kind(list.reason);
            add(
                &mut self.left,
                format!("{}{field}, {reason}", list.property),
            );
            self.left_lists += 1;
        }
    }

    fn add_results(&mut self, what: &str, write: Write, exiftool: &Outcome, rawstride: &Outcome) {
        let (theirs, ours) = match (&exiftool.found, &rawstride.found) {
            (Some(theirs), Some(ours)) => (theirs, ours),
            (None, None) => return add(&mut self.failed, "neither result can be read".to_owned()),
            (theirs, _) => {
                let who = if theirs.is_none() {
                    "ExifTool"
                } else {
                    "RawStride"
                };
                let line = format!("{what}: the result by {who} cannot be read");
                return self.differences.push(line);
            }
        };
        *self.pairs.entry(write).or_default() += 1;
        let mut found = Vec::new();
        differences_in(ours, theirs, &mut Vec::new(), &mut found);
        for difference in found {
            let name = difference.name();
            if rawstride
                .note
                .as_ref()
                .is_some_and(|note| difference.is_kept(note))
            {
                add(&mut self.kept, name);
                continue;
            }
            let how = match difference.how() {
                How::OnlyRawStride => "only RawStride has it",
                How::OnlyExifTool => "only ExifTool has it",
                How::Values => "the values differ",
                How::WhiteSpace => "the white space differs",
            };
            let mut line = format!("{what}: {name}: {how}");
            if rawstride
                .note
                .as_ref()
                .is_some_and(|note| note.refusal.is_some())
            {
                line.push_str(" (after RawStride's refusal)");
            }
            if self.show == Show::Values {
                let text = |json: Option<&Json>| json.map_or("-".to_owned(), Json::to_string);
                let (theirs, ours) = (text(difference.theirs), text(difference.ours));
                line.push_str(&format!("; ExifTool: {theirs}; RawStride: {ours}"));
            }
            match difference.how() {
                How::WhiteSpace => self.white_space.push(line),
                _ => self.differences.push(line),
            }
        }
    }

    fn print(self, printed: &mut Printed) {
        printed.line(&format!("Sidecars taken: {}", self.chosen));
        printed.line(&format!(
            "Left out, over {MOST_COMPARED}: {}",
            self.left_out
        ));
        printed.line(&format!("Could not be opened: {}", self.unopened));
        printed.line(&format!("Could not be copied: {}", self.uncopied));
        let pairs = self.pairs.iter();
        let pairs = pairs.map(|(write, count)| (write.name().to_owned(), *count));
        printed.list("Writes compared:", &pairs.collect());
        for (heading, lines) in [
            ("Differences", &self.differences),
            ("Texts that differ only in white space", &self.white_space),
        ] {
            printed.line(&format!("{heading}: {}", lines.len()));
            for line in lines {
                printed.line(&format!("  {line}"));
            }
        }
        printed.list(
            "Kept by RawStride and lost by ExifTool, by writes:",
            &self.kept,
        );
        printed.line(&format!(
            "Writes that RawStride refused and ExifTool made: {}",
            self.refused_writes
        ));
        printed.line(&format!(
            "Refused, with nothing to write for ExifTool either: {}",
            self.refused_unwritten
        ));
        printed.list("The reasons, by writes:", &self.refused);
        printed.line(&format!("Lists left as they were: {}", self.left_lists));
        printed.list("Their properties and reasons:", &self.left);
        printed.list("Failed:", &self.failed);
        printed.line("Time of a write, the middle one and the longest:");
        for (who, times) in [
            ("by ExifTool", self.by_exiftool),
            ("by RawStride", self.by_rawstride),
            ("refused by RawStride first", self.after_refusal),
        ] {
            printed.line(&format!("  {who}: {}", middle_and_longest(times)));
        }
        if self.pairs.is_empty() {
            printed.fail("nothing was compared".to_owned());
        }
        for failure in self.failures {
            printed.fail(failure);
        }
    }
}

fn middle_and_longest(mut times: Vec<Duration>) -> String {
    times.sort_unstable();
    match (times.get(times.len() / 2), times.last()) {
        (Some(middle), Some(longest)) => format!(
            "{} ms, {} ms, of {} writes",
            middle.as_millis(),
            longest.as_millis(),
            times.len()
        ),
        _ => "no writes".to_owned(),
    }
}

/// Something that ExifTool does not read the same in the two results.
struct Difference<'a> {
    /// The property and the fields inside it, by ExifTool's names.
    path: Vec<&'a str>,
    ours: Option<&'a Json>,
    theirs: Option<&'a Json>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    OnlyRawStride,
    OnlyExifTool,
    Values,
    WhiteSpace,
}

impl Difference<'_> {
    fn name(&self) -> String {
        let names: Vec<_> = self.path.iter().map(|name| short(name)).collect();
        names.join("/")
    }

    fn how(&self) -> How {
        match (self.ours, self.theirs) {
            (_, None) => How::OnlyRawStride,
            (None, _) => How::OnlyExifTool,
            (Some(Json::String(ours)), Some(Json::String(theirs)))
                if ours.split_whitespace().eq(theirs.split_whitespace()) =>
            {
                How::WhiteSpace
            }
            _ => How::Values,
        }
    }

    /// Whether it is something that RawStride wrote, and said that it kept.
    fn is_kept(&self, note: &WriteNote) -> bool {
        let Some((property, fields)) = self.path.split_first() else {
            return false;
        };
        // ExifTool's name begins with a capital letter, and has the language after it.
        let is_named = |field: &str, name: &str| {
            let field = field.split_once('-').map_or(field, |(field, _)| field);
            let mut letters = name.chars();
            let first = letters.next().map(|first| first.to_ascii_uppercase());
            field == first.into_iter().chain(letters).collect::<String>() || field == name
        };
        note.writer == Some(SidecarWriter::RawStride)
            && self.how() == How::OnlyRawStride
            && note.report.kept.iter().any(|entry| {
                let known = properties::property(entry.property);
                known.and_then(|known| known.et_xmp) == Some(*property)
                    && entry.details.iter().any(|detail| {
                        let mut fields = fields.iter();
                        fields.any(|field| is_named(field, &detail.name))
                    })
            })
    }
}

fn differences_in<'a>(
    ours: &'a Map<String, Json>,
    theirs: &'a Map<String, Json>,
    path: &mut Vec<&'a str>,
    found: &mut Vec<Difference<'a>>,
) {
    let names: BTreeSet<_> = ours.keys().chain(theirs.keys()).collect();
    for name in names {
        path.push(name);
        differences_between(ours.get(name), theirs.get(name), path, found);
        path.pop();
    }
}

fn differences_between<'a>(
    ours: Option<&'a Json>,
    theirs: Option<&'a Json>,
    path: &mut Vec<&'a str>,
    found: &mut Vec<Difference<'a>>,
) {
    match (ours, theirs) {
        (Some(Json::Object(ours)), Some(Json::Object(theirs))) => {
            return differences_in(ours, theirs, path, found);
        }
        (Some(Json::Array(ours)), Some(Json::Array(theirs))) if ours.len() == theirs.len() => {
            for (ours, theirs) in ours.iter().zip(theirs) {
                differences_between(Some(ours), Some(theirs), path, found);
            }
            return;
        }
        _ => {}
    }
    let is_gps = path.last().is_some_and(|name| name.contains("GPS"));
    if ours != theirs && !(is_gps && are_near(ours, theirs)) {
        found.push(Difference {
            path: path.clone(),
            ours,
            theirs,
        });
    }
}

fn are_near(ours: Option<&Json>, theirs: Option<&Json>) -> bool {
    let number = |json: Option<&Json>| match json {
        Some(Json::String(text)) => text.parse::<f64>().ok(),
        Some(Json::Number(number)) => number.as_f64(),
        _ => None,
    };
    let (ours, theirs) = (number(ours), number(theirs));
    ours.zip(theirs)
        .is_some_and(|(ours, theirs)| (ours - theirs).abs() <= GPS_NEAR)
}

// ---- The made-up folder ----

/// In every value of the made-up sidecars.
const MADE_UP: &str = "Kvastkammaren";
/// In every name of the made-up files and folders.
const MADE_UP_NAME: &str = "Lövräfsa å";
const ADOBE: &str = "Adobe XMP Core 5.6-c140 79.160451, 2017/05/06-01:08:21        ";
const EXIV2: &str = "XMP Core 4.4.0-Exiv2";

/// A sidecar by `program` with a `rdf:Description` for each of `parts`: what it is about, and its
/// properties.
fn sidecar(program: &str, parts: &[(&str, &str)]) -> String {
    let mut text = format!(
        "<?xpacket begin='\u{feff}' id='W5M0MpCehiHzreSzNTczkc9d'?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"{program}\">\n \
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n"
    );
    for (about, properties) in parts {
        text.push_str(&format!(
            "  <rdf:Description rdf:about=\"{about}\"\n    \
             xmlns:Iptc4xmpExt=\"http://iptc.org/std/Iptc4xmpExt/2008-02-29/\"\n    \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n    \
             xmlns:exif=\"http://ns.adobe.com/exif/1.0/\"\n    \
             xmlns:photoshop=\"http://ns.adobe.com/photoshop/1.0/\"\n    \
             xmlns:tiff=\"http://ns.adobe.com/tiff/1.0/\"\n    \
             xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"\n    \
             xmlns:z=\"http://example.com/z/\">\n{properties}\n  </rdf:Description>\n"
        ));
    }
    text.push_str(" </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end='w'?>");
    text
}

fn bag(property: &str, entries: &[&str]) -> String {
    let entry = |entry: &&str| format!("<rdf:li rdf:parseType=\"Resource\">{entry}</rdf:li>");
    let entries: String = entries.iter().map(entry).collect();
    format!("<{property}><rdf:Bag>{entries}</rdf:Bag></{property}>")
}

fn place(more: &str) -> String {
    format!("<Iptc4xmpExt:City>{MADE_UP} {{1}}</Iptc4xmpExt:City>{more}")
}

/// Much that the writes change, and two places without anything unknown.
fn with_everything() -> String {
    format!(
        "<xmp:Rating>4</xmp:Rating><xmp:Label>Green</xmp:Label>\
         <tiff:Orientation>8</tiff:Orientation>\
         <exif:DateTimeOriginal>2026-05-17T10:20:30.25+02:00</exif:DateTimeOriginal>\
         <photoshop:DateCreated>2026-05-17T10:20:30.25+02:00</photoshop:DateCreated>\
         <exif:GPSLatitude>59,30.5N</exif:GPSLatitude><exif:GPSLongitude>18,3.25E</exif:GPSLongitude>\
         <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{MADE_UP}</rdf:li>\
         <rdf:li xml:lang=\"sv-SE\">{MADE_UP} {{}} 2</rdf:li></rdf:Alt></dc:title>\
         <dc:creator><rdf:Seq><rdf:li>{MADE_UP} 3</rdf:li></rdf:Seq></dc:creator>\
         <dc:subject><rdf:Bag><rdf:li>{MADE_UP} 4</rdf:li><rdf:li>{MADE_UP}, 5</rdf:li></rdf:Bag>\
         </dc:subject><z:Setting>{MADE_UP} 6</z:Setting>{}",
        bag(CREATED, &[&place(""), &place("")])
    )
}

fn utf16(text: &str) -> Vec<u8> {
    let units = std::iter::once(0xfeff).chain(text.encode_utf16());
    units.flat_map(u16::to_le_bytes).collect()
}

/// The made-up files, by their paths in the folder, where `#` stands for [`MADE_UP_NAME`]. The
/// sidecars are in the order of their numbers.
fn made_up_files() -> Vec<(&'static str, Vec<u8>)> {
    let seat = format!("<z:Seat>{MADE_UP} 7</z:Seat>");
    let person = format!(
        "<Iptc4xmpExt:PersonName>{MADE_UP} 8</Iptc4xmpExt:PersonName><z:Shoes>{MADE_UP} 9</z:Shoes>\
         <Iptc4xmpExt:PersonCharacteristic><rdf:Bag><rdf:li rdf:parseType=\"Resource\">\
         <Iptc4xmpExt:CvTermName>{MADE_UP} 10</Iptc4xmpExt:CvTermName><z:Since>{MADE_UP} 11</z:Since>\
         </rdf:li></rdf:Bag></Iptc4xmpExt:PersonCharacteristic>"
    );
    let artwork = format!(
        "<Iptc4xmpExt:AOSource>{MADE_UP} 12</Iptc4xmpExt:AOSource>\
         <Iptc4xmpExt:AODateCreated>{MADE_UP} 13</Iptc4xmpExt:AODateCreated>"
    );
    let several = format!(
        "{}{}<z:Note><!-- {MADE_UP} 14 -->{MADE_UP} 15</z:Note>",
        bag("Iptc4xmpExt:PersonInImageWDetails", &[&person]),
        bag("Iptc4xmpExt:ArtworkOrObject", &[&artwork]),
    );
    let title = format!(
        "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{MADE_UP} 16</rdf:li></rdf:Alt></dc:title>"
    );
    let source = format!(
        "<old:source xmlns:old=\"{OTHER_DC}\">{MADE_UP} 17</old:source>{}",
        bag(SHOWN, &[&place("")])
    );
    let uuid = format!("uuid:{MADE_UP}");
    let whole = sidecar(ADOBE, &[("", &with_everything())]);
    let cut = whole.len() / 2;
    let cut = whole.char_indices().map(|(at, _)| at).find(|at| *at >= cut);
    let cut = cut.unwrap_or_default();
    let raw = || MADE_UP.as_bytes().to_vec();
    vec![
        ("# 1.xmp", whole.clone().into_bytes()),
        ("# 1.ARW", raw()),
        // In UTF-16, with a name in capitals.
        (
            "# 2.XMP",
            utf16(&sidecar(EXIV2, &[("", &bag(CREATED, &[&place(&seat)]))])),
        ),
        ("# 2.NEF", raw()),
        ("# 3.xmp", include_bytes!("golden/raw.xmp").to_vec()),
        ("# 3.CR2", raw()),
        // Two RAW files share this one.
        ("# 4.xmp", sidecar(ADOBE, &[("", &several)]).into_bytes()),
        ("# 4.ARW", raw()),
        ("# 4.RW2", raw()),
        ("# 5.xmp", Vec::new()),
        ("# 5.ARW", raw()),
        // Beside a JPEG, beside nothing, and named after the whole RAW file.
        ("# 6.xmp", whole.clone().into_bytes()),
        ("# 6.jpg", raw()),
        ("# 7.xmp", whole.clone().into_bytes()),
        ("# 1.ARW.xmp", whole.clone().into_bytes()),
        // Refused by the engine: about two things.
        (
            "# ö/# 1.xmp",
            sidecar(ADOBE, &[("", &title), (&uuid, &source)]).into_bytes(),
        ),
        ("# ö/# 1.RAF", raw()),
        ("# ö/# 2.xmp", whole.as_bytes()[..cut].to_vec()),
        ("# ö/# 2.ARW", raw()),
        // None of the values that are changed.
        ("# ö/# 3.xmp", sidecar("Without version", &[]).into_bytes()),
        ("# ö/# 3.ARW", raw()),
        // Over one of the engine's limits.
        (
            "# ö/# 4.xmp",
            sidecar(
                ADOBE,
                &[(
                    "",
                    &format!("{}{}", "<z:In>".repeat(200), "</z:In>".repeat(200)),
                )],
            )
            .into_bytes(),
        ),
        ("# ö/# 4.ARW", raw()),
    ]
}

fn folder_with(files: &[(&str, Vec<u8>)]) -> Scratch {
    let folder = Scratch::new("made-up").unwrap();
    for (name, bytes) in files {
        let path = folder.0.join(name.replace('#', MADE_UP_NAME));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        // A date of its own, which a later write cannot have by chance.
        let date = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(date)
            .unwrap();
    }
    folder
}

/// One sidecar with much in it, and its RAW file.
fn small_folder() -> Scratch {
    folder_with(&made_up_files()[..2])
}

/// Everything in a folder: the paths, the bytes and the dates.
fn all_in(folder: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut all = BTreeMap::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let modified = fs::metadata(&path).unwrap().modified().unwrap();
                all.insert(path.clone(), (fs::read(&path).unwrap(), modified));
            }
        }
    }
    all
}

/// Nothing from the made-up files is printed, neither a value nor a name.
#[track_caller]
fn assert_nothing_shown(printed: &Printed) {
    for text in printed.failures.iter().chain([&printed.text]) {
        for made_up in [MADE_UP, MADE_UP_NAME, "pw-sidecars"] {
            assert!(!text.contains(made_up), "{text}");
        }
    }
}

#[track_caller]
fn assert_line(printed: &Printed, line: &str) {
    assert!(
        printed.text.lines().any(|printed| printed == line),
        "no line {line:?} in:\n{}",
        printed.text
    );
}

#[test]
fn the_count_of_a_made_up_folder() {
    let folder = folder_with(&made_up_files());
    let before = all_in(&folder.0);
    let printed = count(&folder.0, Show::Kinds, &SidecarBuild::read).unwrap();
    let expected = "\
Sidecars with a RAW file beside them: 9
Other .xmp files: 3
Folders that could not be read: 0
Sidecars that could not be opened: 0
Programs:
  (no program is named): 1
  Adobe XMP Core: 5
  Image::ExifTool: 1
  Without version: 1
  XMP Core Exiv2: 1
Refused by RawStride: 4
  DifferentAbout: 1
  NotWellFormed(NoRoot): 1
  NotWellFormed(OpenElement): 1
  TooManyLevels: 1
Of those with DifferentAbout, with one rdf:about that is empty and one that is not: 1
With the address http://purl.org/dc/1.1/: 1
Properties found but not changed by RawStride:
  z:Note, Comment: 1
Not read by ExifTool:
  ExifTool could not read it: 1
In a place, a person, an artwork or Creator's Contact Info:
  files with a detail RawStride does not know: 2
  files with a known field it could not read: 1
  files with either: 2
Each such detail, and its number of files:
  ArtworkOrObject/AODateCreated, known but not readable: 1
  LocationCreated/Seat, not known: 1
  PersonInImageWDetails/PersonCharacteristic/Since, not known: 1
  PersonInImageWDetails/Shoes, not known: 1
Files as they were before: 9
";
    assert_eq!(printed.text, expected);
    assert_eq!(printed.failures, Vec::<String>::new());
    assert_nothing_shown(&printed);
    assert!(all_in(&folder.0) == before, "the folder has changed");
}

/// The only differences are the details that RawStride kept.
#[test]
fn the_comparison_of_a_made_up_folder() {
    let folder = folder_with(&made_up_files());
    let before = all_in(&folder.0);
    let printed = compare(&folder.0, Show::Kinds, &|_, _, _, _| {}).unwrap();
    let (compared, rest) = printed.text.split_once("Failed:\n").unwrap();
    let expected = "\
Sidecars with a RAW file beside them: 9
Other .xmp files: 3
Folders that could not be read: 0
Sidecars taken: 9
Left out, over 200: 0
Could not be opened: 0
Could not be copied: 0
Writes compared:
  a text in the first place: 3
  capture time: 2
  position: 6
  rating and label: 6
  rotation: 6
  template: 6
  title, creator and keywords: 6
Differences: 0
Texts that differ only in white space: 0
Kept by RawStride and lost by ExifTool, by writes:
  XMP-iptcExt:LocationCreated/Seat: 2
Writes that RawStride refused and ExifTool made: 6
Refused, with nothing to write for ExifTool either: 0
The reasons, by writes:
  DifferentAbout: 6
Lists left as they were: 0
Their properties and reasons:
  none
";
    assert_eq!(compared, expected);
    // The empty file, the damaged one and the one over the limit are written by neither.
    assert!(!rest.contains("with ExifTool alone"), "{rest}");
    assert_eq!(rest.matches("with both, ").count(), 3, "{rest}");
    for (who, count) in [
        ("by ExifTool", 35),
        ("by RawStride", 29),
        ("refused by RawStride first", 6),
    ] {
        let line = rest
            .lines()
            .find(|line| line.starts_with(&format!("  {who}: ")));
        let line = line.unwrap_or_default();
        assert!(line.ends_with(&format!(" of {count} writes")), "{rest}");
    }
    assert_line(&printed, "Files as they were before: 9");
    assert_eq!(printed.failures, Vec::<String>::new());
    assert_nothing_shown(&printed);
    assert!(all_in(&folder.0) == before, "the folder has changed");
}

/// A difference that is put into one result by hand is named, with its values only when asked for.
#[test]
fn a_difference_made_by_hand_is_named() {
    let folder = small_folder();
    let change = |number, write, writer, file: &Path| {
        assert_eq!(number, 1);
        let text = fs::read_to_string(file).unwrap();
        let (old, new) = match (write, writer) {
            (Write::Rating, SidecarWriter::RawStride) => (">Blue<", ">Kvastkammaren 20<"),
            (Write::Rotation, SidecarWriter::ExifTool) => ("> 4<", ">\n 4 <"),
            (Write::Position, SidecarWriter::ExifTool) => ("z:Setting", "z:Other"),
            _ => return,
        };
        let old = old.replace("> 4", &format!("{MADE_UP} 4"));
        let new = new.replace(">\n 4", &format!("{MADE_UP}\n 4"));
        assert!(text.contains(&old), "{write:?}");
        fs::write(file, text.replace(&old, &new)).unwrap();
    };
    let printed = compare(&folder.0, Show::Kinds, &change).unwrap();
    for line in [
        "Differences: 3",
        "  file 1, rating and label: XMP-xmp:Label: the values differ",
        "  file 1, position: XMP-z:Other: only ExifTool has it",
        "  file 1, position: XMP-z:Setting: only RawStride has it",
        "Texts that differ only in white space: 1",
        "  file 1, rotation: XMP-dc:Subject: the white space differs",
    ] {
        assert_line(&printed, line);
    }
    assert_eq!(printed.failures, Vec::<String>::new());
    assert_nothing_shown(&printed);

    let printed = compare(&folder.0, Show::Values, &change).unwrap();
    assert_line(&printed, &format!("  file 1: {MADE_UP_NAME} 1.xmp"));
    assert_line(
        &printed,
        "  file 1, rating and label: XMP-xmp:Label: the values differ; ExifTool: \"Blue\"; \
         RawStride: \"Kvastkammaren 20\"",
    );
}

/// A write's outcome made by hand.
fn outcome(answer: Result<&'static str, EditError>, note: Option<WriteNote>) -> Outcome {
    Outcome {
        answer,
        note,
        time: Duration::from_millis(1),
        is_raw_changed: false,
        found: Some(Map::new()),
    }
}

fn refused(reason: RefusalReason) -> Outcome {
    let note = WriteNote {
        writer: Some(SidecarWriter::ExifTool),
        refusal: Some(reason),
        report: Report::default(),
    };
    outcome(Ok(WRITTEN), Some(note))
}

fn failed_write() -> EditError {
    EditError::Write(SafeWriteError {
        file: PathBuf::from(MADE_UP_NAME),
        stage: Stage::Verify,
        original: OriginalState::AtBackup(PathBuf::from(MADE_UP_NAME)),
        reason: MADE_UP.to_owned(),
        locked: false,
        meanwhile: None,
        left_over: false,
    })
}

/// Reasons and errors whose own texts quote the sidecar are printed by their kinds.
#[test]
fn reasons_and_errors_are_printed_by_their_kinds() {
    let made_up = || MADE_UP.to_owned();
    let written = || outcome(Ok(WRITTEN), None);
    let mut compared = Compared {
        show: Show::Values,
        ..Compared::default()
    };
    let mut add = |exiftool, rawstride| compared.add(1, Write::Texts, &exiftool, &rawstride);
    add(written(), refused(RefusalReason::Copy(made_up())));
    add(written(), refused(RefusalReason::Panicked(made_up())));
    add(written(), refused(RefusalReason::TooLarge(8_000_001)));
    add(written(), outcome(Err(failed_write()), None));
    let unread = || EditError::Read(Error::ExifTool(made_up()));
    add(outcome(Err(unread()), None), outcome(Err(unread()), None));
    add(outcome(Err(failed_write()), None), written());
    let mut printed = Printed::default();
    compared.print(&mut printed);
    for line in [
        "Writes that RawStride refused and ExifTool made: 3",
        "  Copy: 1",
        "  Panicked: 1",
        "  TooLarge: 1",
        "  with both, ExifTool: ExifTool could not read it, RawStride: ExifTool could not read it: 1",
        "  with ExifTool alone, Verify: 1",
        "FAILED: file 1, title, creator and keywords: failed with RawStride (Verify), and not with \
         ExifTool",
    ] {
        assert_line(&printed, line);
    }
    assert_eq!(printed.failures.len(), 1);
    assert_nothing_shown(&printed);
}

/// A stand-in that has changed, and a run that compared nothing, are failures.
#[test]
fn a_changed_raw_and_nothing_compared_are_failures() {
    let mut compared = Compared::default();
    let changed = Outcome {
        is_raw_changed: true,
        found: None,
        ..outcome(Ok(WRITTEN), None)
    };
    compared.add(7, Write::Rotation, &outcome(Ok(WRITTEN), None), &changed);
    let mut printed = Printed::default();
    compared.print(&mut printed);
    assert_eq!(
        printed.failures,
        [
            "nothing was compared",
            "file 7, rotation: the stand-in RAW changed when RawStride wrote"
        ]
    );
}

/// A panic in the engine is a refusal of its own kind, and one anywhere else stops the work with
/// what there is to say of it. The temporary folder is removed, and the sidecars are compared.
#[test]
fn a_panic_says_nothing_of_the_sidecar() {
    let folder = small_folder();
    let engine = |_: &[u8]| -> Result<SidecarBuild, Refusal> { panic!("{MADE_UP}") };
    let printed = count(&folder.0, Show::Kinds, &engine).unwrap();
    assert_line(&printed, "  a panic: 1");
    assert_eq!(printed.failures, Vec::<String>::new());
    assert_nothing_shown(&printed);

    let copy = Cell::new(PathBuf::new());
    let printed = compare(&folder.0, Show::Kinds, &|_, _, _, file| {
        assert!(file.exists());
        copy.set(file.to_path_buf());
        panic!("{MADE_UP}")
    })
    .unwrap();
    let [failure] = &printed.failures[..] else {
        panic!("{:?}", printed.failures)
    };
    assert!(
        failure.starts_with("a panic stopped the work, at line "),
        "{failure}"
    );
    assert_line(&printed, "Files as they were before: 1");
    assert_nothing_shown(&printed);
    let temporary = copy.take();
    assert!(!temporary.ancestors().nth(2).unwrap().exists());
}

/// A file that another program changes meanwhile fails the test, by its number; one that goes away
/// is named and nothing else. The rest is counted.
#[test]
fn a_file_that_changes_or_goes_away_meanwhile() {
    let folder = folder_with(&made_up_files());
    let path = |name: &str| folder.0.join(format!("{MADE_UP_NAME} {name}.xmp"));
    let is_first = Cell::new(true);
    let engine = |bytes: &[u8]| {
        if is_first.replace(false) {
            fs::write(path("1"), sidecar(ADOBE, &[])).unwrap();
            fs::remove_file(path("4")).unwrap();
            let date = SystemTime::UNIX_EPOCH;
            let file = File::options().write(true).open(path("3")).unwrap();
            file.set_modified(date).unwrap();
        }
        SidecarBuild::read(bytes)
    };
    let printed = count(&folder.0, Show::Kinds, &engine).unwrap();
    assert_eq!(
        printed.failures,
        ["file 1 is not as it was"],
        "{}",
        printed.text
    );
    // The date of number 3 was changed before it was read for the first time.
    assert_line(&printed, "Files as they were before: 7");
    assert_line(&printed, "  file 4 is gone");
    assert_line(&printed, "Sidecars that could not be opened: 1");
    assert_nothing_shown(&printed);

    let printed = compare(&folder.0, Show::Kinds, &|number, write, writer, _| {
        if (number, write, writer) == (1, Write::Rating, SidecarWriter::ExifTool) {
            let file = File::options().write(true).open(path("3")).unwrap();
            file.set_modified(SystemTime::now()).unwrap();
        }
    });
    let printed = printed.unwrap();
    // Without number 4 the next ones have other numbers.
    assert_eq!(printed.failures, ["file 3 is not as it was"]);
}

/// Another program has a sidecar open and shares it with nobody.
#[test]
fn on_windows_a_file_that_cannot_be_opened_is_named() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = folder_with(&made_up_files()[..4]);
    let held = folder.0.join(format!("{MADE_UP_NAME} 1.xmp"));
    let held = File::options().read(true).share_mode(0).open(held).unwrap();
    for printed in [
        count(&folder.0, Show::Kinds, &SidecarBuild::read).unwrap(),
        compare(&folder.0, Show::Kinds, &|_, _, _, _| {}).unwrap(),
    ] {
        assert_eq!(printed.failures, Vec::<String>::new());
        assert_line(&printed, "  file 1 could not be opened");
        assert_line(&printed, "Files as they were before: 1");
        assert_nothing_shown(&printed);
    }
    drop(held);
}

/// What is behind a junction is not looked at: it can be outside the folder, or the folder itself.
#[test]
fn on_windows_junctions_are_not_followed() {
    let folder = small_folder();
    let junction = folder.0.join("junction");
    let made = std::process::Command::new("cmd")
        .args(["/D", "/C", "mklink", "/J"])
        .arg(&junction)
        .arg(&folder.0)
        .output()
        .unwrap();
    assert!(made.status.success());
    let found = look_through(&folder.0);
    fs::remove_dir(&junction).unwrap();
    assert_eq!(found.sidecars.len(), 1);
    assert_eq!((found.others, found.unread_folders), (0, 0));
}

#[test]
fn a_folder_without_sidecars_is_an_error() {
    let folder = folder_with(&[("# 1.xmp", Vec::new()), ("# 1.jpg", Vec::new())]);
    let explained = "no sidecar with a manufacturer RAW beside it was found; other .xmp files: 1, \
                     folders that could not be read: 0";
    let counted = count(&folder.0, Show::Kinds, &SidecarBuild::read);
    assert_eq!(counted.map(|printed| printed.text).unwrap_err(), explained);
    let missing = folder.0.join("missing");
    let compared = compare(&missing, Show::Kinds, &|_, _, _, _| {});
    let error = compared.map(|printed| printed.text).unwrap_err();
    assert!(
        error.ends_with("folders that could not be read: 1"),
        "{error}"
    );
}

#[test]
fn programs_are_named_without_version_and_date() {
    for (text, name) in [
        (ADOBE, "Adobe XMP Core"),
        (
            "Adobe XMP Core 7.0-c000 1.000000, 0000/00/00-00:00:00",
            "Adobe XMP Core",
        ),
        ("Image::ExifTool 13.64", "Image::ExifTool"),
        ("XMP Core 5.4.0", "XMP Core"),
        (EXIV2, "XMP Core Exiv2"),
        ("XMP toolkit 2.9-9, framework 1.6", "XMP toolkit"),
        ("Någon v2.1 2020-01-02", "Någon"),
        ("Program-8.1.0", "Program"),
        ("Without version", "Without version"),
        ("", "(a program without a name)"),
        ("2020-01-02", "(a program without a name)"),
    ] {
        assert_eq!(program_name(text), name, "{text}");
    }
}

/// The text is looked through also when it is not well-formed, and in every encoding.
#[test]
fn a_refused_file_is_looked_through_as_text() {
    let both = sidecar(ADOBE, &[("", ""), ("uuid:1", "")]);
    let found = InText {
        program: Some("Adobe XMP Core".to_owned()),
        has_empty_about: true,
        has_other_about: true,
        has_other_dc: false,
    };
    assert_eq!(InText::of(both.as_bytes()), found);
    assert_eq!(InText::of(&utf16(&both)), found);
    assert_eq!(InText::of(&utf16(&both)[2..]), found);
    let big: Vec<_> = both.encode_utf16().flat_map(u16::to_be_bytes).collect();
    assert_eq!(InText::of(&big), found);

    let other = "<!-- <rdf:RDF><rdf:Description rdf:about=''/> --><r:RDF q=\"a > b = '\" >\
                 <r:Description r:about = 'x' xmlns:old = 'http://purl.org/dc/1.1/'>\
                 <d:p><r:Description/></d:p><![CDATA[<r:RDF><r:Description/>]]></r:Description>\
                 <r:Description";
    let found = InText {
        has_other_about: true,
        has_other_dc: true,
        ..InText::default()
    };
    assert_eq!(
        InText::of(
            other
                .replace("<r:Description", "<r:Description r:about='x'")
                .as_bytes()
        ),
        found
    );
    for bytes in [
        &b""[..],
        b"<",
        b"< = ",
        b"\xff\xfe<",
        b"</a></b><a b=",
        b"\x80<a b='",
    ] {
        assert_eq!(InText::of(bytes), InText::default());
    }
}

#[test]
fn sidecars_are_shared_between_the_programs() {
    let programs = |counts: &[(&str, usize)]| {
        let names = counts
            .iter()
            .flat_map(|(name, count)| std::iter::repeat_n((*name).to_owned(), *count));
        names.enumerate().collect::<Vec<_>>()
    };
    // Few are taken all, and the others share the rest.
    let all = programs(&[("a", 10), ("b", 2), ("c", 100)]);
    let chosen = evenly_chosen(&all, 12);
    assert_eq!(chosen, [0, 2, 4, 6, 8, 10, 11, 12, 32, 52, 72, 92]);
    assert_eq!(evenly_chosen(&all, 12), chosen);
    assert_eq!(evenly_chosen(&all, 200).len(), 112);
    assert_eq!(
        evenly_chosen(&programs(&[("a", 300)]), MOST_COMPARED).len(),
        200
    );
    assert_eq!(evenly_chosen(&[], 5), Vec::<usize>::new());
}

/// GPS values are compared as numbers, and details that RawStride kept are known by its note.
#[test]
fn what_is_a_difference() {
    let object = |json: &str| serde_json::from_str::<Map<String, Json>>(json).unwrap();
    let named = |ours: &str, theirs: &str| {
        let (ours, theirs) = (object(ours), object(theirs));
        let mut found = Vec::new();
        differences_in(&ours, &theirs, &mut Vec::new(), &mut found);
        let found = found.iter();
        found
            .map(|difference| (difference.name(), difference.how()))
            .collect::<Vec<_>>()
    };
    let gps = |value| format!(r#"{{"XMP-exif:GPSLatitude":"{value}"}}"#);
    assert_eq!(named(&gps("59.5"), &gps("59.5000000001")), []);
    assert_eq!(named(&gps("59.5"), &gps("59.50000001")).len(), 1);
    let places = |fields: &str| format!(r#"{{"XMP-iptcExt:LocationShown":[{{{fields}}}]}}"#);
    let (ours, theirs) = (
        places(r#""City":"a  b","Seat":"1","GPSLatitude":"1.5""#),
        places(r#""City":"a b","GPSLatitude":"1.50""#),
    );
    assert_eq!(
        named(&ours, &theirs),
        [
            ("XMP-iptcExt:LocationShown/City".to_owned(), How::WhiteSpace),
            (
                "XMP-iptcExt:LocationShown/Seat".to_owned(),
                How::OnlyRawStride
            )
        ]
    );
    assert_eq!(
        named(r#"{"a":["1"]}"#, r#"{"a":["1","2"],"b":""}"#),
        [
            ("a".to_owned(), How::Values),
            ("b".to_owned(), How::OnlyExifTool)
        ]
    );

    let detail = |name: &str| Detail {
        name: name.to_owned(),
        text: MADE_UP.to_owned(),
        known: None,
        is_empty: false,
    };
    let note = |writer| WriteNote {
        writer: Some(writer),
        refusal: None,
        report: Report {
            kept: vec![EntryDetails {
                property: SHOWN,
                texts: Vec::new(),
                outer_texts: 0,
                field: None,
                details: vec![detail("seat")],
            }],
            ..Report::default()
        },
    };
    let json = Json::String(MADE_UP.to_owned());
    let kept = |path: &[&'static str], writer| {
        let difference = Difference {
            path: path.to_vec(),
            ours: Some(&json),
            theirs: None,
        };
        difference.is_kept(&note(writer))
    };
    let shown = "XMP-iptcExt:LocationShown";
    assert!(kept(&[shown, "Seat"], SidecarWriter::RawStride));
    assert!(kept(&[shown, "Seat-sv-SE"], SidecarWriter::RawStride));
    assert!(kept(&[shown, "Seat", "Row"], SidecarWriter::RawStride));
    assert!(!kept(&[shown, "Seat"], SidecarWriter::ExifTool));
    assert!(!kept(&[shown, "Row"], SidecarWriter::RawStride));
    assert!(!kept(&["XMP-z:Seat", "Seat"], SidecarWriter::RawStride));
}
