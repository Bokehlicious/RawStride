//! Catalog batch reads against ExifTool, with disposable copies of the golden fixtures.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use rawstride_metadata::iim::Fallback;
use rawstride_metadata::{
    CatalogValues, Error, ExifTool, ExifToolFactory, LanguageTexts, MetadataWorker, Rating,
    WorkerEvent, WriteError, exiftool_program,
};

const JPEG: &[u8] = include_bytes!("golden/empty.jpg");
/// A small real image without metadata, kept under its RAW name (`.NEF`, `.ARW`) so the read
/// treats it as a RAW with a sidecar, while ExifTool reads its content as an image
/// (`image/jpeg`). `golden/bare.NEF` is text and is now unreadable (ADR 0030 K-Q73).
const RAW: &[u8] = include_bytes!("golden/empty.jpg");
const TEXT_RAW: &[u8] = include_bytes!("golden/bare.NEF");
const SIDECAR: &[u8] = include_bytes!("golden/raw.xmp");

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rawstride-catalog-values-{name}-{}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn fixture(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, data).unwrap();
        path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn exiftool() -> (ExifTool, ExifToolFactory) {
    let (program, script) = match std::env::var("PW_EXIFTOOL_PL") {
        Ok(script) => ("perl".to_owned(), Some(script)),
        Err(_) => (exiftool_program(), None),
    };
    let args: Vec<_> = script.iter().map(String::as_str).collect();
    let mut tool = ExifTool::start_with(&program, &args).unwrap_or_else(|error| {
        panic!("ExifTool is required; check PATH or PW_EXIFTOOL_PL: {error}")
    });
    tool.version().expect("ExifTool must answer");
    (tool, ExifToolFactory::new(&program, &args))
}

fn write(tool: &mut ExifTool, path: &Path, tags: &[&str]) {
    let mut args = vec!["-overwrite_original".to_owned()];
    args.extend(tags.iter().map(|tag| (*tag).to_owned()));
    args.push(path.to_string_lossy().into_owned());
    let answer = tool.execute(&args).unwrap();
    assert!(answer.contains("1 image files updated"), "{answer}");
    assert!(!answer.contains("Warning:"), "{answer}");
}

fn embed_xmp(tool: &mut ExifTool, dir: &TestDir, image: &Path, properties: &str) {
    let packet = format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <rdf:Description rdf:about=""
      xmlns:dc="http://purl.org/dc/elements/1.1/"
      xmlns:exif="http://ns.adobe.com/exif/1.0/"
      xmlns:Iptc4xmpExt="http://iptc.org/std/Iptc4xmpExt/2008-02-29/">
      {properties}
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>"#,
    );
    let xmp = dir.fixture("packet.xmp", packet.as_bytes());
    write(tool, image, &[&format!("-XMP<={}", xmp.display())]);
}

fn read(tool: &mut ExifTool, path: &Path) -> CatalogValues {
    let mut results = tool.read_catalog_values(&[path.to_owned()]).unwrap();
    let (returned_path, values) = results.pop().unwrap();
    assert_eq!(returned_path, path);
    assert!(results.is_empty());
    values.unwrap()
}

#[test]
fn reads_all_catalog_text_fields_and_prefers_the_default_language() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("texts");
    let jpeg = dir.fixture("bild ä.jpg", JPEG);
    write(
        &mut tool,
        &jpeg,
        &[
            "-XMP-dc:Title=Harbour",
            "-XMP-dc:Title-sv=Hamn",
            "-XMP-dc:Description=Boats at dawn",
            "-XMP-dc:Rights=Copyright 2026",
            "-XMP-photoshop:Headline=Morning light",
            "-XMP-dc:Subject=boats",
            "-XMP-dc:Subject+=water",
            "-XMP-iptcExt:PersonInImage=Anna",
            "-XMP-iptcExt:PersonInImage+=Bo",
            "-XMP-dc:Creator=Charlie",
            "-XMP-dc:Creator+=Dani",
            "-XMP-photoshop:City=Malmö",
            "-XMP-photoshop:Country=Sweden",
            "-XMP-iptcCore:Location=Old harbour",
            "-XMP-xmp:Rating=3",
            "-XMP-xmp:Label=Red",
        ],
    );
    let shown = |text: &str| LanguageTexts {
        shown: Some(text.into()),
        others: Vec::new(),
    };
    assert_eq!(
        read(&mut tool, &jpeg),
        CatalogValues {
            rating: Rating {
                stars: Some(3),
                label: Some("Red".into()),
            },
            title: LanguageTexts {
                shown: Some("Harbour".into()),
                others: vec!["Hamn".into()],
            },
            description: shown("Boats at dawn"),
            copyright_notice: shown("Copyright 2026"),
            headline: Some("Morning light".into()),
            city: Some("Malmö".into()),
            country: Some("Sweden".into()),
            location: Some("Old harbour".into()),
            keywords: vec!["boats".into(), "water".into()],
            person_shown: vec!["Anna".into(), "Bo".into()],
            creators: vec!["Charlie".into(), "Dani".into()],
            ..CatalogValues::default()
        }
    );

    let blank_default = dir.fixture("blank-default.jpg", JPEG);
    embed_xmp(
        &mut tool,
        &dir,
        &blank_default,
        r#"<dc:title><rdf:Alt>
          <rdf:li xml:lang="sv">Hamn</rdf:li>
          <rdf:li xml:lang="x-default">   </rdf:li>
          <rdf:li xml:lang="de">Hafen</rdf:li>
          <rdf:li xml:lang="fr">Port</rdf:li>
        </rdf:Alt></dc:title>"#,
    );
    assert_eq!(
        read(&mut tool, &blank_default).title,
        LanguageTexts {
            shown: Some("Hamn".into()),
            others: vec!["Hafen".into(), "Port".into()],
        }
    );
}

