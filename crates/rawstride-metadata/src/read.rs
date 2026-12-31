//! The reader: ExifTool's output for one image turned into [`Readings`] and reconciled (ADR 0007
//! §4, §5.4, §6.2, §6.5, §12).
//!
//! [`ExifTool::read_metadata`] asks ExifTool for the file's XMP, its raw IIM block with both IIM
//! checksums and the Exif fields the reconciliation uses, as JSON (`-j -n -b -struct -G1`):
//! - **Where the metadata is** (§4): embedded in a JPEG, TIFF or DNG; for a manufacturer RAW the
//!   sidecar `<basename>.xmp` holds the primary XMP and the XMP inside the RAW file is camera data.
//!   A `<basename>.xmp` next to a DNG is never read (§4.1, Q5) and a `<basename>.<ext>.xmp` is
//!   never read for any file (§4.2, Q8); both are reported. Names are compared without regard to
//!   case. On Windows the two names are looked up directly instead of listing the folder (T95):
//!   the info panel reads one image at each step, and listing a folder of thousands of files at
//!   every step is slow on a memory card or a network share. NTFS and FAT/exFAT compare names
//!   without regard to case, so `IMG_1.XMP` is found for `img_1.dng`; the path reported holds the
//!   name as it is in the folder (from `std::fs::canonicalize`). Other systems list the folder,
//!   because their file systems may compare names with regard to case.
//! - **XMP** is mapped by the property table's ExifTool names (`et_xmp`, and `et_tag` inside a
//!   structure, at any depth); keys the table does not know are ignored and stay in the file. A Lang
//!   Alt keeps the order of the JSON object. A date in ExifTool's form is read with
//!   [`IptcDate::parse_exiftool`]; one that cannot be read is reported as
//!   [`Notice::Unreadable`] with its text.
//! - **IIM**: the raw block (`base64:…`) is split into datasets and turned into values (T80); the
//!   checksum compares `IPTCDigest` with `CurrentIPTCDigest`.
//! - **Exif** text that is not UTF-8 arrives as `base64:…` and is decoded ASCII → UTF-8 → fallback
//!   (§6.2); the two parts of Exif Copyright are joined with a line feed (§6.5).
//!
//! A CR3 whose image data is the last thing in the file is read without going through that data
//! (`-fast`, see `cr3_layout.rs`). The values are the same.
//!
//! ExifTool prints every value that looks like a number as a bare JSON number, whatever the
//! property's type (so a Headline `1984` or a City `2.50` would arrive as numbers, and `2.50` would
//! lose its last zero). The reader therefore asks for quoted values (`-api structformat=jsonq`,
//! owner's decision during T82) and builds each value by the kind of its property. A bare JSON
//! number still becomes a `Number`.
//!
//! [`MetadataRead::state`] is the [`FileState`] the write plan needs (T87), filled from the same
//! readings before the reconciliation takes them: for a JPEG, TIFF or DNG whether the file has a
//! readable IIM block (an unreadable one counts as none), its declared encoding, its values and its
//! checksum, and which Exif fields the plan may update exist (the "both ways" fields and the
//! Microsoft rating fields), and from the primary XMP whether it has `xmp:RatingPercent` and a flat
//! `lr:hierarchicalSubject`; for a manufacturer RAW no IIM and no Exif, because the plan never
//! writes the RAW file and its sidecar holds neither (§4.2). Which entries only that list has is
//! found after the reconciliation, which gives the file's keywords (§8, Q24).
//!
//! The structures of a manufacturer RAW's sidecar are also kept as they are in it
//! ([`Metadata::entries_read`], ADR 0032 H2), with what the values leave out: empty and unreadable
//! fields, and the details the table does not know.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value as Json};

use crate::cr3_layout::{WITHOUT_IMAGE_DATA, ends_with_image_data};
use crate::date::{DateError, IptcDate, XmpCaptureTime};
use crate::edit::list_entries;
use crate::iim::{self, CodedCharset, Fallback};
use crate::iim_read::{iim_values, parse_block};
use crate::properties::{self, FieldDef, Occurrence, PropertyDef, ValueKind};
use crate::reconcile::{
    ExifFields, FileKind, IimDigest, IimRead, Notice, Readings, Reconciled, is_blank_value,
    reconcile, same_value,
};
use crate::sidecar_entries::{EntriesRead, EntryRead};
use crate::template::has_content;
use crate::time_and_position::{
    ImagePosition, ImageTime, ImageZone, TimeAndPosition, XmpTimeParts, nanoseconds,
};
use crate::value::{LOCATION_POSITION, LangAlt, Metadata, Origin, StructValue, Value, check_kind};
use crate::variables::VariableValues;
use crate::write_plan::{ExifPresent, FileState, KEYWORDS, XmpPresent};
use crate::{Error, ExifTool, Result};

/// The language of the Lang Alt entry ExifTool names without a language suffix.
const X_DEFAULT: &str = "x-default";
/// The marker ExifTool puts before binary data encoded in base64 (`-b`).
const BASE64_PREFIX: &str = "base64:";
/// The line `ExifTool::execute` puts between standard output and standard error.
const STDERR_MARKER: &str = "--- stderr ---\n";

/// The options shared by both ExifTool calls: JSON, no print conversion, binary data as base64,
/// structures as JSON objects, every value quoted, group 1 names.
pub(crate) const JSON_OPTIONS: &[&str] = &[
    "-j",
    "-n",
    "-b",
    "-struct",
    "-api",
    "structformat=jsonq",
    "-G1",
    "-XMP:all",
];

/// The tags read from the image file besides its XMP.
const IMAGE_TAGS: &[&str] = &[
    "-IPTC",
    "-Photoshop:IPTCDigest",
    "-CurrentIPTCDigest",
    "-IFD0:ImageDescription",
    "-IFD0:Artist",
    "-IFD0:Copyright",
    "-IFD0:Make",
    "-IFD0:Model",
    "-ExifIFD:Photographer",
    "-ExifIFD:ImageEditor",
    "-IFD0:Rating",
    "-IFD0:RatingPercent",
    "-ExifIFD:ImageUniqueID",
    "-ExifIFD:DateTimeOriginal",
    "-IFD0:DateTimeOriginal",
    "-ExifIFD:SubSecTimeOriginal",
    "-ExifIFD:OffsetTimeOriginal",
    "-GPS:GPSLatitudeRef",
    "-GPS:GPSLatitude",
    "-GPS:GPSLongitudeRef",
    "-GPS:GPSLongitude",
    "-GPS:GPSAltitudeRef",
    "-GPS:GPSAltitude",
];

/// What [`ExifTool::read_metadata`] found in one image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataRead {
    pub reconciled: Reconciled,
    pub file_notices: Vec<FileNotice>,
    /// What the write plan needs to know about the file as it is now (see the module comment).
    pub state: FileState,
}

pub(crate) struct MetadataObjects {
    pub kind: FileKind,
    pub file: Map<String, Json>,
    pub sidecar: Option<Map<String, Json>>,
    pub metadata: (MetadataRead, VariableValues),
}

/// What [`ExifTool::read_undamaged_metadata`] found in one image.
pub(crate) struct UndamagedRead {
    pub metadata: (MetadataRead, VariableValues),
    pub held: TimeAndPosition,
}

/// Something about the files next to the image, or the image's IIM block, the user is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileNotice {
    /// A `<basename>.xmp` next to a DNG: written by another program, never read (§4.1, Q5).
    ForeignSidecarIgnored(PathBuf),
    /// A `<basename>.<ext>.xmp` (e.g. `DSC01234.ARW.xmp`): never read (§4.2, Q8).
    ExtSidecarIgnored(PathBuf),
    /// The IIM block could not be split into datasets; holds the reason. The file has no IIM
    /// values then.
    IimBlockUnreadable(String),
    /// A list property whose items have qualifiers RawStride cannot keep when it writes the list;
    /// shown, never written (ADR 0007 §8). Holds the XMP id.
    ListWithQualifiers(String),
}

impl ExifTool {
    /// Reads and reconciles the metadata of one image (see the module comment). `fallback` is the
    /// encoding for IIM and Exif text that is neither ASCII nor UTF-8 (§5.4, §6.2).
    ///
    /// The file kind comes from the extension: a manufacturer RAW (with a sidecar), DNG, JPEG or
    /// TIFF; anything else is [`Error::Unsupported`]. A missing or unreadable file is the error
    /// ExifTool reports.
    pub fn read_metadata(&mut self, image: &Path, fallback: Fallback) -> Result<MetadataRead> {
        self.read_metadata_with_values(image, fallback)
            .map(|(read, _)| read)
    }

    /// [`ExifTool::read_metadata`], and also the values the variables of a metadata text are
    /// filled with for `image` (ADR 0017 U13-Q9). Capture time comes from primary XMP when readable
    /// (ADR 0020 C2), otherwise from embedded DateTimeOriginal in ExifIFD or IFD0 (ADR 0020 C3).
    /// IFD0 Make and Model come from the image file and are decoded with `fallback` as other
    /// Exif fields are.
    pub(crate) fn read_metadata_with_values(
        &mut self,
        image: &Path,
        fallback: Fallback,
    ) -> Result<(MetadataRead, VariableValues)> {
        self.read_metadata_objects(image, fallback, &[])
            .map(|objects| objects.metadata)
    }

    pub(crate) fn read_metadata_objects(
        &mut self,
        image: &Path,
        fallback: Fallback,
        extra_image_tags: &[&str],
    ) -> Result<MetadataObjects> {
        self.read_objects(image, fallback, extra_image_tags, &[])
    }

    /// Reads one image for the write of a matched position (ADR 0028 L7): its metadata, and its
    /// capture time and position as [`ExifTool::read_times_and_positions`] gives them. An image or
    /// sidecar that read refuses as unreadable or damaged is an error here too.
    pub(crate) fn read_undamaged_metadata(
        &mut self,
        image: &Path,
        fallback: Fallback,
    ) -> Result<UndamagedRead> {
        let only_damage = no_warning_but_damage();
        let tags = damage_tags(&only_damage);
        let objects = self.read_objects(image, fallback, &tags, &tags)?;
        undamaged_read(image, objects, fallback)
    }

    fn read_objects(
        &mut self,
        image: &Path,
        fallback: Fallback,
        extra_image_tags: &[&str],
        extra_sidecar_tags: &[&str],
    ) -> Result<MetadataObjects> {
        let kind = file_kind(image)?;
        let file = self.read_json(&image_args(image, extra_image_tags), image)?;
        let sidecars = find_sidecars(image)?;

        let sidecar = sidecars
            .raw_sidecar(kind)
            .map(|path| self.read_json(&sidecar_args(path, extra_sidecar_tags), path))
            .transpose()?;
        let metadata =
            metadata_from_objects(image, &file, sidecar.as_ref(), sidecars, kind, fallback);
        Ok(MetadataObjects {
            kind,
            file,
            sidecar,
            metadata,
        })
    }

    /// Reads the same reconciled metadata as a single read, with one answer per input in order.
    pub fn read_metadata_many(
        &mut self,
        images: &[PathBuf],
        fallback: Fallback,
    ) -> Vec<(PathBuf, Result<MetadataRead>)> {
        self.read_metadata_batch(images, &[]).reads(
            images,
            |image, file, sidecar, sidecars, kind| {
                Ok(metadata_from_objects(image, file, sidecar, sidecars, kind, fallback).0)
            },
        )
    }

    /// Reads reconciled metadata for the catalog and reports batch failures separately.
    pub(crate) fn read_catalog_metadata(
        &mut self,
        images: &[PathBuf],
        fallback: Fallback,
    ) -> Result<Vec<(PathBuf, Result<MetadataRead>)>> {
        self.read_checked(
            images,
            &["-Error", "-MIMEType"],
            |image, file, sidecar, sidecars, kind| {
                Ok(metadata_from_objects(image, file, sidecar, sidecars, kind, fallback).0)
            },
        )
    }

    /// Reads each image's capture time with fraction and zone, and its position, in input order
    /// (ADR 0028 L7). An unreadable image or sidecar is that image's error, and a failed batch is
    /// reported separately. `fallback` is as in [`ExifTool::read_metadata`].
    pub fn read_times_and_positions(
        &mut self,
        images: &[PathBuf],
        fallback: Fallback,
    ) -> Result<Vec<(PathBuf, Result<TimeAndPosition>)>> {
        let only_damage = no_warning_but_damage();
        self.read_checked(
            images,
            &damage_tags(&only_damage),
            |image, file, sidecar, sidecars, kind| {
                check_undamaged(image, file, sidecar)?;
                Ok(time_and_position(
                    image, file, sidecar, sidecars, kind, fallback,
                ))
            },
        )
    }

    /// A batch read where an image that ExifTool could not read is an error. `extra_tags` holds
    /// `-Error` and `-MIMEType`, and may hold options for this read.
    fn read_checked<T>(
        &mut self,
        images: &[PathBuf],
        extra_tags: &[&str],
        read: impl Fn(
            &Path,
            &Map<String, Json>,
            Option<&Map<String, Json>>,
            Sidecars,
            FileKind,
        ) -> Result<T>,
    ) -> Result<Vec<(PathBuf, Result<T>)>> {
        // ExifTool can emit a SourceFile object even for unreadable files. Ask it to include
        // the per-file error in the object, for both images and sidecars. The MIME type tells
        // an image from a file whose content is not one (ADR 0030 K-Q73).
        let batch = self.read_metadata_batch(images, extra_tags);
        for answer in [&batch.files, &batch.sidecars] {
            if let Err(reason) = answer {
                return Err(Error::ExifTool(reason.clone()));
            }
        }
        Ok(batch.reads(images, |image, file, sidecar, sidecars, kind| {
            check_readable(image, file, sidecar)?;
            read(image, file, sidecar, sidecars, kind)
        }))
    }

    fn read_metadata_batch(&mut self, images: &[PathBuf], extra_tags: &[&str]) -> MetadataBatch {
        let prepared: Vec<_> = images
            .iter()
            .map(|image| Ok((file_kind(image)?, find_sidecars(image)?)))
            .collect();
        let files = self.read_image_batch(
            extra_tags,
            images
                .iter()
                .zip(&prepared)
                .filter(|(_, info)| info.is_ok())
                .map(|(image, _)| image.as_path()),
        );
        let sidecars = files.as_ref().map_err(Clone::clone).and_then(|_| {
            self.read_batch(
                extra_tags.iter().copied(),
                prepared.iter().filter_map(|info| {
                    let (kind, sidecars) = info.as_ref().ok()?;
                    sidecars.raw_sidecar(*kind)
                }),
            )
        });
        MetadataBatch {
            prepared,
            files,
            sidecars,
        }
    }

