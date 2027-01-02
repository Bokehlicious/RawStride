//! Golden answers through the ExifTool metadata backend (ADR 0032 H1a–H1b).
//! Set PW_GOLDEN_UPDATE=1 to regenerate the expected text for the tests being run.
//!
//! Every write of a manufacturer RAW is made once with ExifTool and once with RawStride, against
//! the same expected text (ADR 0032 H2, T732). Only ExifTool's answer is ever saved as expected.
#![cfg(windows)]

use std::collections::{BTreeMap, HashMap};
use std::fmt::{Debug, Write};
use std::fs;
use std::path::{Path, PathBuf};

use rawstride_metadata::capture_time::{CaptureTimeChange, CaptureTimeReport};
use rawstride_metadata::edit::{Edit, EditError, EditOptions};
use rawstride_metadata::journal::Journal;
use rawstride_metadata::read::{FileNotice, MetadataRead};
use rawstride_metadata::safe_write::{NoImageCheck, WriteReport};
use rawstride_metadata::template_file::TemplateFile;
use rawstride_metadata::value::{LangAlt, Value};
use rawstride_metadata::{
    BackendFactory, ExifTool, ExifToolFactory, FolderValues, MetadataBackend, Rating, RatingChange,
    SidecarWriter, WriteError, reads_focus_point, supports_sidecar,
};
use serde_json::Value as Json;

const IMAGES: &[&str] = &[
    "full.jpg",
    "full.tif",
    "full.dng",
    "raw.ARW",
    "bare.NEF",
    "empty.jpg",
];
const EMBEDDED: &[&str] = &["full.jpg", "full.tif", "full.dng"];
const CAPTURE_TIME: &str = "2026:05:17 10:20:30";

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn backend() -> Box<dyn MetadataBackend> {
    let factory = match std::env::var("PW_EXIFTOOL_PL") {
        Ok(pl) => ExifToolFactory::new("perl", &[&pl]),
        Err(_) => ExifToolFactory::shipped(),
    };
    let mut backend = factory
        .start()
        .expect("ExifTool is required, on PATH or via PW_EXIFTOOL_PL (see docs/TESTING.md)");
    backend.version().expect("ExifTool must answer");
    backend
}

// Tag listings use a separate process because execute is outside the backend trait.
fn listing_tool() -> ExifTool {
    let started = match std::env::var("PW_EXIFTOOL_PL") {
        Ok(pl) => ExifTool::start_with("perl", &[&pl]),
        Err(_) => ExifTool::start(),
    };
    started.expect("ExifTool is required for tag listings (see docs/TESTING.md)")
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("pw-golden-{name}-{}", std::process::id()));
        match fs::remove_dir_all(&dir) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("cannot clear {}: {error}", dir.display()),
        }
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn copy(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::copy(golden_dir().join(name), &path).unwrap();
        if name == "raw.ARW" {
            fs::copy(golden_dir().join("raw.xmp"), self.0.join("raw.xmp")).unwrap();
        }
        path
    }

    fn journal(&self) -> Journal {
        Journal::open(&self.0.join("journal")).unwrap()
    }

    fn golden_path(&self, path: &Path) -> PathBuf {
        let relative = path.strip_prefix(&self.0).unwrap();
        PathBuf::from(format!(
            "<dir>/{}",
            relative.to_str().unwrap().replace('\\', "/")
        ))
    }

    fn metadata_answer(&self, mut read: MetadataRead) -> String {
        for notice in &mut read.file_notices {
            match notice {
                FileNotice::ForeignSidecarIgnored(path) | FileNotice::ExtSidecarIgnored(path) => {
                    *path = self.golden_path(path);
                }
                FileNotice::IimBlockUnreadable(_) | FileNotice::ListWithQualifiers(_) => {}
            }
        }
        format!("{read:#?}")
    }

    fn normalize_write(&self, report: &mut WriteReport) {
        if let WriteReport::Written { target } = report {
            *target = self.golden_path(target);
        }
    }

    fn sorted<'a, T>(&self, values: &'a HashMap<PathBuf, T>) -> BTreeMap<PathBuf, &'a T> {
        values
            .iter()
            .map(|(path, value)| (self.golden_path(path), value))
            .collect()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn expect(name: &str, actual: &str) {
    expect_from(SidecarWriter::ExifTool, name, actual);
}