#[test]
fn raw_rating_capture_time_and_position_come_from_the_sidecar() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("sidecar");
    let raw = dir.fixture("frame.ARW", RAW);
    let sidecar = dir.fixture("frame.xmp", SIDECAR);
    write(
        &mut tool,
        &sidecar,
        &[
            "-XMP-xmp:Rating=4",
            "-XMP-tiff:Orientation#=6",
            "-XMP-exif:GPSLatitude=-33.5",
            "-XMP-exif:GPSLongitude=151.25",
        ],
    );
    let folder = tool.read_folder_values(std::slice::from_ref(&raw)).unwrap();
    let catalog = read(&mut tool, &raw);
    assert_eq!(catalog.rating.stars, Some(4));
    assert_eq!(Some(&catalog.rating), folder.ratings.get(&raw));
    assert_eq!(catalog.orientation, Some(6));
    assert_eq!(
        catalog.xmp_capture_time.as_deref(),
        Some("2026:05:17 10:20:30")
    );
    assert_eq!(
        catalog.xmp_capture_time.as_ref(),
        folder.capture_times.get(&raw)
    );
    assert_eq!(catalog.position, Some((-33.5, 151.25)));
}

#[test]
fn reads_the_preserved_file_name_with_the_other_catalog_values() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("preserved-name");
    let export = dir.fixture("frame_DxO.jpg", JPEG);
    let plain = dir.fixture("frame.jpg", JPEG);
    write(
        &mut tool,
        &export,
        &["-XMP-xmpMM:PreservedFileName=frame.ARW"],
    );

    let batch = tool.read_catalog_values(&[export, plain]).unwrap();
    let names: Vec<_> = batch
        .iter()
        .map(|(_, values)| values.as_ref().unwrap().preserved_name.as_deref())
        .collect();
    assert_eq!(names, [Some("frame.ARW"), None]);
}

#[test]
fn jpeg_orientation_comes_from_embedded_xmp() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("jpeg-orientation");
    let jpeg = dir.fixture("frame.jpg", JPEG);
    write(&mut tool, &jpeg, &["-IFD0:Orientation#=6"]);
    assert_eq!(read(&mut tool, &jpeg).orientation, None);

    write(&mut tool, &jpeg, &["-XMP-tiff:Orientation#=8"]);
    assert_eq!(read(&mut tool, &jpeg).orientation, Some(8));
}

#[test]
fn raw_without_a_sidecar_has_empty_values() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("without-sidecar");
    let raw = dir.fixture("frame.ARW", RAW);
    assert_eq!(read(&mut tool, &raw), CatalogValues::default());
}