    /// The images' part of a batch: one call, or two when some of the images, but not all, can be
    /// read without their image data. When one call fails the whole answer does, and the second is
    /// not sent after a failed first one: the catalog then reads each image alone, instead of
    /// taking the images of the failed call for unreadable.
    fn read_image_batch<'a>(
        &mut self,
        extra_tags: &[&str],
        images: impl Iterator<Item = &'a Path>,
    ) -> std::result::Result<BatchAnswer, String> {
        let mut seen = HashSet::new();
        let (without_data, whole): (Vec<&Path>, Vec<&Path>) = images
            .filter(|image| seen.insert(source_key(&image.to_string_lossy())))
            .partition(|image| ends_with_image_data(image));
        let tags = || IMAGE_TAGS.iter().chain(extra_tags).copied();
        let first = self.read_batch(tags(), whole.into_iter())?;
        let second = self.read_batch(
            [WITHOUT_IMAGE_DATA].into_iter().chain(tags()),
            without_data.into_iter(),
        )?;
        Ok(first.joined(second))
    }

    /// One call for all `paths`, each sent once; none when there are no paths.
    fn read_batch<'a>(
        &mut self,
        tags: impl Iterator<Item = &'a str>,
        paths: impl Iterator<Item = &'a Path>,
    ) -> std::result::Result<BatchAnswer, String> {
        let mut sent = HashSet::new();
        let mut args: Vec<String> = JSON_OPTIONS
            .iter()
            .copied()
            .chain(tags)
            .map(|arg| arg.to_string())
            .collect();
        for path in paths {
            let name = path.to_string_lossy();
            if sent.insert(source_key(&name)) {
                args.push(name.into_owned());
            }
        }
        if sent.is_empty() {
            return Ok(BatchAnswer::default());
        }
        let answer = self.execute(&args).map_err(|error| match error {
            Error::ExifTool(message) => message,
            other => other.to_string(),
        })?;
        let (stdout, stderr) = answer.split_once(STDERR_MARKER).unwrap_or((&answer, ""));
        let items: Vec<Json> = if stdout.trim().is_empty() {
            Vec::new()
        } else {
            serde_json::from_str(stdout)
                .map_err(|error| format!("could not read ExifTool's JSON array: {error}"))?
        };
        let mut objects = HashMap::new();
        for item in items {
            if let Json::Object(object) = item
                && let Some(source) = object.get("SourceFile").and_then(Json::as_str)
            {
                let key = source_key(source);
                if sent.contains(&key) {
                    objects.insert(key, object);
                }
            }
        }
        Ok(BatchAnswer {
            objects,
            stderr: stderr.to_owned(),
        })
    }

    /// The XMP of a sidecar as every read of one gives it.
    #[cfg_attr(not(test), allow(dead_code))] // Only `sidecar_write` uses it, which nothing does yet.
    pub(crate) fn read_sidecar(&mut self, sidecar: &Path) -> Result<Map<String, Json>> {
        self.read_json(&sidecar_args(sidecar, &[]), sidecar)
    }

    /// Runs one JSON read and returns the object of its one file. No output means ExifTool could
    /// not read the file; its message is the error.
    pub(crate) fn read_json(&mut self, args: &[String], file: &Path) -> Result<Map<String, Json>> {
        let answer = self.execute(args)?;
        let (stdout, stderr) = answer
            .split_once(STDERR_MARKER)
            .unwrap_or((answer.as_str(), ""));
        if stdout.trim().is_empty() {
            let message = stderr.trim();
            return Err(Error::ExifTool(if message.is_empty() {
                format!("no answer for {}", file.display())
            } else {
                message.to_string()
            }));
        }
        let unreadable = |reason: String| {
            Error::ExifTool(format!(
                "could not read the answer for {}: {reason}",
                file.display()
            ))
        };
        let json: Json = serde_json::from_str(stdout).map_err(|e| unreadable(e.to_string()))?;
        match json {
            Json::Array(items) => match items.into_iter().next() {
                Some(Json::Object(object)) => Ok(object),
                _ => Err(unreadable("no object for the file".to_string())),
            },
            _ => Err(unreadable("not a JSON array".to_string())),
        }
    }
}

#[derive(Default)]
struct BatchAnswer {
    objects: HashMap<String, Map<String, Json>>,
    stderr: String,
}

impl BatchAnswer {
    /// The answers of two calls for different files as one.
    fn joined(mut self, other: Self) -> Self {
        self.objects.extend(other.objects);
        self.stderr.push_str(&other.stderr);
        self
    }
}

struct MetadataBatch {
    prepared: Vec<Result<(FileKind, Sidecars)>>,
    files: std::result::Result<BatchAnswer, String>,
    sidecars: std::result::Result<BatchAnswer, String>,
}

impl MetadataBatch {
    fn reads<T>(
        self,
        images: &[PathBuf],
        read: impl Fn(
            &Path,
            &Map<String, Json>,
            Option<&Map<String, Json>>,
            Sidecars,
            FileKind,
        ) -> Result<T>,
    ) -> Vec<(PathBuf, Result<T>)> {
        images
            .iter()
            .zip(self.prepared)
            .map(|(image, info)| {
                let result = info.and_then(|(kind, sidecars)| {
                    let file = batch_object(&self.files, image)?;
                    let sidecar = sidecars
                        .raw_sidecar(kind)
                        .map(|path| batch_object(&self.sidecars, path))
                        .transpose()?;
                    read(image, file, sidecar, sidecars, kind)
                });
                (image.clone(), result)
            })
            .collect()
    }
}

fn source_key(text: &str) -> String {
    let mut key = text.replace('\\', "/");
    if cfg!(windows) {
        key.make_ascii_lowercase();
    }
    key
}

fn batch_object<'a>(
    answer: &'a std::result::Result<BatchAnswer, String>,
    path: &Path,
) -> Result<&'a Map<String, Json>> {
    let answer = answer
        .as_ref()
        .map_err(|reason| Error::ExifTool(reason.clone()))?;
    let key = source_key(&path.to_string_lossy());
    answer.objects.get(&key).ok_or_else(|| {
        let lines = answer
            .stderr
            .lines()
            .filter(|line| {
                let line = source_key(line);
                // ExifTool appends " - <path>" to file diagnostics. Compare the
                // entire suffix so relative names such as a.jpg and aa.jpg stay distinct.
                match line.split_once(" - ") {
                    Some((_, reported)) => reported == key,
                    None => line.contains(&key),
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        Error::ExifTool(if lines.is_empty() {
            format!("no answer for {}", path.display())
        } else {
            lines
        })
    })
}

/// What a read asks for besides its values, of the image and of its sidecar, so that
/// [`check_readable`] and [`check_undamaged`] can tell. `only_damage` is [`no_warning_but_damage`].
fn damage_tags(only_damage: &str) -> [&str; 5] {
    ["-Error", "-MIMEType", "-Warning", "-api", only_damage]
}

/// The checks and the values of [`ExifTool::read_undamaged_metadata`] on ExifTool's answers.
fn undamaged_read(
    image: &Path,
    objects: MetadataObjects,
    fallback: Fallback,
) -> Result<UndamagedRead> {
    let MetadataObjects {
        kind,
        file,
        sidecar,
        metadata,
    } = objects;
    check_readable(image, &file, sidecar.as_ref())?;
    check_undamaged(image, &file, sidecar.as_ref())?;
    let held = time_and_position_in(
        &metadata.0.reconciled.metadata,
        &file,
        sidecar.as_ref(),
        kind,
        fallback,
    );
    Ok(UndamagedRead { metadata, held })
}

/// Refuses an image or sidecar ExifTool reported an error for, and an image whose content is not
/// one.
fn check_readable(
    image: &Path,
    file: &Map<String, Json>,
    sidecar: Option<&Map<String, Json>>,
) -> Result<()> {
    if let Some(reason) = [Some(file), sidecar]
        .into_iter()
        .flatten()
        .find_map(|object| object.get("ExifTool:Error").and_then(Json::as_str))
    {
        return Err(Error::ExifTool(format!("{}: {reason}", image.display())));
    }
    // Only the image's own object: a sidecar's MIME type is not an image's.
    if let Some(mime) = file.get("File:MIMEType").and_then(Json::as_str)
        && !mime.starts_with("image/")
    {
        return Err(Error::ExifTool(format!(
            "{}: not an image ({mime})",
            image.display()
        )));
    }
    Ok(())
}

/// The warnings, by how they start, with which ExifTool reports a file it stopped reading before
/// the metadata's end, or a directory it could not reach. It gives no error for them. `*` stands
/// for any text. [`damage_warnings`] has the whole list.
const DAMAGE_WARNINGS: &[&str] = &[
    "XMP format error",
    "Missing CDATA terminator",
    "Missing comment terminator",
    "JPEG format error",
    "Malformed APP1 EXIF segment",
    "ExifIFD pointer references previous IFD0 directory",
    "GPS pointer references previous IFD0 directory",
    "GPS pointer references previous ExifIFD directory",
    // An entry with an unknown format elsewhere may be any tag, so only this directory's count.
    "Bad format (*) for GPS entry",
];

/// The warnings with which ExifTool gives up the rest of the directory `{}`.
const DIRECTORY_WARNINGS: &[&str] = &[
    "Bad {} directory",
    "Illegal {} directory size",
    "First entry for {} has an invalid format",
    "Too many warnings -- {} parsing aborted",
    "Invalid offset for {} entry",
    "Error reading value for {} entry",
];

/// The directories a time or position is read from. Those of maker notes, thumbnails and previews
/// have other names, and damage in them says nothing about the time and position.
const DIRECTORIES: &[&str] = &["IFD0", "ExifIFD", "GPS"];

/// The warnings with which ExifTool leaves out one value, `{tag}` in the directory `{}`.
const VALUE_WARNINGS: &[&str] = &[
    "Invalid size (*) for {} tag * {tag}",
    "Bad offset for {} {tag}",
    "Suspicious {} offset for {tag}",
];

/// The values a time or position is read from, by directory, and in IFD0 the pointers to the other
/// directories and to a TIFF's XMP. The GPS names also stand for their `Ref` tags.
const VALUES: &[(&str, &str)] = &[
    ("IFD0", "ExifOffset"),
    ("IFD0", "GPSInfo"),
    ("IFD0", "ApplicationNotes"),
    ("IFD0", "DateTimeOriginal"),
    ("ExifIFD", "DateTimeOriginal"),
    ("ExifIFD", "SubSecTimeOriginal"),
    ("ExifIFD", "OffsetTimeOriginal"),
    ("GPS", "GPSLatitude"),
    ("GPS", "GPSLongitude"),
];

/// The warnings with which ExifTool does not follow the pointer `{tag}`.
const POINTER_WARNINGS: &[&str] = &[
    "Bad {tag} SubDirectory start",
    "Bad value for {tag}",
    "Wrong format (*) for IFD0 * {tag}",
];

const POINTERS: &[&str] = &["ExifOffset", "GPSInfo"];

/// Every warning that makes an image or sidecar damaged, by how it starts; `*` stands for any
/// text. The texts are those of ExifTool 13.64.
fn damage_warnings() -> impl Iterator<Item = String> {
    let fixed = DAMAGE_WARNINGS.iter().map(|text| text.to_string());
    let directories = DIRECTORIES.iter().flat_map(|directory| {
        DIRECTORY_WARNINGS
            .iter()
            .map(move |text| text.replace("{}", directory))
    });
    let values = VALUES.iter().flat_map(|(directory, tag)| {
        VALUE_WARNINGS
            .iter()
            .map(move |text| text.replace("{}", directory).replace("{tag}", tag))
    });
    let pointers = POINTERS.iter().flat_map(|tag| {
        POINTER_WARNINGS
            .iter()
            .map(move |text| text.replace("{tag}", tag))
    });
    fixed.chain(directories).chain(values).chain(pointers)
}

/// The value of `-api` that makes ExifTool drop every warning but those of [`damage_warnings`].
/// Its JSON holds the first warning only, so another one would hide the damage.
fn no_warning_but_damage() -> String {
    let mut pattern = String::new();
    for warning in damage_warnings() {
        if !pattern.is_empty() {
            pattern.push('|');
        }
        for character in warning.chars() {
            match character {
                '*' => pattern.push_str(".*"),
                '(' | ')' => pattern.extend(['\\', character]),
                _ => pattern.push(character),
            }
        }
    }
    format!("NoWarning=^(?!{pattern})")
}

/// Whether ExifTool's warning is one of [`damage_warnings`]. One marked `[minor]` is not: ExifTool
/// read on. `[Minor]` marks one that changed what it read.
fn is_damage(warning: &str) -> bool {
    let warning = warning.strip_prefix("[Minor] ").unwrap_or(warning);
    damage_warnings().any(|damage| {
        let mut parts = damage.split('*');
        let start = parts.next().unwrap_or_default();
        warning.strip_prefix(start).is_some_and(|rest| {
            parts
                .try_fold(rest, |rest, part| {
                    rest.split_once(part).map(|(_, after)| after)
                })
                .is_some()
        })
    })
}

/// Refuses an image or sidecar that ExifTool could only read in part, and a sidecar whose content
/// is not XML: a time or position could be missing from the answer.
fn check_undamaged(
    image: &Path,
    file: &Map<String, Json>,
    sidecar: Option<&Map<String, Json>>,
) -> Result<()> {
    if let Some(reason) = [Some(file), sidecar]
        .into_iter()
        .flatten()
        .filter_map(|object| object.get("ExifTool:Warning").and_then(Json::as_str))
        .find(|text| is_damage(text))
    {
        return Err(Error::ExifTool(format!("{}: {reason}", image.display())));
    }
    if let Some(mime) = sidecar
        .and_then(|object| object.get("File:MIMEType"))
        .and_then(Json::as_str)
        && !mime.contains("xml")
    {
        return Err(Error::ExifTool(format!(
            "{}: the sidecar is not XMP ({mime})",
            image.display()
        )));
    }
    Ok(())
}

/// The metadata of a manufacturer RAW from what ExifTool gives for it and for its sidecar.
#[cfg(test)]
pub(crate) fn raw_metadata(file: &Json, sidecar: &Json) -> Reconciled {
    let (read, _) = metadata_from_objects(
        Path::new("image.ARW"),
        file.as_object().unwrap(),
        sidecar.as_object(),
        Sidecars::default(),
        FileKind::Raw,
        Fallback::default(),
    );
    read.reconciled
}

/// The capture time and position of one image. The values are chosen as in
/// [`metadata_from_objects`], except that an XMP time with a bad fraction or zone is kept.
fn time_and_position(
    image: &Path,
    file: &Map<String, Json>,
    sidecar: Option<&Map<String, Json>>,
    sidecars: Sidecars,
    kind: FileKind,
    fallback: Fallback,
) -> TimeAndPosition {
    let (read, _) = metadata_from_objects(image, file, sidecar, sidecars, kind, fallback);
    time_and_position_in(&read.reconciled.metadata, file, sidecar, kind, fallback)
}

/// [`time_and_position`], with the `metadata` made from the same objects.
fn time_and_position_in(
    metadata: &Metadata,
    file: &Map<String, Json>,
    sidecar: Option<&Map<String, Json>>,
    kind: FileKind,
    fallback: Fallback,
) -> TimeAndPosition {
    let primary = primary_xmp(file, sidecar, kind);
    let exif = exif_fields(file, fallback);
    let other_coordinates = exif.gps_latitude.is_some()
        || exif.gps_longitude.is_some()
        || location_has_coordinates(primary, file, kind);
    let xmp_gps = primary_xmp_gps(primary)
        .iter()
        .flatten()
        .any(|text| !iim::is_blank(text));
    TimeAndPosition {
        capture_time: image_time(primary, &exif),
        position: ImagePosition::from_metadata(metadata, xmp_gps, other_coordinates),
    }
}

/// The capture time in use: primary XMP's when its date and time are valid, otherwise Exif's.
/// Exif's fraction and zone are used when the XMP value has none.
fn image_time(primary: Option<&Map<String, Json>>, exif: &ExifFields) -> Option<ImageTime> {
    let exif_fraction = exif.sub_sec_time_original.as_deref().and_then(nanoseconds);
    let exif_zone = exif
        .offset_time_original
        .as_deref()
        .map_or(ImageZone::Missing, ImageZone::parse);
    let xmp = primary
        .and_then(|object| object.get("XMP-exif:DateTimeOriginal"))
        .and_then(Json::as_str)
        .and_then(XmpTimeParts::parse);
    let (local, fraction, zone) = match xmp {
        Some(XmpTimeParts {
            local,
            nanosecond,
            zone: ImageZone::Missing,
        }) => (local, nanosecond.or(exif_fraction), exif_zone),
        Some(xmp) => (xmp.local, xmp.nanosecond.or(exif_fraction), xmp.zone),
        None => {
            let text = exif.date_time_original.as_deref()?;
            let local = IptcDate::from_exif(text.trim_matches([' ', '\0']), None, None).ok()?;
            (local, exif_fraction, exif_zone)
        }
    };
    ImageTime::new(&local, fraction.unwrap_or(0), zone)
}

/// Whether the first entry of Location Created has a latitude or longitude that is not blank. A
/// RAW file's own XMP is used when its sidecar has no Location Created.
fn location_has_coordinates(
    primary: Option<&Map<String, Json>>,
    file: &Map<String, Json>,
    kind: FileKind,
) -> bool {
    let first = [primary, (kind == FileKind::Raw).then_some(file)]
        .into_iter()
        .flatten()
        .filter_map(|object| object.get("XMP-iptcExt:LocationCreated"))
        .find(|location| !is_blank_json(location))
        .and_then(|location| match location {
            Json::Array(entries) => entries.first(),
            entry => Some(entry),
        });
    ["GPSLatitude", "GPSLongitude"]
        .iter()
        .filter_map(|tag| first?.get(tag))
        .any(|value| !is_blank_json(value))
}

/// Whether a JSON value holds no text but spaces and NULs, at any depth.
fn is_blank_json(json: &Json) -> bool {
    match json {
        Json::Null => true,
        Json::String(text) => iim::is_blank(text),
        Json::Array(items) => items.iter().all(is_blank_json),
        Json::Object(object) => object.values().all(is_blank_json),
        Json::Bool(_) | Json::Number(_) => false,
    }
}

/// The object with the primary XMP: a manufacturer RAW file's sidecar, otherwise the image.
fn primary_xmp<'a>(
    file: &'a Map<String, Json>,
    sidecar: Option<&'a Map<String, Json>>,
    kind: FileKind,
) -> Option<&'a Map<String, Json>> {
    if kind == FileKind::Raw {
        sidecar
    } else {
        Some(file)
    }
}