/// What RawStride wrote is compared also when the expected texts are made anew.
fn expect_from(writer: SidecarWriter, name: &str, actual: &str) {
    let path = golden_dir().join("expected").join(format!("{name}.txt"));
    let actual = format!("{actual}\n");
    if writer == SidecarWriter::ExifTool && std::env::var("PW_GOLDEN_UPDATE").as_deref() == Ok("1")
    {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "{}: {error}\nExpected: <unavailable>\nActual:\n{actual}",
            path.display()
        )
    });
    assert!(
        expected == actual,
        "{writer:?}: golden answer differs in {}\nExpected:\n{expected}\nActual:\n{actual}",
        path.display(),
    );
}

fn keep_tag(group: &str, tag: &str) -> bool {
    match group {
        "System" | "ExifTool" | "Composite" => false,
        "File" => tag == "FileType",
        "IFD0" => tag != "StripOffsets",
        "XMP-x" => tag != "XMPToolkit",
        _ => true,
    }
}

fn file_name(path: &Path) -> &str {
    path.file_name().unwrap().to_str().unwrap()
}

fn listing(tool: &mut ExifTool, path: &Path, scratch: &Scratch) -> String {
    let output = tool
        .execute(&[
            "-j".into(),
            "-a".into(),
            "-G1".into(),
            "-n".into(),
            path.to_string_lossy().into_owned(),
        ])
        .unwrap();
    let records: Vec<BTreeMap<String, Json>> = serde_json::from_str(&output)
        .unwrap_or_else(|error| panic!("{}: {error}\n{output}", path.display()));
    let [mut tags]: [_; 1] = records.try_into().expect("one listing per file");
    let directory = scratch.0.to_string_lossy();
    let forward_slashes = directory.replace('\\', "/");
    tags.retain(|key, value| {
        let (group, tag) = key.split_once(':').unwrap_or(("", key));
        let text = value.to_string().replace("\\\\", "/").replace('\\', "/");
        keep_tag(group, tag) && !text.contains(&forward_slashes)
    });
    format!(
        "{}\n{}",
        file_name(path),
        serde_json::to_string_pretty(&tags).unwrap()
    )
}

/// Each file with who is to write it: a manufacturer RAW with both, ExifTool first.
fn with_writers<'a>(names: &[&'a str]) -> Vec<(&'a str, SidecarWriter)> {
    let writers = |name: &&'a str| {
        let name = *name;
        let own = supports_sidecar(Path::new(name)).then_some((name, SidecarWriter::RawStride));
        std::iter::once((name, SidecarWriter::ExifTool)).chain(own)
    };
    names.iter().flat_map(writers).collect()
}

/// A folder for one write.
fn write_folder(operation: &str, name: &str, writer: SidecarWriter) -> Scratch {
    Scratch::new(&format!("{operation}-{name}-{writer:?}"))
}

fn options(writer: SidecarWriter) -> EditOptions {
    EditOptions {
        writer,
        ..EditOptions::default()
    }
}

/// The write was made by the one who was to make it.
fn assert_writer(backend: &mut dyn MetadataBackend, writer: SidecarWriter, name: &str) {
    let note = backend.take_write_note();
    let note = note.unwrap_or_else(|| panic!("{name}, {writer:?}: no note"));
    assert_eq!(note.writer, Some(writer), "{name}");
    assert_eq!(note.refusal, None, "{name}, {writer:?}");
}