#[test]
fn position_uses_xmp_then_the_first_location_created_entry_then_exif() {
    const EXIF_GPS: &[&str] = &[
        "-GPS:GPSLatitude=33.5",
        "-GPS:GPSLatitudeRef=S",
        "-GPS:GPSLongitude=151.25",
        "-GPS:GPSLongitudeRef=E",
    ];
    const PARTIAL_ENTRY: &str =
        r#"<rdf:li rdf:parseType="Resource"><exif:GPSLatitude>1,0N</exif:GPSLatitude></rdf:li>"#;
    const COMPLETE_ENTRY: &str = r#"<rdf:li rdf:parseType="Resource">
        <exif:GPSLatitude>55,30N</exif:GPSLatitude>
        <exif:GPSLongitude>13,15W</exif:GPSLongitude>
      </rdf:li>"#;
    let locations = |entries: &str| {
        format!(
            "<Iptc4xmpExt:LocationCreated><rdf:Bag>{entries}</rdf:Bag></Iptc4xmpExt:LocationCreated>"
        )
    };
    let first_complete = locations(COMPLETE_ENTRY);
    let second_complete = locations(&format!("{PARTIAL_ENTRY}{COMPLETE_ENTRY}"));
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("position");

    let xmp = dir.fixture("xmp.jpg", JPEG);
    write(&mut tool, &xmp, EXIF_GPS);
    embed_xmp(
        &mut tool,
        &dir,
        &xmp,
        &format!(
            "<exif:GPSLatitude>60,0N</exif:GPSLatitude><exif:GPSLongitude>10,0W</exif:GPSLongitude>{first_complete}"
        ),
    );
    assert_eq!(read(&mut tool, &xmp).position, Some((60.0, -10.0)));

    let camera = dir.fixture("camera.jpg", JPEG);
    write(&mut tool, &camera, EXIF_GPS);
    embed_xmp(&mut tool, &dir, &camera, &second_complete);
    assert_eq!(read(&mut tool, &camera).position, Some((-33.5, 151.25)));

    let location = dir.fixture("location.jpg", JPEG);
    write(&mut tool, &location, EXIF_GPS);
    embed_xmp(&mut tool, &dir, &location, &first_complete);
    assert_eq!(read(&mut tool, &location).position, Some((55.5, -13.25)));

    let later_location = dir.fixture("later-location.jpg", JPEG);
    embed_xmp(&mut tool, &dir, &later_location, &second_complete);
    assert_eq!(read(&mut tool, &later_location).position, None);

    let invalid = dir.fixture("invalid.jpg", JPEG);
    write(&mut tool, &invalid, EXIF_GPS);
    embed_xmp(
        &mut tool,
        &dir,
        &invalid,
        "<exif:GPSLatitude>95,0N</exif:GPSLatitude><exif:GPSLongitude>10,0W</exif:GPSLongitude>",
    );
    assert_eq!(read(&mut tool, &invalid).position, Some((-33.5, 151.25)));

    let dng = dir.fixture("full.dng", include_bytes!("golden/full.dng"));
    let ignored_sidecar = dir.fixture("full.xmp", SIDECAR);
    write(
        &mut tool,
        &ignored_sidecar,
        &["-XMP-exif:GPSLatitude=60", "-XMP-exif:GPSLongitude=10"],
    );
    assert_eq!(read(&mut tool, &dng).position, None);
}

#[test]
fn missing_images_are_inner_errors_and_mixed_folders_are_a_batch_error() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("batch");
    let other = TestDir::new("other-folder");
    let last = dir.fixture("a.jpg", JPEG);
    write(&mut tool, &last, &["-XMP-xmp:Rating=3"]);
    let first = dir.fixture("z.jpg", JPEG);
    write(&mut tool, &first, &["-XMP-xmp:Rating=2"]);
    let missing = dir.0.join("missing.jpg");
    let images = [first.clone(), missing, last];
    let reads = tool.read_catalog_values(&images).unwrap();
    assert_eq!(
        reads.iter().map(|(path, _)| path).collect::<Vec<_>>(),
        images.iter().collect::<Vec<_>>()
    );
    assert_eq!(reads[0].1.as_ref().unwrap().rating.stars, Some(2));
    assert!(reads[1].1.is_err());
    assert_eq!(reads[2].1.as_ref().unwrap().rating.stars, Some(3));
    assert!(
        tool.read_catalog_values(&[first, other.fixture("z.jpg", JPEG)])
            .is_err()
    );
}

#[test]
fn empty_jpeg_fails_only_its_catalog_entry() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("empty-jpeg");
    let empty = dir.fixture("empty.jpg", b"");
    let good = dir.fixture("good.jpg", JPEG);
    write(&mut tool, &good, &["-XMP-xmp:Rating=3"]);
    let images = [empty, good];

    let batch = tool.read_catalog_values(&images).unwrap();
    assert!(matches!(&batch[0], (path, Err(Error::ExifTool(reason)))
        if path == &images[0] && reason.contains("File is empty")));
    assert_eq!(batch[1].0, images[1]);
    assert_eq!(batch[1].1.as_ref().unwrap().rating.stars, Some(3));
    assert!(
        tool.read_metadata_many(&images, Fallback::default())[0]
            .1
            .is_ok()
    );
}