/// The top-level GPS tags in primary XMP, in the order of [`LOCATION_POSITION`].
fn primary_xmp_gps(primary: Option<&Map<String, Json>>) -> [Option<String>; 4] {
    LOCATION_POSITION.map(|id| {
        let json = primary?.get(&format!("XMP-{id}"))?;
        Some(
            json.as_str()
                .map_or_else(|| json.to_string(), str::to_owned),
        )
    })
}

fn metadata_from_objects(
    image: &Path,
    file: &Map<String, Json>,
    sidecar: Option<&Map<String, Json>>,
    sidecars: Sidecars,
    kind: FileKind,
    fallback: Fallback,
) -> (MetadataRead, VariableValues) {
    let mut file_notices = Vec::new();
    if let Some(path) = sidecars.with_extension {
        file_notices.push(FileNotice::ExtSidecarIgnored(path));
    }
    let file_xmp = xmp_values(file);
    // The lists with qualifiers, `xmp:RatingPercent` and a flat `lr:hierarchicalSubject` are
    // looked for in the primary XMP only, never in the camera XMP inside a RAW (ADR 0007 §6.3,
    // §8).
    let (primary, camera, qualified, xmp_present) = match kind {
        FileKind::Raw => match sidecar {
            Some(sidecar) => (
                xmp_values(sidecar),
                file_xmp,
                qualified_lists(sidecar),
                xmp_present(sidecar),
            ),
            None => (
                XmpRead::default(),
                file_xmp,
                Vec::new(),
                XmpPresent::default(),
            ),
        },
        FileKind::Dng => {
            if let Some(path) = sidecars.plain {
                file_notices.push(FileNotice::ForeignSidecarIgnored(path));
            }
            (
                file_xmp,
                XmpRead::default(),
                qualified_lists(file),
                xmp_present(file),
            )
        }
        FileKind::Jpeg | FileKind::Tiff => (
            file_xmp,
            XmpRead::default(),
            qualified_lists(file),
            xmp_present(file),
        ),
    };
    let (iim, iim_notice) = iim_read(file, fallback);
    file_notices.extend(iim_notice);

    let primary_origin = if kind == FileKind::Raw {
        Origin::XmpSidecar
    } else {
        Origin::XmpEmbedded
    };
    let unreadable: Vec<Notice> = primary
        .unreadable
        .into_iter()
        .map(|(property, text)| (property, text, primary_origin))
        .chain(
            camera
                .unreadable
                .into_iter()
                .map(|(property, text)| (property, text, Origin::XmpEmbedded)),
        )
        .map(|(property, text, origin)| Notice::Unreadable {
            property,
            origin,
            text,
        })
        .collect();

    let primary_xmp = primary_xmp(file, sidecar, kind);
    let capture_time = primary_xmp
        .and_then(|object| object.get("XMP-exif:DateTimeOriginal"))
        .and_then(Json::as_str)
        .and_then(XmpCaptureTime::parse);
    let mut exif = exif_fields(file, fallback);
    let mut state = file_state(kind, iim.as_ref(), &exif, file, xmp_present);
    if let Some(time) = capture_time {
        exif.date_time_original = Some(time.local);
        exif.sub_sec_time_original = time.fraction.or(exif.sub_sec_time_original);
        exif.offset_time_original = time.offset.or(exif.offset_time_original);
    }
    let camera_text = |name: &str| tag(file, name).and_then(|json| exif_text(json, fallback));
    let values = VariableValues::of(
        image,
        exif.date_time_original.as_deref(),
        camera_text("Make").as_deref(),
        camera_text("Model").as_deref(),
    );
    let mut reconciled = reconcile(Readings {
        kind,
        xmp: primary.values,
        xmp_gps: primary_xmp_gps(primary_xmp),
        camera_xmp: camera.values,
        iim,
        exif,
    });
    reconciled.notices.extend(unreadable);
    if kind == FileKind::Raw
        && let Some(sidecar) = sidecar
    {
        let read = structures_read(sidecar);
        reconciled.metadata.set_entries_read(read);
    }
    for id in qualified {
        reconciled.metadata.mark_qualified(id);
        file_notices.push(FileNotice::ListWithQualifiers(id.to_string()));
    }
    if let Some(entries) = primary_xmp.and_then(flat_hierarchy) {
        state.xmp_present.own_hierarchical_entries =
            own_hierarchical_entries(&entries, &reconciled.metadata);
    }
    let read = MetadataRead {
        reconciled,
        file_notices,
        state,
    };
    (read, values)
}

/// The [`FileState`] of a file of `kind` with the IIM `iim` (`None` when it has no readable IIM
/// block), the Exif fields `exif`, the image's JSON object `file` (for the Exif rating fields; a
/// manufacturer RAW ignores it) and what its primary XMP has, `xmp_present` (see the module
/// comment).
fn file_state(
    kind: FileKind,
    iim: Option<&IimRead>,
    exif: &ExifFields,
    file: &Map<String, Json>,
    xmp_present: XmpPresent,
) -> FileState {
    match (kind, iim) {
        (FileKind::Raw, _) => FileState {
            kind,
            iim_present: false,
            iim_charset: CodedCharset::Absent,
            iim_values: Vec::new(),
            digest: IimDigest::Missing,
            exif_present: ExifPresent::default(),
            xmp_present,
        },
        (_, iim) => FileState {
            kind,
            iim_present: iim.is_some(),
            iim_charset: iim.map_or(CodedCharset::Absent, |read| read.values.charset.clone()),
            iim_values: iim.map_or_else(Vec::new, |read| read.values.values.clone()),
            digest: iim.map_or(IimDigest::Missing, |read| read.digest),
            exif_present: ExifPresent {
                image_description: exif.image_description.is_some(),
                copyright: exif.copyright.is_some(),
                artist: exif.artist.is_some(),
                photographer: exif.photographer.is_some(),
                image_editor: exif.image_editor.is_some(),
                // Present whatever the value: a stale 0 is still updated (§6.3, Q16).
                rating: file.contains_key("IFD0:Rating"),
                rating_percent: file.contains_key("IFD0:RatingPercent"),
            },
            xmp_present,
        },
    }
}

/// The kind of file, by its extension (the lists in `lib.rs`).
fn file_kind(image: &Path) -> Result<FileKind> {
    if crate::supports_sidecar(image) {
        return Ok(FileKind::Raw);
    }
    let extension = image
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("dng") => Ok(FileKind::Dng),
        Some("jpg" | "jpeg") => Ok(FileKind::Jpeg),
        Some("tif" | "tiff") => Ok(FileKind::Tiff),
        _ => Err(Error::Unsupported(format!(
            "metadata cannot be read from {}",
            image.display()
        ))),
    }
}

fn image_args(image: &Path, extra_tags: &[&str]) -> Vec<String> {
    let without_data = ends_with_image_data(image).then_some(&WITHOUT_IMAGE_DATA);
    without_data
        .into_iter()
        .chain(JSON_OPTIONS)
        .chain(IMAGE_TAGS)
        .chain(extra_tags)
        .map(|arg| arg.to_string())
        .chain([image.to_string_lossy().into_owned()])
        .collect()
}

fn sidecar_args(sidecar: &Path, extra_tags: &[&str]) -> Vec<String> {
    JSON_OPTIONS
        .iter()
        .chain(extra_tags)
        .map(|arg| arg.to_string())
        .chain([sidecar.to_string_lossy().into_owned()])
        .collect()
}

/// The XMP files next to an image.
#[derive(Debug, Default)]
struct Sidecars {
    /// `<basename>.xmp`.
    plain: Option<PathBuf>,
    /// `<basename>.<ext>.xmp`.
    with_extension: Option<PathBuf>,
}

impl Sidecars {
    fn raw_sidecar(&self, kind: FileKind) -> Option<&Path> {
        if kind == FileKind::Raw {
            self.plain.as_deref()
        } else {
            None
        }
    }
}

/// The `<basename>.xmp` sidecar of `image` with its name as stored in the folder (found without
/// regard to case, as [`find_sidecars`]); `None` when there is none. A folder that cannot be read
/// is the error. Used by the safe write to keep the sidecar's name (T132).
pub(crate) fn plain_sidecar(image: &Path) -> Result<Option<PathBuf>> {
    Ok(find_sidecars(image)?.plain)
}

/// Finds the sidecars of `image` in its folder, comparing names without regard to case. On
/// Windows the two names are looked up directly; the path returned holds the name as it is in the
/// folder (see the module comment).
#[cfg(windows)]
fn find_sidecars(image: &Path) -> Result<Sidecars> {
    let mut found = Sidecars::default();
    let (Some(stem), Some(name)) = (image.file_stem(), image.file_name()) else {
        return Ok(found);
    };
    let mut plain = stem.to_os_string();
    plain.push(".xmp");
    let mut with_extension = name.to_os_string();
    with_extension.push(".xmp");
    let folder = match image.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    found.plain = sidecar_as_stored(folder, &plain)?;
    if !with_extension.eq_ignore_ascii_case(&plain) {
        found.with_extension = sidecar_as_stored(folder, &with_extension)?;
    }
    Ok(found)
}

/// The file `name` in `folder` (looked up without regard to case by the file system), as
/// `folder.join(<its name as stored>)`; `None` when there is no such file. Only a missing file is
/// `None`; any other failure (a folder that cannot be read) is the error.
#[cfg(windows)]
fn sidecar_as_stored(folder: &Path, name: &std::ffi::OsStr) -> Result<Option<PathBuf>> {
    let path = folder.join(name);
    match std::fs::metadata(&path) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => return Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let canonical = std::fs::canonicalize(&path)?;
    Ok(Some(match canonical.file_name() {
        Some(stored) => folder.join(stored),
        None => path,
    }))
}

/// Finds the sidecars of `image` in its folder, comparing names without regard to case. The folder
/// is listed, because the file system may compare names with regard to case (see the module
/// comment).
#[cfg(not(windows))]
fn find_sidecars(image: &Path) -> Result<Sidecars> {
    let mut found = Sidecars::default();
    let (Some(stem), Some(name)) = (image.file_stem(), image.file_name()) else {
        return Ok(found);
    };
    let plain = format!("{}.xmp", stem.to_string_lossy()).to_lowercase();
    let with_extension = format!("{}.xmp", name.to_string_lossy()).to_lowercase();
    let folder = match image.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let entry_name = entry.file_name().to_string_lossy().to_lowercase();
        let slot = if entry_name == plain {
            &mut found.plain
        } else if entry_name == with_extension {
            &mut found.with_extension
        } else {
            continue;
        };
        if slot.is_none() && entry.path().is_file() {
            *slot = Some(entry.path());
        }
    }
    Ok(found)
}

/// The XMP values of one JSON object, and the dates that could not be read as `(property path,
/// text)`.
#[derive(Debug, Default)]
pub(crate) struct XmpRead {
    pub(crate) values: Vec<(String, Value)>,
    pub(crate) unreadable: Vec<(String, String)>,
}

/// The XMP of one ExifTool JSON object, keyed by the table's `et_xmp`, in table order.
pub(crate) fn xmp_values(object: &Map<String, Json>) -> XmpRead {
    let mut read = XmpRead::default();
    for def in properties::properties() {
        let Some(et_xmp) = def.et_xmp else {
            continue;
        };
        if let Some(value) = member(
            object,
            et_xmp,
            def.xmp_id,
            def.kind,
            def.occurrence,
            &mut read.unreadable,
        ) {
            read.values.push((def.xmp_id.to_string(), value));
        }
    }
    read
}