fn expect_write(
    tool: &mut ExifTool,
    writer: SidecarWriter,
    scratch: &Scratch,
    image: &Path,
    operation: &str,
    report: &impl Debug,
) {
    let mut text = format!("{report:#?}");
    write!(text, "\n\n{}", listing(tool, image, scratch)).unwrap();
    if supports_sidecar(image) {
        assert_eq!(
            fs::read(image).unwrap(),
            fs::read(golden_dir().join(file_name(image))).unwrap()
        );
        write!(
            text,
            "\n\n{}",
            listing(tool, &image.with_extension("xmp"), scratch)
        )
        .unwrap();
    }
    expect_from(writer, &format!("{}.{operation}", file_name(image)), &text);
}

#[test]
fn folder_values() {
    let scratch = Scratch::new("folder-values");
    let images: Vec<_> = IMAGES.iter().map(|name| scratch.copy(name)).collect();
    let FolderValues {
        ratings,
        orientations,
        capture_times,
        preserved_names,
    } = backend().read_folder_values(&images).unwrap();
    let text = format!(
        "ratings: {:#?}\norientations: {:#?}\ncapture_times: {:#?}\npreserved_names: {:#?}",
        scratch.sorted(&ratings),
        scratch.sorted(&orientations),
        scratch.sorted(&capture_times),
        scratch.sorted(&preserved_names),
    );
    expect("all.folder_values", &text);
}

#[test]
fn read_metadata() {
    let scratch = Scratch::new("read-metadata");
    let mut backend = backend();
    for name in IMAGES {
        let image = scratch.copy(name);
        let read = backend
            .read_metadata(&image, EditOptions::default().fallback)
            .unwrap();
        expect(
            &format!("{name}.read_metadata"),
            &scratch.metadata_answer(read),
        );
    }
}

#[test]
fn read_metadata_many() {
    let scratch = Scratch::new("read-metadata-many");
    let mut backend = backend();
    let images: Vec<_> = IMAGES.iter().map(|name| scratch.copy(name)).collect();
    let fallback = EditOptions::default().fallback;
    let batch = backend.read_metadata_many(&images, fallback);
    assert_eq!(batch.len(), images.len());
    for (image, (path, read)) in images.iter().zip(batch) {
        assert_eq!(image, &path);
        let read = read.unwrap();
        let single = backend.read_metadata(image, fallback).unwrap();
        assert_eq!(read, single, "{}", image.display());
        expect(
            &format!("{}.read_metadata_many", file_name(image)),
            &scratch.metadata_answer(read),
        );
    }
}

#[test]
fn read_camera_data() {
    let scratch = Scratch::new("read-camera-data");
    let mut backend = backend();
    for name in EMBEDDED {
        let mut data = backend.read_camera_data(&scratch.copy(name)).unwrap();
        for group in &mut data.groups {
            group.tags.retain(|tag| keep_tag(&group.name, &tag.name));
        }
        data.groups.retain(|group| !group.tags.is_empty());
        expect(&format!("{name}.read_camera_data"), &format!("{data:#?}"));
    }
}

#[test]
fn read_focus_point() {
    let scratch = Scratch::new("read-focus-point");
    let mut backend = backend();
    for name in IMAGES {
        let point = backend.read_focus_point(&scratch.copy(name)).unwrap();
        assert!(point.is_none(), "{name}: {point:?}");
        expect(&format!("{name}.read_focus_point"), &format!("{point:#?}"));
    }
}

fn new_rating() -> Rating {
    Rating {
        stars: Some(4),
        label: Some("Green".into()),
    }
}

#[test]
fn write_rating() {
    let mut backend = backend();
    let mut listing = listing_tool();
    for (name, writer) in with_writers(IMAGES) {
        let scratch = write_folder("write-rating", name, writer);
        let journal = scratch.journal();
        let image = scratch.copy(name);
        let mut report = backend
            .write_rating_safely(
                &image,
                &RatingChange::of_both(new_rating()),
                &options(writer),
                &NoImageCheck,
                &journal,
            )
            .unwrap_or_else(|error| panic!("{name}, {writer:?}: {error}"));
        assert!(
            matches!(report, WriteReport::Written { .. }),
            "{name}: {report:?}"
        );
        assert_writer(&mut *backend, writer, name);
        scratch.normalize_write(&mut report);
        expect_write(
            &mut listing,
            writer,
            &scratch,
            &image,
            "write_rating",
            &report,
        );
    }
}