/// Asserts that the first image is unreadable as not an image and the second is read with its
/// rating.
fn assert_not_an_image_then_rating(tool: &mut ExifTool, images: &[PathBuf], stars: i8) {
    let batch = tool.read_catalog_values(images).unwrap();
    assert!(
        matches!(&batch[0], (path, Err(Error::ExifTool(reason)))
            if path == &images[0] && reason.contains("not an image")),
        "{:?}",
        batch[0]
    );
    assert_eq!(batch[1].0, images[1]);
    assert_eq!(batch[1].1.as_ref().unwrap().rating.stars, Some(stars));
}

#[test]
fn text_jpeg_is_not_an_image_and_fails_only_its_catalog_entry() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("text-jpeg");
    let text = dir.fixture("text.jpg", b"This is not an image.\n");
    let good = dir.fixture("good.jpg", JPEG);
    write(&mut tool, &good, &["-XMP-xmp:Rating=3"]);
    assert_not_an_image_then_rating(&mut tool, &[text, good], 3);
}

#[test]
fn text_raw_is_not_an_image_and_fails_only_its_catalog_entry() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("text-raw");
    let text = dir.fixture("text.ARW", b"This is not an image.\n");
    let good = dir.fixture("good.ARW", RAW);
    let sidecar = dir.fixture("good.xmp", SIDECAR);
    write(&mut tool, &sidecar, &["-XMP-xmp:Rating=4"]);
    assert_not_an_image_then_rating(&mut tool, &[text, good], 4);
}

#[test]
fn bare_nef_text_fixture_is_not_an_image() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("bare-nef");
    let text = dir.fixture("bare.NEF", TEXT_RAW);
    let batch = tool
        .read_catalog_values(std::slice::from_ref(&text))
        .unwrap();
    assert!(
        matches!(&batch[0], (path, Err(Error::ExifTool(reason)))
            if path == &text && reason.contains("not an image")),
        "{:?}",
        batch[0]
    );
}

#[test]
fn raw_sidecar_mime_type_does_not_make_the_raw_unreadable() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("sidecar-mime");
    let raw = dir.fixture("frame.NEF", RAW);
    let sidecar = dir.fixture("frame.xmp", SIDECAR);
    write(&mut tool, &sidecar, &["-XMP-xmp:Rating=2"]);
    assert_eq!(read(&mut tool, &raw).rating.stars, Some(2));
}

#[test]
fn empty_raw_sidecar_fails_only_its_catalog_entry() {
    let (mut tool, _) = exiftool();
    let dir = TestDir::new("empty-sidecar");
    let empty = dir.fixture("empty.ARW", RAW);
    dir.fixture("empty.xmp", b"");
    let good = dir.fixture("good.ARW", RAW);
    dir.fixture("good.xmp", SIDECAR);
    let images = [empty, good];

    let batch = tool.read_catalog_values(&images).unwrap();
    assert!(matches!(&batch[0], (path, Err(Error::ExifTool(reason)))
        if path == &images[0] && reason.contains("File is empty")));
    assert_eq!(batch[1].0, images[1]);
    assert_eq!(batch[1].1.as_ref().unwrap().rating.stars, Some(3));
    assert!(
        tool.read_metadata_many(&images, Fallback::default())[0]
            .1
            .is_ok()
    );
}

fn next_event(worker: &MetadataWorker) -> WorkerEvent {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match worker.try_recv() {
            Ok(event) => return event,
            Err(TryRecvError::Empty) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("worker did not answer: {error}"),
        }
    }
}

#[test]
fn low_priority_worker_reads_catalog_values_and_refuses_writes() {
    let (mut tool, factory) = exiftool();
    let dir = TestDir::new("worker");
    let jpeg = dir.fixture("worker.jpg", JPEG);
    write(
        &mut tool,
        &jpeg,
        &["-XMP-dc:Title=Worker sample", "-XMP-xmp:Rating=2"],
    );
    let expected = read(&mut tool, &jpeg);
    let mut worker =
        MetadataWorker::start_with_backend(Arc::new(factory.low_priority()), None).unwrap();
    let sent = worker.read_catalog_values(vec![jpeg.clone()]).unwrap();
    let WorkerEvent::CatalogValuesRead { id, values } = next_event(&worker) else {
        panic!("expected a catalog read event");
    };
    assert_eq!(id, sent);
    assert_eq!(values.unwrap(), vec![(jpeg.clone(), Ok(expected))]);

    let sent = worker
        .write_rating(
            jpeg.clone(),
            Rating {
                stars: Some(5),
                label: None,
            },
        )
        .unwrap();
    let WorkerEvent::RatingWritten {
        id, path, result, ..
    } = next_event(&worker)
    else {
        panic!("expected a rating write event");
    };
    assert_eq!((id, path, result), (sent, jpeg, Err(WriteError::NoJournal)));
}