/// The XMP ids of the list properties (`et_xmp` set, `Multi`, not a structure) that have at least
/// one qualifier key in `object`, in table order (ADR 0007 §8). A qualifier key of a list named `N`
/// starts with `N`, goes on with an ASCII upper-case letter (ExifTool names a qualifier as the
/// property's tag name followed by the qualifier's name, e.g. `XMP-dc:SubjectType`) and is not the
/// `et_xmp` of any property of the table (so `XMP-iptcExt:PersonInImageWDetails` is not one).
fn qualified_lists(object: &Map<String, Json>) -> Vec<&'static str> {
    let is_property = |key: &str| properties::properties().any(|def| def.et_xmp == Some(key));
    properties::properties()
        .filter(|def| {
            def.occurrence == Occurrence::Multi && !matches!(def.kind, ValueKind::Struct(_))
        })
        .filter_map(|def| def.et_xmp.map(|et_xmp| (def.xmp_id, et_xmp)))
        .filter(|(_, et_xmp)| {
            object.keys().any(|key| {
                key.strip_prefix(et_xmp)
                    .and_then(|rest| rest.chars().next())
                    .is_some_and(|next| next.is_ascii_uppercase())
                    && !is_property(key)
            })
        })
        .map(|(xmp_id, _)| xmp_id)
        .collect()
}

/// What the primary XMP `object` has outside the property table (ADR 0007 §6.3 Q16, §8 Q15):
/// `xmp:RatingPercent`, and an `lr:hierarchicalSubject` that is flat. Its own entries are not known
/// before the reconciliation ([`own_hierarchical_entries`]).
fn xmp_present(object: &Map<String, Json>) -> XmpPresent {
    XmpPresent {
        rating_percent: object.contains_key("XMP-xmp:RatingPercent"),
        flat_hierarchical_subject: flat_hierarchy(object).is_some(),
        own_hierarchical_entries: Vec::new(),
    }
}

/// The entries of the primary XMP's `lr:hierarchicalSubject` when it is flat: one text or a list of
/// texts, at least one entry, none holding `|`, and no qualifier key (a key that starts with its
/// name and goes on with an ASCII upper-case letter, as in [`qualified_lists`]).
fn flat_hierarchy(object: &Map<String, Json>) -> Option<Vec<&str>> {
    const HIERARCHY: &str = "XMP-lr:HierarchicalSubject";
    let entries = match object.get(HIERARCHY)? {
        Json::Array(entries) => entries.as_slice(),
        entry => std::slice::from_ref(entry),
    };
    let texts: Option<Vec<&str>> = entries
        .iter()
        .map(|entry| entry.as_str().filter(|text| !text.contains('|')))
        .collect();
    let has_qualifier = object.keys().any(|key| {
        key.strip_prefix(HIERARCHY)
            .and_then(|rest| rest.chars().next())
            .is_some_and(|next| next.is_ascii_uppercase())
    });
    texts.filter(|texts| !texts.is_empty() && !has_qualifier)
}

/// The `entries` of a flat `lr:hierarchicalSubject` that are not among the file's keywords, in the
/// file's order, each once (ADR 0007 §8, Q24). The file's keywords are the value of Keywords in
/// `metadata` and every value of a conflict on it.
///
/// An entry is among them when each of its pieces, as the user sees them ([`list_entries`]), is a
/// piece of one of them, so an entry of white space always is; and when it is the full text of a
/// keyword that IIM holds cut to its byte limit.
fn own_hierarchical_entries(entries: &[&str], metadata: &Metadata) -> Vec<String> {
    let stored = metadata.get(KEYWORDS);
    let shown = stored.map(|stored| (stored.origin, &stored.value));
    let in_conflicts = metadata
        .conflicts()
        .iter()
        .filter(|conflict| conflict.property == KEYWORDS)
        .flat_map(|conflict| &conflict.values)
        .map(|(origin, value)| (*origin, value));
    let keywords: Vec<(Origin, &String)> = shown
        .into_iter()
        .chain(in_conflicts)
        .flat_map(|(origin, value)| {
            let texts = match value {
                Value::List(texts) => texts.as_slice(),
                Value::Text(text) => std::slice::from_ref(text),
                _ => &[],
            };
            texts.iter().map(move |text| (origin, text))
        })
        .collect();
    let pieces: BTreeSet<String> = keywords
        .iter()
        .flat_map(|(_, keyword)| list_entries(keyword))
        .collect();
    let is_cut_in_iim = |entry: &str| {
        let entry = Value::Text(entry.to_string());
        keywords.iter().any(|(origin, keyword)| {
            *origin == Origin::Iim && same_value(KEYWORDS, &entry, &Value::Text((*keyword).clone()))
        })
    };
    let mut own: Vec<String> = Vec::new();
    for &entry in entries {
        if list_entries(entry)
            .iter()
            .any(|piece| !pieces.contains(piece))
            && !is_cut_in_iim(entry)
            && !own.iter().any(|known| known == entry)
        {
            own.push(entry.to_string());
        }
    }
    own
}

/// The value of the property or field named `et_name` in `object`; `None` when it is absent or
/// gives no value. A single Lang Alt is gathered from `et_name` (`x-default`) and every
/// `et_name-<language>` key, in the order of the object.
fn member(
    object: &Map<String, Json>,
    et_name: &str,
    path: &str,
    kind: ValueKind,
    occurrence: Occurrence,
    unreadable: &mut Vec<(String, String)>,
) -> Option<Value> {
    if kind == ValueKind::LangAlt && occurrence == Occurrence::Single {
        return lang_alt(object, et_name);
    }
    build(path, kind, occurrence, object.get(et_name)?, unreadable)
}

/// A Lang Alt from `et_name` and its `et_name-<language>` keys. A language may hold `-`
/// (`en-US`). An entry that is not a text cannot be built: the whole value is passed on as text
/// and refused by the reconciliation.
fn lang_alt(object: &Map<String, Json>, et_name: &str) -> Option<Value> {
    let mut entries = Vec::new();
    for (key, json) in object {
        let language = if key == et_name {
            X_DEFAULT
        } else if let Some(language) = key
            .strip_prefix(et_name)
            .and_then(|rest| rest.strip_prefix('-'))
            .filter(|language| !language.is_empty())
        {
            language
        } else {
            continue;
        };
        match scalar_text(json) {
            Some(text) => entries.push((language.to_string(), text)),
            None => return Some(unbuildable(json)),
        }
    }
    if entries.is_empty() {
        None
    } else {
        Some(Value::LangAlt(LangAlt::from_entries(entries)))
    }
}

/// Builds a value of `kind` from JSON (see the module comment). `None` for a JSON `null`, an empty
/// date, and a date that cannot be read (recorded in `unreadable`).
fn build(
    path: &str,
    kind: ValueKind,
    occurrence: Occurrence,
    json: &Json,
    unreadable: &mut Vec<(String, String)>,
) -> Option<Value> {
    match json {
        Json::Null => None,
        Json::Array(items) => {
            if let ValueKind::Struct(name) = kind
                && items.iter().all(Json::is_object)
            {
                let list = items
                    .iter()
                    .filter_map(Json::as_object)
                    .map(|object| build_struct(path, name, object, unreadable))
                    .collect();
                return Some(Value::StructList(list));
            }
            let texts: Option<Vec<String>> = items.iter().map(scalar_text).collect();
            Some(texts.map_or_else(|| unbuildable(json), Value::List))
        }
        Json::Object(object) => match kind {
            ValueKind::Struct(name) => {
                Some(Value::Struct(build_struct(path, name, object, unreadable)))
            }
            _ => Some(unbuildable(json)),
        },
        Json::Number(number) => Some(Value::Number(number.to_string())),
        Json::String(_) | Json::Bool(_) => {
            let text = scalar_text(json)?;
            match (kind, occurrence) {
                (ValueKind::Date, Occurrence::Single) => match IptcDate::parse_exiftool(&text) {
                    Ok(date) => Some(Value::Date(date)),
                    Err(DateError::Empty) => None,
                    Err(DateError::Invalid(_)) => {
                        unreadable.push((path.to_string(), text));
                        None
                    }
                },
                (ValueKind::Integer | ValueKind::Number, Occurrence::Single) => {
                    Some(Value::Number(text))
                }
                _ => Some(Value::Text(text)),
            }
        }
    }
}

/// The fields of a structure, by each field's `et_tag`, in the order of the structure's fields.
/// Unknown keys are ignored. `path` grows by `/<field XMP id>` for every level.
fn build_struct(
    path: &str,
    name: &str,
    object: &Map<String, Json>,
    unreadable: &mut Vec<(String, String)>,
) -> StructValue {
    let mut value = StructValue::default();
    let Some(def) = properties::struct_def(name) else {
        return value;
    };
    for field in def.fields {
        let Some(et_tag) = field.et_tag else {
            continue;
        };
        let field_path = format!("{path}/{}", field.xmp_id);
        if let Some(field_value) = member(
            object,
            et_tag,
            &field_path,
            field.kind,
            field.occurrence,
            unreadable,
        ) {
            value.fields.push((field.xmp_id.to_string(), field_value));
        }
    }
    value
}

/// Each structure, and list of them, as the sidecar has it, by its XMP id.
fn structures_read(sidecar: &Map<String, Json>) -> BTreeMap<String, Arc<EntriesRead>> {
    properties::properties()
        .filter_map(|def| {
            let ValueKind::Struct(name) = def.kind else {
                return None;
            };
            let read = entries_read(def, name, sidecar.get(def.et_xmp?)?);
            Some((def.xmp_id.to_string(), Arc::new(read)))
        })
        .collect()
}

/// The entries of one property, or that the reconciliation refuses it.
fn entries_read(def: &PropertyDef, name: &str, json: &Json) -> EntriesRead {
    // The dates that cannot be read are kept with their entries instead.
    let value = build(def.xmp_id, def.kind, def.occurrence, json, &mut Vec::new());
    let is_refused = value.is_some_and(|value| {
        !is_blank_value(&value) && check_kind(def.xmp_id, def.kind, def.occurrence, &value).is_err()
    });
    EntriesRead {
        entries: entries_of(name, json),
        is_refused,
    }
}

/// The entries in a structure's or a list's JSON. ExifTool gives an empty entry as an empty text,
/// and an empty property too, which has no entry.
fn entries_of(name: &str, json: &Json) -> Vec<EntryRead> {
    let entry = |json: &Json| match json {
        Json::Object(object) => entry_read(name, object),
        json if is_blank_json(json) => EntryRead::default(),
        // A text where a structure belongs. The value is refused.
        json => EntryRead {
            unknown: vec![(String::new(), json.clone())],
            ..EntryRead::default()
        },
    };
    match json {
        Json::Array(items) => items.iter().map(entry).collect(),
        Json::Object(_) => vec![entry(json)],
        json if is_blank_json(json) => Vec::new(),
        json => vec![entry(json)],
    }
}

fn entry_read(name: &str, object: &Map<String, Json>) -> EntryRead {
    let mut entry = EntryRead {
        value: build_struct("", name, object, &mut Vec::new()),
        ..EntryRead::default()
    };
    let fields = properties::struct_def(name).map_or(&[][..], |def| def.fields);
    for field in fields {
        let mut found = object.iter().filter(|(key, _)| is_key_of(field, key));
        let Some((_, first)) = found.next() else {
            continue;
        };
        let value = entry.field(field.xmp_id);
        if !value.is_some_and(has_content) {
            // A text in languages has a key for each.
            let json = if found.next().is_none() {
                first.clone()
            } else {
                let all = object.iter().filter(|(key, _)| is_key_of(field, key));
                Json::Object(all.map(|(key, json)| (key.clone(), json.clone())).collect())
            };
            entry.empty.push((field.xmp_id.to_string(), json));
        }
        if let ValueKind::Struct(name) = field.kind {
            let entries = entries_of(name, first);
            entry.lists.push((field.xmp_id.to_string(), entries));
        }
    }
    entry.unknown = object
        .iter()
        .filter(|(key, _)| !fields.iter().any(|field| is_key_of(field, key)))
        .map(|(key, json)| (key.clone(), json.clone()))
        .collect();
    entry
}

/// Whether the reader takes the key of a structure's JSON object for the field ([`member`]).
pub(crate) fn is_key_of(field: &FieldDef, key: &str) -> bool {
    let Some(rest) = field.et_tag.and_then(|et_tag| key.strip_prefix(et_tag)) else {
        return false;
    };
    rest.is_empty()
        || (field.kind == ValueKind::LangAlt
            && field.occurrence == Occurrence::Single
            && rest
                .strip_prefix('-')
                .is_some_and(|language| !language.is_empty()))
}

/// The text of a JSON string, number or boolean; `None` for anything else.
pub(crate) fn scalar_text(json: &Json) -> Option<String> {
    match json {
        Json::String(text) => Some(text.clone()),
        Json::Number(number) => Some(number.to_string()),
        Json::Bool(true) => Some("True".to_string()),
        Json::Bool(false) => Some("False".to_string()),
        Json::Null | Json::Array(_) | Json::Object(_) => None,
    }
}

/// A JSON value that does not fit its property, passed on so the reconciliation refuses and
/// reports it (`Notice::Refused`): a structure whose one field has no name, holding the JSON text.
/// The model refuses it for every kind: a structure for a property that is not one, and a field
/// without a name for every structure. (A text would be accepted by a text property.)
fn unbuildable(json: &Json) -> Value {
    Value::Struct(StructValue {
        fields: vec![(String::new(), Value::Text(json.to_string()))],
    })
}

/// The value of a tag outside XMP, by its name without the group (`IPTCDigest` for
/// `Photoshop:IPTCDigest`).
fn tag<'a>(object: &'a Map<String, Json>, name: &str) -> Option<&'a Json> {
    object
        .iter()
        .find(|(key, _)| {
            key.split_once(':')
                .is_some_and(|(group, tag)| tag == name && !group.starts_with("XMP"))
        })
        .map(|(_, json)| json)
}

/// The IIM of the image: its values and checksum, or a notice when the block cannot be read. No
/// `IPTC` tag means no IIM.
fn iim_read(
    object: &Map<String, Json>,
    fallback: Fallback,
) -> (Option<IimRead>, Option<FileNotice>) {
    let Some(block) = tag(object, "IPTC").and_then(scalar_text) else {
        return (None, None);
    };
    let bytes = match block.strip_prefix(BASE64_PREFIX) {
        Some(encoded) => match decode_base64(encoded) {
            Ok(bytes) => bytes,
            Err(InvalidBase64) => {
                return (
                    None,
                    Some(FileNotice::IimBlockUnreadable(
                        "the IIM block is not valid base64".to_string(),
                    )),
                );
            }
        },
        None => block.into_bytes(),
    };
    match parse_block(&bytes) {
        Ok(datasets) => {
            let stored = tag(object, "IPTCDigest").and_then(scalar_text);
            let current = tag(object, "CurrentIPTCDigest").and_then(scalar_text);
            let read = IimRead {
                values: iim_values(&datasets, fallback),
                digest: iim_digest(stored.as_deref(), current.as_deref()),
            };
            (Some(read), None)
        }
        Err(error) => (
            None,
            Some(FileNotice::IimBlockUnreadable(error.to_string())),
        ),
    }
}