#[test]
fn write_orientation() {
    let mut backend = backend();
    let mut listing = listing_tool();
    for (name, writer) in with_writers(IMAGES) {
        let scratch = write_folder("write-orientation", name, writer);
        let journal = scratch.journal();
        let image = scratch.copy(name);
        let mut report = backend
            .write_orientation_safely(&image, 8, &options(writer), &NoImageCheck, &journal)
            .unwrap_or_else(|error| panic!("{name}, {writer:?}: {error}"));
        assert!(
            matches!(report, WriteReport::Written { .. }),
            "{name}: {report:?}"
        );
        assert_writer(&mut *backend, writer, name);
        scratch.normalize_write(&mut report);
        expect_write(
            &mut listing,
            writer,
            &scratch,
            &image,
            "write_orientation",
            &report,
        );
    }
}

#[test]
fn write_capture_time() {
    let mut backend = backend();
    let mut listing = listing_tool();
    let change = CaptureTimeChange {
        expected: CAPTURE_TIME.into(),
        shift_seconds: 90,
        zone_minutes: None,
    };
    for (name, writer) in with_writers(&["full.jpg", "raw.ARW"]) {
        let scratch = write_folder("write-capture-time", name, writer);
        let journal = scratch.journal();
        let image = scratch.copy(name);
        let report = backend
            .write_capture_time_safely(&image, &change, &options(writer), &NoImageCheck, &journal)
            .unwrap_or_else(|error| panic!("{name}, {writer:?}: {error}"));
        assert!(
            matches!(report, CaptureTimeReport::Written { .. }),
            "{name}: {report:?}"
        );
        assert_writer(&mut *backend, writer, name);
        expect_write(
            &mut listing,
            writer,
            &scratch,
            &image,
            "write_capture_time",
            &report,
        );
    }
}

fn set(property: &str, value: Value) -> Edit {
    Edit::Set {
        property: property.into(),
        field: None,
        value,
    }
}

#[test]
fn write_edits() {
    let mut backend = backend();
    let mut listing = listing_tool();
    let edits = [
        set(
            "dc:title",
            Value::LangAlt(LangAlt::from_entries(vec![(
                "x-default".into(),
                "Edited title".into(),
            )])),
        ),
        set("photoshop:City", Value::Text("Uppsala".into())),
        set(
            "dc:subject",
            Value::List(vec!["replacement".into(), "golden".into()]),
        ),
        Edit::Clear {
            property: "dc:description".into(),
            field: None,
        },
    ];
    for (name, writer) in
        with_writers(&["full.jpg", "full.tif", "full.dng", "raw.ARW", "empty.jpg"])
    {
        let scratch = write_folder("write-edits", name, writer);
        let journal = scratch.journal();
        let image = scratch.copy(name);
        let mut report = backend
            .write_edits_safely(&image, &edits, &options(writer), &NoImageCheck, &journal)
            .unwrap_or_else(|error| panic!("{name}, {writer:?}: {error}"));
        assert!(
            matches!(report.report, WriteReport::Written { .. }),
            "{name}: {report:?}"
        );
        assert_writer(&mut *backend, writer, name);
        scratch.normalize_write(&mut report.report);
        expect_write(
            &mut listing,
            writer,
            &scratch,
            &image,
            "write_edits",
            &report,
        );
        if name == "full.jpg" {
            let before = fs::read(&image).unwrap();
            let report = backend
                .write_edits_safely(&image, &edits, &options(writer), &NoImageCheck, &journal)
                .unwrap();
            assert_eq!(report.report, WriteReport::Unchanged);
            assert_eq!(fs::read(&image).unwrap(), before);
            expect_write(
                &mut listing,
                writer,
                &scratch,
                &image,
                "write_edits_again",
                &report,
            );
        }
    }
}

#[test]
fn apply_template_file() {
    let mut backend = backend();
    let mut listing = listing_tool();
    let template = TemplateFile::new(
        vec![
            (
                "photoshop:Headline".into(),
                Value::Text("Template for {name}".into()),
            ),
            ("dc:subject".into(), Value::List(vec!["template".into()])),
        ],
        vec!["dc:subject".into()],
    );
    for (name, writer) in with_writers(&["full.jpg", "raw.ARW"]) {
        let scratch = write_folder("apply-template-file", name, writer);
        let journal = scratch.journal();
        let image = scratch.copy(name);
        let mut report = backend
            .apply_template_file_safely(
                &image,
                &template,
                &options(writer),
                &NoImageCheck,
                &journal,
            )
            .unwrap_or_else(|error| panic!("{name}, {writer:?}: {error}"));
        assert!(
            matches!(report.report, WriteReport::Written { .. }),
            "{name}: {report:?}"
        );
        assert_writer(&mut *backend, writer, name);
        scratch.normalize_write(&mut report.report);
        expect_write(
            &mut listing,
            writer,
            &scratch,
            &image,
            "apply_template_file",
            &report,
        );
    }
}

#[test]
fn read_only_write() {
    let mut backend = backend();
    for (name, writer) in with_writers(&["full.jpg", "raw.ARW"]) {
        let scratch = write_folder("read-only-write", name, writer);
        let journal = scratch.journal();
        let image = scratch.copy(name);
        let target = if supports_sidecar(&image) {
            image.with_extension("xmp")
        } else {
            image.clone()
        };
        let before_image = fs::read(&image).unwrap();
        let before_target = fs::read(&target).unwrap();
        let original = fs::metadata(&target).unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&target, readonly).unwrap();
        let result = backend.write_rating_safely(
            &image,
            &RatingChange::of_both(new_rating()),
            &options(writer),
            &NoImageCheck,
            &journal,
        );
        // Classify while the target still has the permissions of the failed write.
        let result = result.map_err(|error| {
            let stage = match &error {
                EditError::Write(failure) => Some(failure.stage),
                _ => None,
            };
            (stage, WriteError::from(error))
        });
        fs::set_permissions(&target, original).unwrap();
        let (stage, kind) = result.expect_err("the read-only write must fail");
        let stage = stage.expect("expected EditError::Write");
        assert_eq!(kind, WriteError::ReadOnly);
        assert_eq!(fs::read(image).unwrap(), before_image);
        assert_eq!(fs::read(target).unwrap(), before_target);
        expect_from(
            writer,
            &format!("{name}.read_only_write"),
            &format!("Write {{\n    stage: {stage:#?},\n    kind: {kind:#?},\n}}"),
        );
    }
}

#[test]
#[ignore = "needs real Sony ARW files: set PW_TESTDATA and run with --ignored"]
fn sony_focus_point() {
    let folder = PathBuf::from(std::env::var_os("PW_TESTDATA").expect("set PW_TESTDATA"));
    let mut images: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("arw"))
                && reads_focus_point(path)
                && path.is_file()
        })
        .collect();
    assert!(!images.is_empty(), "no Sony ARW files in PW_TESTDATA");
    images.sort();

    let scratch = Scratch::new("sony-focus-point");
    let mut backend = backend();
    let mut text = String::new();
    for image in images {
        let name = file_name(&image);
        let copy = scratch.0.join(name);
        fs::copy(&image, &copy).unwrap();
        let point = backend
            .read_focus_point(&copy)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        writeln!(text, "{name}: {point:#?}").unwrap();
        fs::remove_file(copy).unwrap();
    }
    expect("sony.focus_point", text.trim_end());
}