/// The IIM checksum (§5.1): `Missing` without a stored `IPTCDigest`, `Matches` when it equals
/// `CurrentIPTCDigest`, otherwise `Differs`. (A stored digest without a current one cannot happen
/// with an IIM block, because ExifTool computes the current digest from it; it would not match
/// anything, so it is `Differs`.)
fn iim_digest(stored: Option<&str>, current: Option<&str>) -> IimDigest {
    match (stored, current) {
        (None, _) => IimDigest::Missing,
        (Some(stored), Some(current)) if stored == current => IimDigest::Matches,
        (Some(_), _) => IimDigest::Differs,
    }
}

/// The Exif fields of the image (§6.2, §6.5). Blank values are `None`.
fn exif_fields(object: &Map<String, Json>, fallback: Fallback) -> ExifFields {
    let text = |value: Option<&Json>| {
        value
            .and_then(|json| exif_text(json, fallback))
            .filter(|text| !iim::is_blank(text))
    };
    let field = |name: &str| text(tag(object, name));
    let exif_ifd_time = text(object.get("ExifIFD:DateTimeOriginal"));
    let ifd0_time = text(object.get("IFD0:DateTimeOriginal"));
    let date_time_original = preferred_exif_time(exif_ifd_time, ifd0_time);
    ExifFields {
        image_description: field("ImageDescription"),
        copyright: field("Copyright")
            .map(|text| join_copyright(&text))
            .filter(|text| !iim::is_blank(text)),
        artist: field("Artist"),
        photographer: field("Photographer"),
        image_editor: field("ImageEditor"),
        image_unique_id: field("ImageUniqueID"),
        date_time_original,
        sub_sec_time_original: field("SubSecTimeOriginal"),
        offset_time_original: field("OffsetTimeOriginal"),
        gps_latitude: field("GPSLatitude"),
        gps_latitude_ref: field("GPSLatitudeRef"),
        gps_longitude: field("GPSLongitude"),
        gps_longitude_ref: field("GPSLongitudeRef"),
        gps_altitude: field("GPSAltitude"),
        gps_altitude_ref: field("GPSAltitudeRef"),
    }
}

pub(crate) fn preferred_exif_time<T: AsRef<str>>(
    exif_ifd: Option<T>,
    ifd0: Option<T>,
) -> Option<T> {
    let unknown_time = |time: &str| time.bytes().all(|b| matches!(b, b' ' | b'0' | b':' | 0));
    match (exif_ifd, ifd0) {
        (None, ifd0) => ifd0,
        (Some(exif), Some(ifd0)) if unknown_time(exif.as_ref()) && !unknown_time(ifd0.as_ref()) => {
            Some(ifd0)
        }
        (exif, _) => exif,
    }
}

/// The text of an Exif value. Bytes that are not UTF-8 arrive as `base64:…` and are decoded
/// ASCII → UTF-8 → fallback (§6.2). Text after a `base64:` that is not valid base64 is kept as it
/// is.
pub(crate) fn exif_text(json: &Json, fallback: Fallback) -> Option<String> {
    let text = scalar_text(json)?;
    if let Some(encoded) = text.strip_prefix(BASE64_PREFIX)
        && let Ok(bytes) = decode_base64(encoded)
    {
        return Some(iim::decode(&bytes, &CodedCharset::Absent, fallback).text);
    }
    Some(text)
}

/// Exif Copyright (§6.5): trailing NULs and spaces are dropped, and the parts separated by NUL
/// (photographer, editor) are joined with a line feed.
fn join_copyright(text: &str) -> String {
    text.trim_end_matches(['\0', ' ']).replace('\0', "\n")
}

/// Base64 that is not RFC 4648 §4 (standard alphabet, padded to a multiple of four).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InvalidBase64;

/// Decodes base64 (RFC 4648 §4) as ExifTool writes it: the standard alphabet, padded with `=` to
/// a multiple of four characters. Anything else is an error.
fn decode_base64(text: &str) -> std::result::Result<Vec<u8>, InvalidBase64> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return Err(InvalidBase64);
    }
    let (groups, _) = bytes.as_chunks::<4>();
    let mut out = Vec::with_capacity(groups.len() * 3);
    for (index, group) in groups.iter().enumerate() {
        let padding = group.iter().rev().take_while(|&&b| b == b'=').count();
        if padding > 2 || (padding > 0 && index + 1 != groups.len()) {
            return Err(InvalidBase64);
        }
        // Every character before the trailing `=` must be in the alphabet (a `=` there is an
        // error); each `=` stands for six zero bits.
        let mut word = 0u32;
        for (position, &byte) in group.iter().enumerate() {
            let bits = if position < 4 - padding {
                sextet(byte)?
            } else {
                0
            };
            word = (word << 6) | u32::from(bits);
        }
        let [_, first, second, third] = word.to_be_bytes();
        out.push(first);
        if padding < 2 {
            out.push(second);
        }
        if padding < 1 {
            out.push(third);
        }
    }
    Ok(out)
}

/// The value of one base64 character.
fn sextet(byte: u8) -> std::result::Result<u8, InvalidBase64> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(InvalidBase64),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PositionOrigin;
    use crate::date::{Time, Zone};
    use crate::edit::{Edit, EditError, PositionEdit, apply_edits, matched_edits};
    use crate::iim_read::IimNotice;
    use crate::value::{Conflict, ConflictRule, ValueError};
    use crate::write_plan::{self, WriteSettings};

    fn object(json: &str) -> Map<String, Json> {
        match serde_json::from_str::<Json>(json) {
            Ok(Json::Object(object)) => object,
            other => panic!("not a JSON object: {other:?}"),
        }
    }

    #[test]
    fn primary_xmp_gps_accepts_strings_and_json_numbers_with_exponents() {
        let gps = object(r#"{"XMP-exif:GPSLatitude":"1e-05","XMP-exif:GPSLongitude":-2e-05}"#);
        let other = object(r#"{"XMP-exif:GPSLatitude":51,"XMP-exif:GPSLongitude":17}"#);
        for (image, kind, file, sidecar) in [
            ("image.jpg", FileKind::Jpeg, &gps, None),
            ("image.ARW", FileKind::Raw, &other, Some(&gps)),
        ] {
            let (read, _) = metadata_from_objects(
                Path::new(image),
                file,
                sidecar,
                Sidecars::default(),
                kind,
                Fallback::default(),
            );
            let position = read.reconciled.metadata.position().unwrap();
            assert_eq!(position.latitude, "0.00001");
            assert_eq!(position.longitude, "-0.00002");
            assert_eq!(position.source, crate::PositionSource::Xmp);
            assert!(read.reconciled.metadata.has_xmp_gps());
            assert!(read.reconciled.metadata.get("exif:GPSLatitude").is_none());
            assert!(read.reconciled.notices.is_empty());
        }
        let (raw, _) = metadata_from_objects(
            Path::new("image.ARW"),
            &other,
            None,
            Sidecars::default(),
            FileKind::Raw,
            Fallback::default(),
        );
        assert!(raw.reconciled.metadata.position().is_none());
        assert!(!raw.reconciled.metadata.has_xmp_gps());
    }

    #[test]
    fn ifd0_capture_time_supplies_variables_and_date_created() {
        let ifd0 = "2026-10-26T08:46:28";
        let exif = "2026-10-26T10:00:00";
        let cases = [
            (
                r#"{"IFD0:DateTimeOriginal":"2026:10:26 08:46:28"}"#,
                Some(ifd0),
                None,
            ),
            (
                r#"{"IFD0:DateTimeOriginal":"2026:10:26 08:46:28","ExifIFD:DateTimeOriginal":"2026:10:26 10:00:00"}"#,
                Some(exif),
                None,
            ),
            (
                r#"{"IFD0:DateTimeOriginal":"2026:10:26 08:46:28","ExifIFD:DateTimeOriginal":"   "}"#,
                Some(ifd0),
                None,
            ),
            (
                r#"{"IFD0:DateTimeOriginal":"2026:10:26 08:46:28","ExifIFD:DateTimeOriginal":"0000:00:00 00:00:00"}"#,
                Some(ifd0),
                None,
            ),
            (
                r#"{"IFD0:DateTimeOriginal":"2026:10:26 08:46:28","ExifIFD:DateTimeOriginal":" 0000:00:00 00:00:00\u0000"}"#,
                Some(ifd0),
                None,
            ),
            (
                r#"{"IFD0:DateTimeOriginal":"2026:10:26 08:46:28","ExifIFD:DateTimeOriginal":"2026:10:26 10:00:00","XMP-exif:DateTimeOriginal":"2026:10:26 12:00:00"}"#,
                Some("2026-10-26T12:00:00"),
                None,
            ),
            (r#"{"ExifIFD:DateTimeOriginal":"\u0000\u0000"}"#, None, None),
            (r#"{"ExifIFD:DateTimeOriginal":"   "}"#, None, None),
            (
                r#"{"IFD0:DateTimeOriginal":"0000:00:00 00:00:00","ExifIFD:DateTimeOriginal":"0000:00:00 00:00:00"}"#,
                None,
                None,
            ),
            (
                r#"{"IFD0:DateTimeOriginal":"2026:10:26 08:46:28","ExifIFD:DateTimeOriginal":"2026:13:04 10:00:00"}"#,
                None,
                Some("2026:13:04 10:00:00"),
            ),
        ];
        for (json, expected_time, unreadable) in cases {
            let (read, values) = metadata_from_objects(
                Path::new("photo.dng"),
                &object(json),
                None,
                Sidecars::default(),
                FileKind::Dng,
                Fallback::default(),
            );
            assert_eq!(
                values.capture_time.map(|time| time.to_xmp()).as_deref(),
                expected_time,
                "{json}"
            );
            assert_eq!(
                read.reconciled
                    .suggested_date_created
                    .map(|date| date.to_xmp())
                    .as_deref(),
                expected_time,
                "{json}"
            );
            let notices: Vec<_> = unreadable
                .map(|text| Notice::Unreadable {
                    property: "photoshop:DateCreated".to_string(),
                    origin: Origin::Exif,
                    text: text.to_string(),
                })
                .into_iter()
                .collect();
            assert_eq!(read.reconciled.notices, notices, "{json}");
        }
    }

    #[test]
    fn variables_and_date_created_prefer_readable_primary_xmp_capture_time() {
        let exif = object(
            r#"{
                "ExifIFD:DateTimeOriginal": "2026:10:27 14:28:37",
                "ExifIFD:SubSecTimeOriginal": "252",
                "ExifIFD:OffsetTimeOriginal": "+01:00"
            }"#,
        );
        let sidecar = object(r#"{"XMP-exif:DateTimeOriginal": "2026:10:27 15:28:37+02:00"}"#);
        let date_only = object(r#"{"XMP-exif:DateTimeOriginal": "2026:10:27"}"#);
        let fraction_only = object(r#"{"XMP-exif:DateTimeOriginal": "2026:10:27 15:28:37.400"}"#);
        let mut embedded_xmp = exif.clone();
        embedded_xmp.extend(sidecar.clone());
        let cases = [
            (
                "sidecar XMP",
                "photo.ARW",
                FileKind::Raw,
                &exif,
                Some(&sidecar),
                "2026-10-27T15:28:37",
                "2026-10-27T15:28:37.252+02:00",
            ),
            (
                "absent sidecar",
                "photo.ARW",
                FileKind::Raw,
                &exif,
                None,
                "2026-10-27T14:28:37",
                "2026-10-27T14:28:37.252+01:00",
            ),
            (
                "JPEG XMP",
                "photo.JPG",
                FileKind::Jpeg,
                &embedded_xmp,
                None,
                "2026-10-27T15:28:37",
                "2026-10-27T15:28:37.252+02:00",
            ),
            (
                "camera XMP",
                "photo.ARW",
                FileKind::Raw,
                &embedded_xmp,
                None,
                "2026-10-27T14:28:37",
                "2026-10-27T14:28:37.252+01:00",
            ),
            (
                "date-only XMP",
                "photo.ARW",
                FileKind::Raw,
                &exif,
                Some(&date_only),
                "2026-10-27T14:28:37",
                "2026-10-27T14:28:37.252+01:00",
            ),
            (
                "XMP with fraction and no offset",
                "photo.ARW",
                FileKind::Raw,
                &exif,
                Some(&fraction_only),
                "2026-10-27T15:28:37",
                "2026-10-27T15:28:37.400+01:00",
            ),
        ];
        for (case, image, kind, file, sidecar, capture, suggested) in cases {
            let (read, values) = metadata_from_objects(
                Path::new(image),
                file,
                sidecar,
                Sidecars::default(),
                kind,
                Fallback::default(),
            );
            assert_eq!(values.capture_time.unwrap().to_xmp(), capture, "{case}");
            assert_eq!(
                read.reconciled.suggested_date_created.unwrap().to_xmp(),
                suggested,
                "{case}"
            );
            assert!(read.reconciled.notices.is_empty(), "{case}");
        }
    }

    /// The answer for a JPEG with all the tags in the file, and for a RAW with the XMP in its
    /// sidecar. They must be the same.
    fn jpeg_and_raw(image_tags: &str, xmp: &str) -> TimeAndPosition {
        let camera = object(image_tags);
        let xmp = object(xmp);
        let mut both = camera.clone();
        both.extend(xmp.clone());
        let read = |image: &str, file, sidecar, kind| {
            time_and_position(
                Path::new(image),
                file,
                sidecar,
                Sidecars::default(),
                kind,
                Fallback::default(),
            )
        };
        let jpeg = read("a.jpg", &both, None, FileKind::Jpeg);
        let raw = read("a.arw", &camera, Some(&xmp), FileKind::Raw);
        assert_eq!(jpeg, raw, "{camera:?} {xmp:?}");
        jpeg
    }

    /// 2026-10-27 `hour`:28:37.
    fn time(hour: u8, nanosecond: u32, zone: ImageZone) -> Option<ImageTime> {
        Some(ImageTime {
            year: 2026,
            month: 10,
            day: 27,
            hour,
            minute: 28,
            second: 37,
            nanosecond,
            zone,
        })
    }

    #[test]
    fn the_capture_time_comes_from_xmp_before_exif() {
        use ImageZone::{Minutes, Missing, Unreadable};
        const EXIF: &str = r#"{
            "ExifIFD:DateTimeOriginal": "2026:10:27 14:28:37",
            "ExifIFD:SubSecTimeOriginal": "25",
            "ExifIFD:OffsetTimeOriginal": "+01:00"
        }"#;
        const NO_ZONE: &str = r#"{"ExifIFD:DateTimeOriginal": "2026:10:27 14:28:37"}"#;
        const BAD_ZONE: &str = r#"{
            "ExifIFD:DateTimeOriginal": "2026:10:27 14:28:37",
            "ExifIFD:OffsetTimeOriginal": "abc"
        }"#;
        const QUARTER: u32 = 250_000_000;
        for (exif, xmp, expected) in [
            (EXIF, None, time(14, QUARTER, Minutes(60))),
            // An XMP zone goes before Exif's, and Exif's fills a missing one.
            (EXIF, Some("15:28:37"), time(15, QUARTER, Minutes(60))),
            (
                EXIF,
                Some("15:28:37+02:00"),
                time(15, QUARTER, Minutes(120)),
            ),
            (EXIF, Some("15:28:37.4Z"), time(15, 400_000_000, Minutes(0))),
            (EXIF, Some("15:28:37.0"), time(15, 0, Minutes(60))),
            (NO_ZONE, Some("15:28:37"), time(15, 0, Missing)),
            (NO_ZONE, Some("15:28:37+23:59"), time(15, 0, Minutes(1439))),
            (BAD_ZONE, None, time(14, 0, Unreadable)),
            (BAD_ZONE, Some("15:28:37"), time(15, 0, Unreadable)),
            (BAD_ZONE, Some("15:28:37Z"), time(15, 0, Minutes(0))),
            // A bad zone never gives way to the embedded time or zone (L7-Q14).
            (EXIF, Some("15:28:37-00:00"), time(15, QUARTER, Unreadable)),
            (EXIF, Some("15:28:37+1:00"), time(15, QUARTER, Unreadable)),
            (EXIF, Some("15:28:37.4CET"), time(15, QUARTER, Unreadable)),
            // An unusable XMP time does.
            (EXIF, Some("25:28:37+02:00"), time(14, QUARTER, Minutes(60))),
            (EXIF, Some(""), time(14, QUARTER, Minutes(60))),
            ("{}", Some("15:28:37"), time(15, 0, Missing)),
            ("{}", Some("25:28:37"), None),
            ("{}", None, None),
        ] {
            let xmp_json = xmp.map_or_else(
                || "{}".to_string(),
                |clock| format!(r#"{{"XMP-exif:DateTimeOriginal": "2026:10:27 {clock}"}}"#),
            );
            assert_eq!(
                jpeg_and_raw(exif, &xmp_json).capture_time,
                expected,
                "{exif} {xmp:?}"
            );
        }
    }

    #[test]
    fn exif_time_fraction_and_zone_are_read_separately() {
        use ImageZone::{Minutes, Missing, Unreadable};
        let read = |time: &str, fraction: &str, zone: &str| {
            jpeg_and_raw(
                &format!(
                    r#"{{"ExifIFD:DateTimeOriginal": "{time}",
                        "ExifIFD:SubSecTimeOriginal": "{fraction}",
                        "ExifIFD:OffsetTimeOriginal": "{zone}"}}"#
                ),
                "{}",
            )
            .capture_time
        };
        const TIME: &str = "2026:10:27 14:28:37";
        for (fraction, zone, expected) in [
            ("05 ", " -05:30\\u0000", time(14, 50_000_000, Minutes(-330))),
            ("", "", time(14, 0, Missing)),
            ("  ", "   :  ", time(14, 0, Missing)),
            ("\\u0000", "\\u0000\\u0000", time(14, 0, Missing)),
            ("x", "Z", time(14, 0, Minutes(0))),
            ("5", "-00:00", time(14, 500_000_000, Unreadable)),
            ("x", "+1:00", time(14, 0, Unreadable)),
        ] {
            assert_eq!(read(TIME, fraction, zone), expected, "{fraction} {zone}");
            let padded = format!(" {TIME}\\u0000");
            assert_eq!(read(&padded, fraction, zone), expected, "{fraction} {zone}");
        }
        for unusable in [
            "0000:00:00 00:00:00",
            "    :  :     :  :  ",
            "2026:13:27 14:28:37",
        ] {
            assert_eq!(read(unusable, "5", "+01:00"), None, "{unusable}");
        }
        let ifd0 = r#"{"IFD0:DateTimeOriginal": "2026:10:27 14:28:37"}"#;
        assert_eq!(jpeg_and_raw(ifd0, "{}").capture_time, time(14, 0, Missing));
    }

    /// The write of a matched position to an image with these tags, up to its write plan: once to a
    /// JPEG and once to a RAW with the XMP in its sidecar, which must be the same. The arguments
    /// are the plan's; none means that nothing is written.
    fn matched_write(
        image_tags: &str,
        xmp: &str,
        capture_time: ImageTime,
        keep_existing: bool,
    ) -> std::result::Result<Vec<String>, EditError> {
        let camera = object(image_tags);
        let xmp = object(xmp);
        let mut both = camera.clone();
        both.extend(xmp.clone());
        let write = |image: &str, file, sidecar, kind| {
            let read = undamaged(image, file, sidecar, kind).map_err(EditError::Read)?;
            let edits = [Edit::MatchedPosition {
                position: PositionEdit {
                    latitude: "59.5".to_string(),
                    longitude: "18.25".to_string(),
                    altitude: None,
                },
                capture_time,
                keep_existing,
            }];
            let edits = matched_edits(&edits, &read.held)?;
            let mut metadata = read.metadata.0.reconciled.metadata;
            apply_edits(&mut metadata, &edits)?;
            write_plan::plan(&metadata, &read.metadata.0.state, WriteSettings::default())
                .map(|plan| plan.args)
                .map_err(EditError::Plan)
        };
        let jpeg = write("a.jpg", both, None, FileKind::Jpeg);
        let raw = write("a.arw", camera, Some(xmp), FileKind::Raw);
        assert_eq!(format!("{jpeg:?}"), format!("{raw:?}"));
        jpeg
    }

    /// The write's own read of these answers from ExifTool.
    fn undamaged(
        image: &str,
        file: Map<String, Json>,
        sidecar: Option<Map<String, Json>>,
        kind: FileKind,
    ) -> Result<UndamagedRead> {
        let image = Path::new(image);
        let fallback = Fallback::default();
        let sidecars = Sidecars::default();
        let metadata =
            metadata_from_objects(image, &file, sidecar.as_ref(), sidecars, kind, fallback);
        undamaged_read(
            image,
            MetadataObjects {
                kind,
                file,
                sidecar,
                metadata,
            },
            fallback,
        )
    }

    const MATCHED_TIME: &str = r#""ExifIFD:DateTimeOriginal": "2026:10:27 14:28:37",
        "ExifIFD:SubSecTimeOriginal": "25", "ExifIFD:OffsetTimeOriginal": "+01:00""#;

    #[test]
    fn a_matched_position_needs_the_capture_time_it_was_matched_by() {
        const QUARTER: u32 = 250_000_000;
        let matched = time(14, QUARTER, ImageZone::Minutes(60)).unwrap();
        const POSITION: &str = r#""GPS:GPSLatitude": "33.5", "GPS:GPSLatitudeRef": "S",
            "GPS:GPSLongitude": "151.25", "GPS:GPSLongitudeRef": "E""#;
        for (tags, same) in [
            (MATCHED_TIME.to_string(), true),
            (MATCHED_TIME.replace("14:28:37", "14:28:38"), false),
            (MATCHED_TIME.replace("2026:10:27", "2025:10:27"), false),
            (MATCHED_TIME.replace(r#""25""#, r#""26""#), false),
            (MATCHED_TIME.replace(r#""25""#, r#""""#), false),
            (MATCHED_TIME.replace("+01:00", "+02:00"), false),
            (MATCHED_TIME.replace("+01:00", ""), false),
            (MATCHED_TIME.replace("+01:00", "abc"), false),
            (r#""IFD0:Make": "SONY""#.to_string(), false),
        ] {
            for keep_existing in [true, false] {
                for (position, writes) in [("", true), (POSITION, !keep_existing)] {
                    let comma = if position.is_empty() { "" } else { "," };
                    let image = format!("{{{tags}{comma}{position}}}");
                    let result = matched_write(&image, "{}", matched, keep_existing);
                    if same {
                        assert_eq!(!result.unwrap().is_empty(), writes, "{image}");
                    } else {
                        assert!(
                            matches!(result, Err(EditError::CaptureTimeChanged)),
                            "{keep_existing} {image}: {result:?}"
                        );
                    }
                }
            }
        }
        // The time in the XMP is the one in use.
        let xmp = r#"{"XMP-exif:DateTimeOriginal": "2026:10:27 15:28:37"}"#;
        let result = matched_write(&format!("{{{MATCHED_TIME}}}"), xmp, matched, false);
        assert!(matches!(result, Err(EditError::CaptureTimeChanged)));
    }

    #[test]
    fn a_matched_position_without_an_altitude_removes_the_old_one() {
        let matched = time(14, 250_000_000, ImageZone::Minutes(60)).unwrap();
        for latitude in ["55.5", "95"] {
            let position = format!(
                r#""GPSLatitude": "{latitude}", "GPSLongitude": "10",
                   "GPSAltitude": "123", "GPSAltitudeRef": "0""#
            );
            let xmp = format!(
                r#"{{{}, "XMP-iptcExt:LocationCreated": [{{"City": "Lund", {position}}}]}}"#,
                position.replace(r#""GPS"#, r#""XMP-exif:GPS"#)
            );
            let image = format!("{{{MATCHED_TIME}}}");
            assert_eq!(
                matched_write(&image, &xmp, matched, true).unwrap(),
                Vec::<String>::new()
            );
            let args = matched_write(&image, &xmp, matched, false).unwrap();
            for wanted in [
                "-XMP-exif:GPSLatitude=59.5",
                "-XMP-exif:GPSLongitude=18.25",
                "-XMP-exif:GPSAltitude=",
                "-XMP-exif:GPSAltitudeRef=",
            ] {
                assert!(args.iter().any(|arg| arg == wanted), "{wanted}: {args:?}");
            }
            let location = args
                .iter()
                .find(|arg| arg.contains("LocationCreated"))
                .unwrap();
            assert!(
                location.contains("Lund") && location.contains("59.5"),
                "{location}"
            );
            assert!(!location.contains("Altitude"), "{location}");
        }
    }

    #[test]
    fn the_write_of_a_matched_position_refuses_damage() {
        const CUT_OFF: &str = r#"{"File:MIMEType": "application/rdf+xml",
            "ExifTool:Warning": "XMP format error (no closing tag for rdf:RDF)"}"#;
        let image = |more: &str| object(&format!(r#"{{{MATCHED_TIME}, {more}}}"#));
        let good = image(r#""File:MIMEType": "image/jpeg""#);
        let read = |file: &Map<String, Json>, sidecar: Option<&str>| {
            undamaged("a.arw", file.clone(), sidecar.map(object), FileKind::Raw)
                .map(|read| read.held)
                .map_err(|error| error.to_string())
        };
        assert_eq!(
            read(&good, Some(r#"{"File:MIMEType": "application/rdf+xml"}"#)),
            Ok(TimeAndPosition {
                capture_time: time(14, 250_000_000, ImageZone::Minutes(60)),
                position: ImagePosition::Missing,
            })
        );
        for (file, sidecar, reason) in [
            (
                image(r#""ExifTool:Error": "File is empty""#),
                None,
                "File is empty",
            ),
            (
                image(r#""File:MIMEType": "text/plain""#),
                None,
                "text/plain",
            ),
            (
                image(r#""ExifTool:Warning": "Bad GPS directory""#),
                None,
                "Bad GPS",
            ),
            (good.clone(), Some(CUT_OFF), "XMP format error"),
            (
                good.clone(),
                Some(r#"{"ExifTool:Error": "File is empty"}"#),
                "File is empty",
            ),
            (
                good.clone(),
                Some(r#"{"File:MIMEType": "text/plain"}"#),
                "text/plain",
            ),
        ] {
            let error = read(&file, sidecar).unwrap_err();
            assert!(error.contains(reason), "{error}");
        }
    }

    #[test]
    fn the_xmp_inside_a_raw_gives_neither_time_nor_position() {
        let file = object(
            r#"{"XMP-exif:DateTimeOriginal": "2026:10:27 15:28:37",
                "XMP-exif:GPSLatitude": "51", "XMP-exif:GPSLongitude": "17"}"#,
        );
        for sidecar in [None, Some(&Map::new())] {
            let read = time_and_position(
                Path::new("a.arw"),
                &file,
                sidecar,
                Sidecars::default(),
                FileKind::Raw,
                Fallback::default(),
            );
            assert_eq!(read.capture_time, None);
            assert_eq!(read.position, ImagePosition::Missing);
        }
    }

    #[test]
    fn a_position_is_found_missing_or_unusable() {
        use ImagePosition::{Missing, Unusable};
        const CAMERA: &str = r#"{"GPS:GPSLatitude": "33.5", "GPS:GPSLatitudeRef": "S",
            "GPS:GPSLongitude": "151.25", "GPS:GPSLongitudeRef": "E"}"#;
        const BLANK_CAMERA: &str = r#"{"GPS:GPSLatitude": " ", "GPS:GPSLatitudeRef": "\u0000",
            "GPS:GPSLongitude": "", "GPS:GPSLongitudeRef": " "}"#;
        const LOCATION: &str = r#"{"XMP-iptcExt:LocationCreated":
            [{"GPSLatitude": "55.5", "GPSLongitude": "-13.25"}]}"#;
        let found = |latitude, longitude, origin| ImagePosition::Found {
            latitude,
            longitude,
            origin,
        };
        let camera = found(-33.5, 151.25, PositionOrigin::Camera);
        let added = found(55.5, -13.25, PositionOrigin::Added);
        for (image, xmp, expected) in [
            ("{}", "{}", Missing),
            (CAMERA, "{}", camera),
            (BLANK_CAMERA, "{}", Missing),
            (r#"{"GPS:GPSLatitude": "33.5"}"#, "{}", Unusable),
            (
                r#"{"GPS:GPSLatitude": "undef", "GPS:GPSLongitude": "undef"}"#,
                "{}",
                Unusable,
            ),
            // Primary XMP GPS.
            (
                CAMERA,
                r#"{"XMP-exif:GPSLatitude": "55.5", "XMP-exif:GPSLongitude": "-13.25"}"#,
                added,
            ),
            (
                CAMERA,
                r#"{"XMP-exif:GPSLatitude": "-33.5", "XMP-exif:GPSLongitude": "151.25"}"#,
                camera,
            ),
            (
                CAMERA,
                r#"{"XMP-exif:GPSLatitude": " ", "XMP-exif:GPSLongitude": "\u0000"}"#,
                camera,
            ),
            (CAMERA, r#"{"XMP-exif:GPSLatitude": "55.5"}"#, Unusable),
            (
                CAMERA,
                r#"{"XMP-exif:GPSLatitude": "95", "XMP-exif:GPSLongitude": "10"}"#,
                Unusable,
            ),
            (
                "{}",
                r#"{"XMP-exif:GPSLatitude": "abc", "XMP-exif:GPSLongitude": "10",
                    "XMP-iptcExt:LocationCreated":
                        [{"GPSLatitude": "55.5", "GPSLongitude": "-13.25"}]}"#,
                Unusable,
            ),
            // The first entry of Location Created.
            ("{}", LOCATION, added),
            (CAMERA, LOCATION, added),
            (
                "{}",
                r#"{"XMP-iptcExt:LocationCreated": [{"GPSLatitude": "55.5"}]}"#,
                Unusable,
            ),
            (
                "{}",
                r#"{"XMP-iptcExt:LocationCreated":
                    {"GPSLatitude": "95", "GPSLongitude": "10"}}"#,
                Unusable,
            ),
            (
                CAMERA,
                r#"{"XMP-iptcExt:LocationCreated": [{"GPSLatitude": "55.5"}]}"#,
                camera,
            ),
            (
                "{}",
                r#"{"XMP-iptcExt:LocationCreated":
                    [{"City": "Lund", "GPSLatitude": " ", "GPSLongitude": ""}]}"#,
                Missing,
            ),
            (
                "{}",
                r#"{"XMP-iptcExt:LocationCreated": [{"City": "Lund"},
                    {"GPSLatitude": "95", "GPSLongitude": "10"}]}"#,
                Missing,
            ),
        ] {
            assert_eq!(jpeg_and_raw(image, xmp).position, expected, "{image} {xmp}");
            // The write of a matched position decides by the same values.
            let mut timed = object(image);
            timed.extend(object(&format!("{{{MATCHED_TIME}}}")));
            let timed = Json::Object(timed).to_string();
            let matched = time(14, 250_000_000, ImageZone::Minutes(60)).unwrap();
            for keep_existing in [true, false] {
                let args = matched_write(&timed, xmp, matched, keep_existing).unwrap();
                assert_eq!(
                    !args.is_empty(),
                    !keep_existing || expected == Missing,
                    "{keep_existing} {image} {xmp}"
                );
            }
        }
    }

    #[test]
    fn joined_answers_keep_the_objects_and_messages_of_both_calls() {
        let answer = |read: &str, missing: &str| BatchAnswer {
            objects: HashMap::from([(source_key(read), Map::new())]),
            stderr: format!("Error: File not found - {missing}\n"),
        };
        let joined: std::result::Result<_, String> =
            Ok(answer("a.jpg", "b.jpg").joined(answer("c.cr3", "d.cr3")));
        for read in ["a.jpg", "c.cr3"] {
            assert!(batch_object(&joined, Path::new(read)).is_ok(), "{read}");
        }
        for missing in ["b.jpg", "d.cr3"] {
            let error = batch_object(&joined, Path::new(missing)).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("ExifTool: Error: File not found - {missing}")
            );
        }
    }

    #[test]
    fn damaged_images_and_sidecars_are_errors() {
        let good = object(r#"{"File:MIMEType": "image/jpeg", "ExifTool:Warning": "[minor] x"}"#);
        let good_sidecar = object(r#"{"File:MIMEType": "application/rdf+xml"}"#);
        let check = |file: &Map<String, Json>, sidecar: Option<&Map<String, Json>>| {
            let image = Path::new("a.arw");
            check_readable(image, file, sidecar)
                .and_then(|()| check_undamaged(image, file, sidecar))
                .map_err(|error| error.to_string())
        };
        assert_eq!(check(&good, None), Ok(()));
        assert_eq!(check(&good, Some(&good_sidecar)), Ok(()));
        for (damaged, reason) in [
            (r#"{"ExifTool:Error": "File is empty"}"#, "File is empty"),
            (r#"{"File:MIMEType": "text/plain"}"#, "(text/plain)"),
            (
                r#"{"File:MIMEType": "image/jpeg",
                    "ExifTool:Warning": "XMP format error (no closing tag for rdf:RDF)"}"#,
                "XMP format error",
            ),
        ] {
            let damaged = object(damaged);
            for result in [check(&damaged, None), check(&good, Some(&damaged))] {
                let error = result.unwrap_err();
                assert!(error.contains("a.arw") && error.contains(reason), "{error}");
            }
        }
    }

    #[test]
    fn only_warnings_about_lost_times_and_positions_are_damage() {
        for damage in [
            "XMP format error (no closing tag for rdf:RDF) [x2]",
            "Bad IFD0 directory",
            "Bad ExifIFD directory",
            "Bad GPS directory",
            "Error reading value for ExifIFD entry 0, ID 0x9003 DateTimeOriginal",
            "Error reading value for GPS entry 3, ID 0x0004 GPSLongitude",
            "[Minor] Too many warnings -- GPS parsing aborted",
            "Bad format (77) for GPS entry 2",
            "Bad ExifOffset SubDirectory start",
            "Bad GPSInfo SubDirectory start",
            "Bad offset for IFD0 GPSInfo",
            "Invalid size (4026531844) for IFD0 tag 0x8825 GPSInfo",
            "Suspicious GPS offset for GPSLatitudeRef",
        ] {
            assert!(is_damage(damage), "{damage}");
        }
        for other in [
            "Missing JPEG SOS",
            "IPTCDigest is not current. XMP may be out of sync",
            "[minor] Bad MakerNotes directory",
            "[minor] Error reading value for IFD0 entry 40, ID 0xc519 HasselbladXML",
            "Bad IFD1 directory",
            "Bad SubIFD directory",
            "Bad InteropIFD directory",
            "Error reading value for IFD1 entry 3, ID 0x0201 ThumbnailOffset",
            "Bad PreviewIFD SubDirectory start",
            "Bad offset for ExifIFD UserComment",
            "Bad format (77) for IFD0 entry 2",
            "Invalid size (4026531844) for ExifIFD tag 0x9286 UserComment",
        ] {
            assert!(!is_damage(other), "{other}");
        }
    }

    #[test]
    fn the_warning_option_keeps_the_damage_warnings() {
        let option = no_warning_but_damage();
        assert!(
            option.starts_with("NoWarning=^(?!XMP format error|"),
            "{option}"
        );
        assert!(
            option.contains(r"|Bad format \(.*\) for GPS entry|Bad IFD0 directory|"),
            "{option}"
        );
        assert!(!option.contains(['{', '}', '\n']), "{option}");
        // Every other character of the list stands for itself in the pattern.
        for warning in damage_warnings() {
            assert!(
                warning
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || " -()*".contains(c)),
                "{warning}"
            );
            assert!(is_damage(&warning.replace('*', "x")), "{warning}");
        }
    }

    fn text(text: &str) -> Value {
        Value::Text(text.to_string())
    }

    fn lang_alt(entries: &[(&str, &str)]) -> Value {
        Value::LangAlt(LangAlt::from_entries(
            entries
                .iter()
                .map(|(language, text)| (language.to_string(), text.to_string()))
                .collect(),
        ))
    }

    fn structure(fields: Vec<(&str, Value)>) -> StructValue {
        StructValue {
            fields: fields
                .into_iter()
                .map(|(id, value)| (id.to_string(), value))
                .collect(),
        }
    }

    fn value_of<'a>(read: &'a XmpRead, id: &str) -> Option<&'a Value> {
        read.values
            .iter()
            .find(|(property, _)| property == id)
            .map(|(_, value)| value)
    }

    #[test]
    fn qualified_lists_finds_a_qualifier_key() {
        let object = object(
            r#"{"XMP-dc:Subject": ["San Francisco", "cat"], "XMP-dc:SubjectType": "location"}"#,
        );
        assert_eq!(qualified_lists(&object), ["dc:subject"]);
    }

    #[test]
    fn qualified_lists_ignores_other_properties_and_languages() {
        let object = object(
            r#"{"XMP-iptcExt:PersonInImage": ["A"],
                "XMP-iptcExt:PersonInImageWDetails": [{"PersonName": "A"}],
                "XMP-dc:Title-sv": "Titel",
                "XMP-dc:Subject": ["cat"]}"#,
        );
        assert_eq!(qualified_lists(&object), Vec::<&str>::new());
    }

    #[test]
    fn xmp_present_finds_a_rating_percentage_and_a_flat_hierarchy() {
        let present = xmp_present(&object(r#"{"XMP-xmp:RatingPercent": "50"}"#));
        assert!(present.rating_percent);
        assert!(!present.flat_hierarchical_subject);
        let flat = |json: &str| xmp_present(&object(json)).flat_hierarchical_subject;
        assert!(flat(r#"{"XMP-lr:HierarchicalSubject": ["a", "b"]}"#));
        assert!(flat(r#"{"XMP-lr:HierarchicalSubject": "a"}"#));
        assert!(!flat(r#"{"XMP-lr:HierarchicalSubject": ["a", "x|y"]}"#));
        assert!(!flat(r#"{"XMP-lr:HierarchicalSubject": []}"#));
        assert!(!flat(
            r#"{"XMP-lr:HierarchicalSubject": ["a"], "XMP-lr:HierarchicalSubjectLang": "sv"}"#
        ));
        assert!(!xmp_present(&object(r#"{"XMP-lr:HierarchicalSubject": ["a"]}"#)).rating_percent);
        assert_eq!(xmp_present(&object("{}")), XmpPresent::default());
    }

    /// The entries that only the hierarchical list has, for a JPEG with this XMP and for a RAW
    /// with it in its sidecar, which must be the same.
    fn own_entries(xmp: &str) -> Vec<String> {
        let xmp = object(xmp);
        let own = |image: &str, file, sidecar, kind| {
            undamaged(image, file, sidecar, kind)
                .unwrap()
                .metadata
                .0
                .state
                .xmp_present
                .own_hierarchical_entries
        };
        let jpeg = own("a.jpg", xmp.clone(), None, FileKind::Jpeg);
        let raw = own("a.arw", Map::new(), Some(xmp), FileKind::Raw);
        assert_eq!(jpeg, raw);
        jpeg
    }

    #[test]
    fn the_entries_that_only_a_flat_hierarchy_has_are_its_own() {
        for (keywords, hierarchy, own) in [
            (r#"["a", "b"]"#, r#"["a", "b"]"#, &[][..]),
            // In the file's order, each once.
            (
                r#"["a", "b"]"#,
                r#"["z", "b", "x", "a", "z", "b"]"#,
                &["z", "x"],
            ),
            (r#"["a", "a"]"#, r#"["a", "x"]"#, &["x"]),
            // One text, not a list.
            (r#"["a"]"#, r#""x""#, &["x"]),
            (r#"["a"]"#, r#""a""#, &[]),
            // The keywords as one text are refused, so the user has seen none.
            (r#""a""#, r#"["a", "x"]"#, &["a", "x"]),
            // An entry with a comma is seen as its pieces.
            (r#"["a, b"]"#, r#"["b", "a", "a,b", "c"]"#, &["c"]),
            (r#"["a", "b"]"#, r#"["a, b", "a, x"]"#, &["a, x"]),
            // Exact text: another case and another Unicode form are other entries.
            (
                r#"["a", "\u00e5"]"#,
                r#"["A", "a\u030a"]"#,
                &["A", "a\u{30a}"],
            ),
            (r#"["a"]"#, r#"[" a", "a ", " x"]"#, &[" x"]),
            // Nothing but white space or commas is no entry, in either list.
            (
                r#"["a"]"#,
                r#"["", " ", "\t", "\u00a0", " , ", "x"]"#,
                &["x"],
            ),
            (r#"["", " "]"#, r#"[" ", "x"]"#, &["x"]),
            (r#"["a"]"#, r#"["x\ny"]"#, &["x\ny"]),
            // With levels the list is not touched, so it has none.
            (r#"["a"]"#, r#"["x", "b|c"]"#, &[]),
        ] {
            let xmp = format!(
                r#"{{"XMP-dc:Subject": {keywords}, "XMP-lr:HierarchicalSubject": {hierarchy}}}"#
            );
            assert_eq!(own_entries(&xmp), own, "{xmp}");
        }
        assert_eq!(
            own_entries(r#"{"XMP-lr:HierarchicalSubject": ["x", "a"]}"#),
            ["x", "a"]
        );
        assert_eq!(own_entries(r#"{"XMP-dc:Subject": ["a"]}"#), [""; 0]);
        let qualified = r#"{"XMP-dc:Subject": ["a"], "XMP-lr:HierarchicalSubject": ["x"],
            "XMP-lr:HierarchicalSubjectLang": "sv"}"#;
        assert_eq!(own_entries(qualified), [""; 0]);
    }

    /// The keywords of the camera's XMP inside a RAW are the file's, also where the sidecar has
    /// others and there is a conflict. The camera's own hierarchical list is not looked at.
    #[test]
    fn the_keywords_inside_a_raw_are_not_the_hierarchys_own() {
        let camera = object(
            r#"{"XMP-dc:Subject": ["camera"], "XMP-lr:HierarchicalSubject": ["other", "x"]}"#,
        );
        let hierarchy = r#""XMP-lr:HierarchicalSubject": ["camera", "side", "x"]"#;
        for (sidecar, own) in [
            (Some(format!("{{{hierarchy}}}")), &["side", "x"][..]),
            (
                Some(format!(r#"{{"XMP-dc:Subject": ["side"], {hierarchy}}}"#)),
                &["x"],
            ),
            (None, &[]),
        ] {
            let sidecar = sidecar.map(|json| object(&json));
            let read = undamaged("a.arw", camera.clone(), sidecar, FileKind::Raw).unwrap();
            let state = read.metadata.0.state;
            assert_eq!(state.xmp_present.own_hierarchical_entries, own);
        }
    }

    #[test]
    fn every_value_of_a_conflict_and_a_keyword_cut_in_iim_are_the_files_keywords() {
        let list = |items: &[&str]| Value::List(items.iter().map(|i| i.to_string()).collect());
        let metadata = |origin, items: &[&str]| {
            let mut metadata = Metadata::new();
            metadata.insert_read(KEYWORDS, list(items), origin).unwrap();
            metadata
        };
        for rule in [ConflictRule::Xmp, ConflictRule::Iim, ConflictRule::Open] {
            let mut both = metadata(Origin::XmpEmbedded, &["xmp"]);
            both.add_conflict(Conflict {
                property: KEYWORDS.to_string(),
                values: vec![
                    (Origin::XmpEmbedded, list(&["xmp"])),
                    (Origin::Iim, list(&["iim"])),
                ],
                rule,
            });
            // Another property's conflict does not count.
            both.add_conflict(Conflict {
                property: "dc:creator".to_string(),
                values: vec![(Origin::Iim, list(&["x"]))],
                rule,
            });
            assert_eq!(
                own_hierarchical_entries(&["iim", "x", "xmp"], &both),
                ["x"],
                "{rule:?}"
            );
        }

        let full = format!("{}å and more, with a comma", "k".repeat(63));
        let cut = "k".repeat(63);
        let own = |origin| own_hierarchical_entries(&[&full, "x"], &metadata(origin, &["a", &cut]));
        assert_eq!(own(Origin::Iim), ["x"]);
        // XMP has no limit, so there the longer text is another keyword.
        assert_eq!(own(Origin::XmpEmbedded), [full.as_str(), "x"]);
    }

    #[test]
    fn base64_decodes_the_rfc_4648_vectors() {
        for (encoded, decoded) in [
            ("", ""),
            ("Zg==", "f"),
            ("Zm8=", "fo"),
            ("Zm9v", "foo"),
            ("Zm9vYg==", "foob"),
            ("Zm9vYmE=", "fooba"),
            ("Zm9vYmFy", "foobar"),
        ] {
            assert_eq!(
                decode_base64(encoded),
                Ok(decoded.as_bytes().to_vec()),
                "{encoded:?}"
            );
        }
        // The whole alphabet, including `+` and `/`.
        assert_eq!(decode_base64("+/+/"), Ok(vec![0xfb, 0xff, 0xbf]));
        assert_eq!(
            decode_base64("AAECAwQFBgcICQoLDA0ODw=="),
            Ok((0u8..16).collect())
        );
    }

    #[test]
    fn invalid_base64_is_an_error_and_never_a_panic() {
        for encoded in [
            "Z", "Zg", "Zg=", "Zm9vY", "Z===", "====", "Zg==Zg==", "Z=g=", "=Zg=", "Zm9v!A==",
            "Zm 9", "Zm-_", "äbc", "Zm9v\n",
        ] {
            assert_eq!(decode_base64(encoded), Err(InvalidBase64), "{encoded:?}");
        }
    }

    /// A hand-written ExifTool answer: a Lang Alt in three languages (not in alphabetical order),
    /// a list, a structure, a list of structures with a Lang Alt field, a date, a number, a text
    /// of digits, and keys the table does not know.
    const XMP_JSON: &str = r#"{
        "SourceFile": "a.jpg",
        "XMP-x:XMPToolkit": "Image::ExifTool 13.59",
        "XMP-dc:Description-sv": "Hej",
        "XMP-dc:Description": "Hello",
        "XMP-dc:Description-en-US": "Hi",
        "XMP-dc:Subject": ["k2", "k1"],
        "XMP-iptcCore:CreatorContactInfo": {
            "CiEmailWork": "a@b.se",
            "CiAdrCity": "Göteborg",
            "CiUnknown": "kept in the file"
        },
        "XMP-iptcExt:LocationCreated": [{
            "City": "Malmö",
            "LocationName": "Torget",
            "LocationName-sv": "Torget sv"
        }, {
            "City": "Lund"
        }],
        "XMP-photoshop:DateCreated": "2026:11:04 10:15:30.5+01:00",
        "XMP-photoshop:Headline": "1984",
        "XMP-xmp:Rating": "2.5",
        "XMP-foo:Bar": "unknown"
    }"#;

    #[test]
    fn json_becomes_values_of_the_model() {
        let read = xmp_values(&object(XMP_JSON));

        assert_eq!(
            value_of(&read, "dc:description"),
            Some(&lang_alt(&[
                ("sv", "Hej"),
                ("x-default", "Hello"),
                ("en-US", "Hi")
            ])),
            "the order of the JSON object is kept"
        );
        assert_eq!(
            value_of(&read, "dc:subject"),
            Some(&Value::List(vec!["k2".to_string(), "k1".to_string()]))
        );
        assert_eq!(
            value_of(&read, "Iptc4xmpCore:CreatorContactInfo"),
            Some(&Value::Struct(structure(vec![
                ("Iptc4xmpCore:CiAdrCity", text("Göteborg")),
                ("Iptc4xmpCore:CiEmailWork", text("a@b.se")),
            ])))
        );
        assert_eq!(
            value_of(&read, "Iptc4xmpExt:LocationCreated"),
            Some(&Value::StructList(vec![
                structure(vec![
                    (
                        "Iptc4xmpExt:LocationName",
                        lang_alt(&[("x-default", "Torget"), ("sv", "Torget sv")])
                    ),
                    ("Iptc4xmpExt:City", text("Malmö")),
                ]),
                structure(vec![("Iptc4xmpExt:City", text("Lund"))]),
            ]))
        );
        assert_eq!(
            value_of(&read, "photoshop:DateCreated"),
            Some(&Value::Date(IptcDate {
                year: 2026,
                month: Some(11),
                day: Some(4),
                time: Some(Time {
                    hour: 10,
                    minute: 15,
                    second: Some(30),
                    fraction: Some("5".to_string()),
                    zone: Some(Zone::Offset(60)),
                }),
            }))
        );
        assert_eq!(
            value_of(&read, "photoshop:Headline"),
            Some(&text("1984")),
            "a quoted number for a text property stays text"
        );
        assert_eq!(
            value_of(&read, "xmp:Rating"),
            Some(&Value::Number("2.5".to_string()))
        );
        assert_eq!(read.values.len(), 7, "unknown keys are ignored: {read:?}");
        assert!(read.unreadable.is_empty());
    }

    #[test]
    fn a_bare_json_number_becomes_a_number_with_its_text() {
        let read = xmp_values(&object(r#"{"XMP-xmp:Rating": 2.5, "XMP-dc:Subject": [7]}"#));
        assert_eq!(
            value_of(&read, "xmp:Rating"),
            Some(&Value::Number("2.5".to_string()))
        );
        assert_eq!(
            value_of(&read, "dc:subject"),
            Some(&Value::List(vec!["7".to_string()]))
        );
    }

    #[test]
    fn an_unreadable_date_is_reported_with_its_text_and_left_out() {
        let read = xmp_values(&object(
            r#"{
                "XMP-photoshop:DateCreated": "2026-11-04",
                "XMP-iptcExt:ArtworkOrObject": [{"AODateCreated": "yesterday", "AOTitle": "T"}]
            }"#,
        ));
        assert_eq!(value_of(&read, "photoshop:DateCreated"), None);
        assert_eq!(
            value_of(&read, "Iptc4xmpExt:ArtworkOrObject"),
            Some(&Value::StructList(vec![structure(vec![(
                "Iptc4xmpExt:AOTitle",
                lang_alt(&[("x-default", "T")])
            )])]))
        );
        // In the order of the property table, where Artwork or Object comes first.
        assert_eq!(
            read.unreadable,
            [
                (
                    "Iptc4xmpExt:ArtworkOrObject/Iptc4xmpExt:AODateCreated".to_string(),
                    "yesterday".to_string()
                ),
                (
                    "photoshop:DateCreated".to_string(),
                    "2026-11-04".to_string()
                ),
            ]
        );
    }

    #[test]
    fn an_empty_date_is_absent_and_not_reported() {
        let read = xmp_values(&object(r#"{"XMP-photoshop:DateCreated": " "}"#));
        assert!(read.values.is_empty());
        assert!(read.unreadable.is_empty());
    }

    #[test]
    fn a_value_that_cannot_be_built_is_refused_by_the_reconciliation() {
        let read = xmp_values(&object(
            r#"{
                "XMP-photoshop:City": {"x": "y"},
                "XMP-photoshop:Headline": ["a", {"b": "c"}],
                "XMP-dc:Subject": "one",
                "XMP-xmp:Rating": "high",
                "XMP-iptcCore:CreatorContactInfo": "text",
                "XMP-iptcExt:LocationCreated": [1, {"City": "Lund"}],
                "XMP-dc:Title": {"x-default": "not a Lang Alt in this form"}
            }"#,
        ));
        let reconciled = reconcile(Readings {
            kind: FileKind::Jpeg,
            xmp: read.values,
            xmp_gps: Default::default(),
            camera_xmp: Vec::new(),
            iim: None,
            exif: ExifFields::default(),
        });
        let mut refused: Vec<&str> = reconciled
            .notices
            .iter()
            .filter_map(|notice| match notice {
                Notice::Refused {
                    property,
                    origin: Origin::XmpEmbedded,
                    error: ValueError::Kind { .. },
                } => Some(property.as_str()),
                _ => None,
            })
            .collect();
        refused.sort_unstable();
        assert_eq!(
            refused,
            [
                "Iptc4xmpCore:CreatorContactInfo",
                "Iptc4xmpExt:LocationCreated",
                "dc:subject",
                "dc:title",
                "photoshop:City",
                "photoshop:Headline",
                "xmp:Rating",
            ]
        );
        assert_eq!(reconciled.metadata, crate::value::Metadata::new());
    }

    #[test]
    fn the_digest_cases() {
        assert_eq!(iim_digest(Some("ab12"), Some("ab12")), IimDigest::Matches);
        assert_eq!(iim_digest(Some("ab12"), Some("cd34")), IimDigest::Differs);
        assert_eq!(iim_digest(None, Some("cd34")), IimDigest::Missing);
        assert_eq!(iim_digest(None, None), IimDigest::Missing);
        assert_eq!(iim_digest(Some("ab12"), None), IimDigest::Differs);
    }

    /// The IIM block ExifTool 13.59 wrote for City "Göteborg" and Keywords k1, k2 with
    /// `CodedCharacterSet=UTF8`.
    const IIM_BLOCK: &str =
        "base64:HAFaAAMbJUccAQAAAgAEHAIZAAJrMRwCGQACazIcAloACUfDtnRlYm9yZxwCAAACAAQ=";

    #[test]
    fn the_iim_block_is_decoded_into_values_with_its_digest() {
        let json = format!(
            r#"{{"IPTC:IPTC": "{IIM_BLOCK}",
                "Photoshop:IPTCDigest": "bf58d828d4da0bcfdd224dd4b9a1a136",
                "File:CurrentIPTCDigest": "bf58d828d4da0bcfdd224dd4b9a1a136"}}"#
        );
        let (read, notice) = iim_read(&object(&json), Fallback::Windows1252);
        assert_eq!(notice, None);
        let Some(read) = read else {
            panic!("no IIM read");
        };
        assert_eq!(read.digest, IimDigest::Matches);
        assert_eq!(read.values.charset, CodedCharset::Utf8);
        assert_eq!(
            read.values.values,
            [
                (
                    "dc:subject".to_string(),
                    Value::List(vec!["k1".to_string(), "k2".to_string()])
                ),
                ("photoshop:City".to_string(), text("Göteborg")),
            ]
        );
    }

    #[test]
    fn an_unreadable_iim_block_is_a_file_notice_and_no_iim() {
        // A dataset that claims 9 bytes where only 2 follow.
        let (read, notice) = iim_read(
            &object(r#"{"IPTC:IPTC": "base64:HAJaAAlhYg=="}"#),
            Fallback::Windows1252,
        );
        assert_eq!(read, None);
        assert!(
            matches!(notice, Some(FileNotice::IimBlockUnreadable(_))),
            "{notice:?}"
        );
        let (read, notice) = iim_read(
            &object(r#"{"IPTC:IPTC": "base64:not base64"}"#),
            Fallback::Windows1252,
        );
        assert_eq!(read, None);
        assert!(
            matches!(notice, Some(FileNotice::IimBlockUnreadable(_))),
            "{notice:?}"
        );
        assert_eq!(
            iim_read(&object(r#"{"XMP-dc:Title": "x"}"#), Fallback::Windows1252),
            (None, None)
        );
    }

    #[test]
    fn iim_text_without_a_declared_encoding_uses_the_fallback() {
        // City "Malmö" in Windows-1252 without 1:90: decoded by the fallback and marked converted.
        let json = r#"{"IPTC:IPTC": "base64:HAJaAAVNYWxt9g=="}"#;
        let (read, _) = iim_read(&object(json), Fallback::Windows1252);
        let Some(read) = read else {
            panic!("no IIM read");
        };
        assert_eq!(read.digest, IimDigest::Missing);
        assert_eq!(
            read.values.values,
            [("photoshop:City".to_string(), text("Malmö"))]
        );
        assert_eq!(
            read.values.notices,
            [IimNotice::Converted {
                property: "photoshop:City".to_string()
            }]
        );
    }

    #[test]
    fn copyright_parts_are_joined_with_a_line_feed() {
        assert_eq!(
            join_copyright("Photographer\0Editor\0"),
            "Photographer\nEditor"
        );
        assert_eq!(join_copyright("© A\0\0  \0"), "© A");
        assert_eq!(join_copyright("© A"), "© A");
        assert_eq!(join_copyright(" \0Editor"), " \nEditor");

        let exif = exif_fields(
            &object(r#"{"IFD0:Copyright": "© A\u0000© B\u0000", "IFD0:Artist": " \u0000"}"#),
            Fallback::Windows1252,
        );
        assert_eq!(exif.copyright.as_deref(), Some("© A\n© B"));
        assert_eq!(exif.artist, None, "a blank value is None");
        let blank = exif_fields(
            &object(r#"{"IFD0:Copyright": "\u0000 \u0000"}"#),
            Fallback::Windows1252,
        );
        assert_eq!(blank.copyright, None);
    }

    #[test]
    fn exif_bytes_that_are_not_utf8_are_decoded_by_the_fallback() {
        // "Café €" in Windows-1252: 43 61 66 E9 20 80.
        let json = object(
            r#"{
                "IFD0:Artist": "base64:Q2Fm6SCA",
                "IFD0:ImageDescription": "Plain",
                "ExifIFD:Photographer": "Åsa",
                "ExifIFD:ImageUniqueID": "0123abcd",
                "ExifIFD:DateTimeOriginal": "2026:11:04 10:15:30",
                "ExifIFD:SubSecTimeOriginal": "050",
                "ExifIFD:OffsetTimeOriginal": "+01:00",
                "XMP-tiff:Artist": "not Exif"
            }"#,
        );
        let exif = exif_fields(&json, Fallback::Windows1252);
        assert_eq!(
            exif,
            ExifFields {
                image_description: Some("Plain".to_string()),
                copyright: None,
                artist: Some("Café €".to_string()),
                photographer: Some("Åsa".to_string()),
                image_editor: None,
                image_unique_id: Some("0123abcd".to_string()),
                date_time_original: Some("2026:11:04 10:15:30".to_string()),
                sub_sec_time_original: Some("050".to_string()),
                offset_time_original: Some("+01:00".to_string()),
                gps_latitude: None,
                gps_latitude_ref: None,
                gps_longitude: None,
                gps_longitude_ref: None,
                gps_altitude: None,
                gps_altitude_ref: None,
            }
        );
        let latin1 = exif_fields(&json, Fallback::Latin1);
        assert_eq!(latin1.artist.as_deref(), Some("Café \u{80}"));
        // UTF-8 bytes in base64 are read as UTF-8, whatever the fallback.
        let utf8 = exif_fields(
            &object(r#"{"IFD0:Artist": "base64:w4VzYQ=="}"#),
            Fallback::Latin1,
        );
        assert_eq!(utf8.artist.as_deref(), Some("Åsa"));
    }

    #[test]
    fn the_file_kind_comes_from_the_extension() {
        for (name, kind) in [
            ("a.ARW", FileKind::Raw),
            ("a.rw2", FileKind::Raw),
            ("a.Dng", FileKind::Dng),
            ("a.jpg", FileKind::Jpeg),
            ("a.JPEG", FileKind::Jpeg),
            ("a.tif", FileKind::Tiff),
            ("a.TIFF", FileKind::Tiff),
        ] {
            assert_eq!(file_kind(Path::new(name)).ok(), Some(kind), "{name}");
        }
        for name in ["a.png", "a.xmp", "a"] {
            assert!(
                matches!(file_kind(Path::new(name)), Err(Error::Unsupported(_))),
                "{name}"
            );
        }
    }
}
